//! The core's [`DataStore`] in the browser: the private data repository on
//! GitHub, and for development a store in local storage.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::rc::Rc;

use js_sys::encode_uri_component;
use serde_json::{Value, json};
use spaces_core::encoding::{base64_to_bytes, bytes_to_base64};
use spaces_core::links::{Commit, message_author, message_title, sign_message};
use spaces_core::store::{
    EntryType, HISTORY_PAGE_SIZE, RemovedFile, StoredVersion, history_page, list_of, live, may_remove, read_all,
    read_version, removed_of, tree_of,
};
use spaces_core::{DataStore, DirEntry, Error, RemoteFile, TreeFile, is_rate_limit};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Headers, RequestCache, RequestInit, Response};

use crate::browser::{load_setting, now_iso, now_millis, setting_keys, store_setting, window};
use crate::config::{SpaceApp, app};
use crate::device::load_person;

/// The login published under this name (see `spaces_core::account::login_name`,
/// for passkeys `spaces_core::passkey`), from the website; None if there is none. In development the development
/// store stands in for the website.
pub async fn fetch_published_login(name: &str) -> Result<Option<String>, Error> {
    use spaces_core::account::{LOGIN_PATH, parse_account_file, published_login};
    use spaces_core::passkey::published_passkey;
    // A new query each time: neither the browser nor GitHub's servers answer with an old copy.
    let url = format!("{LOGIN_PATH}/{}.json?t={}", encode(name), now_millis() as u64);
    let init = RequestInit::new();
    init.set_cache(RequestCache::NoStore);
    let response = JsFuture::from(window().fetch_with_str_and_init(&url, &init)).await.map_err(|_| Error::Offline)?;
    let response: Response = response.unchecked_into();
    if response.status() == 404 {
        if cfg!(debug_assertions) {
            // The accounts in the development store (as `root_of` names it), like the workflow sees them.
            let prefix = "spaces:dev-repo:users/";
            for key in setting_keys(prefix) {
                let Some(username) = key[prefix.len()..].strip_suffix(".json") else { continue };
                let versions: Vec<StoredVersion> =
                    load_setting(&key).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                let Some(file) = live(&versions) else { continue };
                let Ok(parsed) = parse_account_file(&file.text, username) else { continue };
                if let Some((_, login)) = published_login(&parsed).filter(|(n, _)| n == name) {
                    return Ok(Some(serde_json::to_string(&login).expect("logins serialize")));
                }
                if let Some(login) = published_passkey(&parsed, name) {
                    return Ok(Some(serde_json::to_string(&login).expect("logins serialize")));
                }
            }
            return Ok(None);
        }
        return Ok(None);
    }
    if !response.ok() {
        return Err(Error::Remote(trf!(
            "Die Website antwortet mit {}",
            "The website answers with {}",
            response.status()
        )));
    }
    let text = JsFuture::from(response.text().map_err(|_| Error::Offline)?).await.map_err(|_| Error::Offline)?;
    Ok(text.as_string())
}

const REPO_BRANCH: &str = "main";

/// Looking for removed files: how many pages of a folder's history to read,
/// and how many commits to fetch in detail.
const REMOVED_PAGES: usize = 5;
const REMOVED_CHECKS: usize = 40;

/// Development only (`trunk serve`): the token «dev», and any starting with
/// «dev-» (one per test person), use local storage instead of GitHub, so the
/// whole flow can be tried without the real repository. Release builds drop it.
const DEV_TOKEN: &str = "dev";

fn is_dev_token(token: &str) -> bool {
    cfg!(debug_assertions) && (token == DEV_TOKEN || token.starts_with("dev-"))
}

fn dev_repo_prefix(app: &SpaceApp) -> String {
    app.key("dev-repo:")
}

/// Development only: while local storage has `<prefix>:dev-offline`, the
/// development store fails like GitHub without a connection.
fn dev_offline(app: &SpaceApp) -> Result<(), Error> {
    if cfg!(debug_assertions) && load_setting(&app.key("dev-offline")).is_some() { Err(Error::Offline) } else { Ok(()) }
}

/// The data of this app (see [`crate::configure`]).
pub fn open_data_store(token: &str) -> Rc<Store> {
    open_data_store_of(app(), token)
}

/// The data of any app, e.g. for an overview of all apps.
pub fn open_data_store_of(app: &'static SpaceApp, token: &str) -> Rc<Store> {
    Rc::new(store_with(app, token, true))
}

fn store_with(app: &'static SpaceApp, token: &str, names_person: bool) -> Store {
    let backend = if is_dev_token(token) {
        Backend::Browser { token: token.to_owned() }
    } else {
        Backend::Github { token: token.to_owned() }
    };
    Store { app, backend, names_person }
}

thread_local! {
    static ROOT: std::cell::OnceCell<&'static SpaceApp> = const { std::cell::OnceCell::new() };
}

/// The accounts at the root of the data repository (`users/`, see `spaces_core::account`):
/// the same repository as `app`, outside every app's folder.
pub fn open_account_store(app: &'static SpaceApp, token: &str) -> Rc<Store> {
    open_data_store_of(root_of(app), token)
}

/// The tickets (see `spaces_core::tickets`), also at the root. The commits do
/// not name the person: everyone with a token could read who wrote a private one.
pub fn open_ticket_store(app: &'static SpaceApp, token: &str) -> Rc<Store> {
    Rc::new(store_with(root_of(app), token, false))
}

fn root_of(app: &'static SpaceApp) -> &'static SpaceApp {
    ROOT.with(|r| *r.get_or_init(|| Box::leak(Box::new(SpaceApp { data_dir: "", storage_prefix: "spaces", ..*app }))))
}

/// The files of one app in the data repository: in its folder there.
pub struct Store {
    pub app: &'static SpaceApp,
    backend: Backend,
    /// Whether every commit names the person of this device (see [`load_person`]).
    names_person: bool,
}

enum Backend {
    Github {
        token: String,
    },
    /// Development: kept in this browser's local storage.
    Browser {
        token: String,
    },
}

impl Store {
    /// The bytes the whole repository takes, history included, as GitHub last counted them.
    pub async fn used_bytes(&self) -> Result<f64, Error> {
        match &self.backend {
            Backend::Github { token } => {
                let response = call(token, &base_url(self.app), "GET", None).await?;
                if response.status() == 404 {
                    return Err(Error::Access);
                }
                if !response.ok() {
                    return Err(failure(&response).await);
                }
                // In kilobytes.
                let size = json_of(&response).await.and_then(|b| b["size"].as_f64());
                size.map(|kb| kb * 1024.0).ok_or_else(|| {
                    Error::Remote(tr("Unerwartete Antwort von GitHub", "Unexpected answer from GitHub").into())
                })
            }
            Backend::Browser { .. } => {
                dev_offline(self.app)?;
                let versions = dev_paths(self.app).into_iter().flat_map(|p| dev_versions(self.app, &p));
                Ok(versions.map(|v| v.text.len() as f64).sum())
            }
        }
    }

    fn signed(&self, message: &str) -> String {
        if self.names_person { sign_message(message, &load_person()) } else { message.to_owned() }
    }

    /// The token it reads and writes with («dev» for the development store).
    pub fn token(&self) -> String {
        match &self.backend {
            Backend::Github { token } => token.clone(),
            Backend::Browser { token } => token.clone(),
        }
    }
}

// GitHub

const API: &str = "https://api.github.com";

fn encode(text: &str) -> String {
    encode_uri_component(text).into()
}

fn base_url(app: &SpaceApp) -> String {
    format!("{API}/repos/{}/{}", encode(app.repo_owner), encode(app.repo_name))
}

/// The path in the repository: inside the app's folder.
fn repo_path(app: &SpaceApp, path: &str) -> String {
    let dir = app.data_dir;
    if dir.is_empty() { path.to_owned() } else { format!("{dir}/{path}") }
}

fn contents_url(app: &SpaceApp, path: &str) -> String {
    let path = repo_path(app, path);
    let encoded: Vec<String> = path.split('/').map(encode).collect();
    format!("{}/contents/{}", base_url(app), encoded.join("/"))
}

/// A commit as GitHub lists it.
fn commit_of(c: &Value) -> Option<Commit> {
    let date = c["commit"]["committer"]["date"].as_str().or(c["commit"]["author"]["date"].as_str());
    let message = c["commit"]["message"].as_str().unwrap_or_default();
    Some(Commit {
        sha: c["sha"].as_str()?.to_owned(),
        date: date.unwrap_or_default().to_owned(),
        author: message_author(message),
        title: message_title(message),
    })
}

/// One page of the commits that touched `repo_path`, newest first.
async fn commits_page(app: &SpaceApp, token: &str, repo_path: &str, page: usize) -> Result<Vec<Value>, Error> {
    commits_of(app, token, repo_path, HISTORY_PAGE_SIZE, page).await
}

async fn commits_of(
    app: &SpaceApp,
    token: &str,
    repo_path: &str,
    per_page: usize,
    page: usize,
) -> Result<Vec<Value>, Error> {
    let query = format!("path={}&sha={}&per_page={per_page}&page={page}", encode(repo_path), encode(REPO_BRANCH));
    let response = call(token, &format!("{}/commits?{query}", base_url(app)), "GET", None).await?;
    if response.status() == 404 {
        ensure_repo_access(app, token).await?;
        return Ok(Vec::new());
    }
    if !response.ok() {
        return Err(failure(&response).await);
    }
    let body = json_of(&response).await.unwrap_or_default();
    Ok(body.as_array().cloned().unwrap_or_default())
}

async fn json_of(response: &Response) -> Option<Value> {
    let value = JsFuture::from(response.json().ok()?).await.ok()?;
    serde_json::from_str(&js_sys::JSON::stringify(&value).ok()?.as_string()?).ok()
}

async fn failure(response: &Response) -> Error {
    let message = json_of(response).await.and_then(|b| b["message"].as_str().map(str::to_owned));
    let suffix = message.map(|m| format!(": {m}")).unwrap_or_default();
    Error::Remote(trf!("GitHub antwortet mit {}{suffix}", "GitHub answers with {}{suffix}", response.status()))
}

async fn call(token: &str, url: &str, method: &str, body: Option<Value>) -> Result<Response, Error> {
    let headers = Headers::new()
        .map_err(|_| Error::Remote(tr("Keine Verbindung zu GitHub", "No connection to GitHub").into()))?;
    let _ = headers.set("Accept", "application/vnd.github+json");
    let _ = headers.set("Authorization", &format!("Bearer {token}"));
    let _ = headers.set("X-GitHub-Api-Version", "2022-11-28");
    let init = RequestInit::new();
    init.set_method(method);
    // GitHub caches API responses for a minute; changes of the other person must show up right away.
    init.set_cache(RequestCache::NoStore);
    if let Some(body) = body {
        let _ = headers.set("Content-Type", "application/json");
        init.set_body(&body.to_string().into());
    }
    init.set_headers(&headers);
    let response = JsFuture::from(window().fetch_with_str_and_init(url, &init)).await.map_err(|_| Error::Offline)?;
    let response: Response = response.unchecked_into();
    let status = response.status();
    if matches!(status, 401 | 403 | 429) {
        let header = |name: &str| response.headers().get(name).ok().flatten();
        let (remaining, retry_after) = (header("x-ratelimit-remaining"), header("retry-after"));
        let message = json_of(&response).await.and_then(|b| b["message"].as_str().map(str::to_owned));
        if is_rate_limit(status, remaining.as_deref(), retry_after.as_deref(), &message.unwrap_or_default()) {
            return Err(Error::Remote(
                tr("GitHub nimmt gerade keine Anfragen mehr an, weil es zu viele waren. In spätestens einer Stunde geht \
                 es wieder; dein Zugang ist in Ordnung.", "GitHub is not accepting any more requests at the moment because there were too many. It will work again in an hour at the latest; your access is fine.")
                    .into(),
            ));
        }
        return Err(Error::Access);
    }
    Ok(response)
}

/// A private repository answers 404 to anyone without access, so a 404 needs a second look.
async fn ensure_repo_access(app: &SpaceApp, token: &str) -> Result<(), Error> {
    let response = call(token, &base_url(app), "GET", None).await?;
    if response.status() == 404 {
        return Err(Error::Access);
    }
    if !response.ok() {
        return Err(failure(&response).await);
    }
    Ok(())
}

async fn read_ref(app: &SpaceApp, token: &str, path: &str, reference: &str) -> Result<Option<RemoteFile>, Error> {
    let response = call(token, &format!("{}?ref={}", contents_url(app, path), encode(reference)), "GET", None).await?;
    if response.status() == 404 {
        ensure_repo_access(app, token).await?;
        return Ok(None);
    }
    if !response.ok() {
        return Err(failure(&response).await);
    }
    let body = json_of(&response).await.unwrap_or_default();
    let too_big = || Error::Remote(trf!("{path} ist zu gross oder keine Datei", "{path} is too large or not a file"));
    let (Some(sha), Some(content), Some("base64")) =
        (body["sha"].as_str(), body["content"].as_str(), body["encoding"].as_str())
    else {
        return Err(too_big());
    };
    let text = base64_to_bytes(content).and_then(|b| String::from_utf8(b).ok()).ok_or_else(too_big)?;
    Ok(Some(RemoteFile { sha: sha.to_owned(), text }))
}

// Development store in local storage.

fn dev_key(app: &SpaceApp, path: &str) -> String {
    format!("{}{path}", dev_repo_prefix(app))
}

fn dev_versions(app: &SpaceApp, path: &str) -> Vec<StoredVersion> {
    load_setting(&dev_key(app, path)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn dev_store(app: &SpaceApp, path: &str, versions: &[StoredVersion]) -> Result<(), Error> {
    let text = serde_json::to_string(versions).unwrap_or_default();
    if store_setting(&dev_key(app, path), &text) {
        Ok(())
    } else {
        Err(Error::Remote(tr("Lokaler Speicher voll", "Local storage is full").into()))
    }
}

fn dev_sha() -> String {
    format!("{:x}{:04x}", now_millis() as u64, (js_sys::Math::random() * 65536.0) as u32)
}

fn dev_paths(app: &SpaceApp) -> Vec<String> {
    let prefix = dev_repo_prefix(app);
    setting_keys(&prefix).into_iter().map(|k| k[prefix.len()..].to_owned()).collect()
}

impl DataStore for Store {
    async fn read(&self, path: &str) -> Result<Option<RemoteFile>, Error> {
        match &self.backend {
            Backend::Github { token } => read_ref(self.app, token, path, REPO_BRANCH).await,
            Backend::Browser { .. } => dev_offline(self.app).map(|()| live(&dev_versions(self.app, path))),
        }
    }

    async fn write(&self, path: &str, text: &str, sha: Option<&str>, message: &str) -> Result<String, Error> {
        let message = &self.signed(message);
        match &self.backend {
            Backend::Github { token } => {
                let mut body =
                    json!({ "message": message, "content": bytes_to_base64(text.as_bytes()), "branch": REPO_BRANCH });
                if let Some(sha) = sha {
                    body["sha"] = sha.into();
                }
                let response = call(token, &contents_url(self.app, path), "PUT", Some(body)).await?;
                // 409: sha no longer current; 422: file exists but no sha given.
                if response.status() == 409 || response.status() == 422 {
                    return Err(Error::Conflict);
                }
                if response.status() == 404 {
                    ensure_repo_access(self.app, token).await?;
                }
                if !response.ok() {
                    return Err(failure(&response).await);
                }
                let body = json_of(&response).await.unwrap_or_default();
                body["content"]["sha"].as_str().map(str::to_owned).ok_or_else(|| {
                    Error::Remote(tr("Unerwartete Antwort von GitHub", "Unexpected answer from GitHub").into())
                })
            }
            Backend::Browser { .. } => {
                dev_offline(self.app)?;
                let mut versions = dev_versions(self.app, path);
                if live(&versions).as_ref().map(|f| f.sha.as_str()) != sha {
                    return Err(Error::Conflict);
                }
                let sha = dev_sha();
                versions.push(StoredVersion {
                    sha: sha.clone(),
                    text: text.to_owned(),
                    deleted: false,
                    date: now_iso(),
                    message: message.clone(),
                });
                dev_store(self.app, path, &versions)?;
                Ok(sha)
            }
        }
    }

    async fn history(&self, path: &str, page: usize) -> Result<Vec<Commit>, Error> {
        match &self.backend {
            Backend::Github { token } => {
                let commits = commits_page(self.app, token, &repo_path(self.app, path), page).await?;
                Ok(commits.iter().filter_map(commit_of).collect())
            }
            Backend::Browser { .. } => {
                dev_offline(self.app).map(|()| history_page(&dev_versions(self.app, path), page))
            }
        }
    }

    async fn last_change(&self, path: &str) -> Result<Option<Commit>, Error> {
        match &self.backend {
            Backend::Github { token } => {
                let commits = commits_of(self.app, token, &repo_path(self.app, path), 1, 1).await?;
                Ok(commits.first().and_then(commit_of))
            }
            Backend::Browser { .. } => Ok(self.history(path, 1).await?.into_iter().next()),
        }
    }

    async fn read_at(&self, path: &str, commit_sha: &str) -> Result<Option<String>, Error> {
        match &self.backend {
            Backend::Github { token } => Ok(read_ref(self.app, token, path, commit_sha).await?.map(|f| f.text)),
            Backend::Browser { .. } => {
                dev_offline(self.app).map(|()| read_version(&dev_versions(self.app, path), commit_sha))
            }
        }
    }

    async fn list(&self, dir: &str) -> Result<Vec<DirEntry>, Error> {
        match &self.backend {
            Backend::Github { token } => {
                let response =
                    call(token, &format!("{}?ref={}", contents_url(self.app, dir), encode(REPO_BRANCH)), "GET", None)
                        .await?;
                if response.status() == 404 {
                    ensure_repo_access(self.app, token).await?;
                    return Ok(Vec::new());
                }
                if !response.ok() {
                    return Err(failure(&response).await);
                }
                let body = json_of(&response).await.unwrap_or_default();
                let entries = body.as_array().map(Vec::as_slice).unwrap_or_default();
                Ok(entries
                    .iter()
                    .filter_map(|e| {
                        let kind = match e["type"].as_str()? {
                            "file" => EntryType::File,
                            "dir" => EntryType::Dir,
                            _ => return None,
                        };
                        Some(DirEntry { name: e["name"].as_str()?.to_owned(), kind })
                    })
                    .collect())
            }
            Backend::Browser { .. } => {
                dev_offline(self.app)?;
                let paths: Vec<String> =
                    dev_paths(self.app).into_iter().filter(|p| live(&dev_versions(self.app, p)).is_some()).collect();
                Ok(list_of(paths.iter().map(String::as_str), dir))
            }
        }
    }

    async fn tree(&self, dir: &str) -> Result<Vec<TreeFile>, Error> {
        match &self.backend {
            Backend::Github { token } => {
                let folder = format!("{REPO_BRANCH}:{}", repo_path(self.app, dir.trim_end_matches('/')));
                let url = format!("{}/git/trees/{}?recursive=1", base_url(self.app), encode(&folder));
                let response = call(token, &url, "GET", None).await?;
                if response.status() == 404 {
                    ensure_repo_access(self.app, token).await?;
                    return Ok(Vec::new());
                }
                if !response.ok() {
                    return Err(failure(&response).await);
                }
                let body = json_of(&response).await.unwrap_or_default();
                // GitHub cuts the answer off at 100'000 files: better an error than files that seem deleted.
                if body["truncated"].as_bool() != Some(false) {
                    return Err(Error::Remote(
                        tr("Unerwartete Antwort von GitHub", "Unexpected answer from GitHub").into(),
                    ));
                }
                let entries = body["tree"].as_array().map(Vec::as_slice).unwrap_or_default();
                Ok(entries
                    .iter()
                    .filter(|e| e["type"].as_str() == Some("blob"))
                    .filter_map(|e| {
                        Some(TreeFile { path: e["path"].as_str()?.to_owned(), sha: e["sha"].as_str()?.to_owned() })
                    })
                    .collect())
            }
            Backend::Browser { .. } => {
                dev_offline(self.app)?;
                let paths = dev_paths(self.app);
                let files = paths.iter().filter_map(|p| Some((p.as_str(), live(&dev_versions(self.app, p))?.sha)));
                Ok(tree_of(files, dir))
            }
        }
    }

    async fn remove(&self, path: &str, sha: &str, message: &str) -> Result<(), Error> {
        let message = &self.signed(message);
        match &self.backend {
            Backend::Github { token } => {
                let body = json!({ "message": message, "sha": sha, "branch": REPO_BRANCH });
                let response = call(token, &contents_url(self.app, path), "DELETE", Some(body)).await?;
                if response.status() == 409 || response.status() == 422 {
                    return Err(Error::Conflict);
                }
                if response.status() == 404 {
                    return Ok(()); // already gone
                }
                if !response.ok() {
                    return Err(failure(&response).await);
                }
                Ok(())
            }
            Backend::Browser { .. } => {
                dev_offline(self.app)?;
                let mut versions = dev_versions(self.app, path);
                let Some(current) = live(&versions) else { return Ok(()) };
                if current.sha != sha {
                    return Err(Error::Conflict);
                }
                versions.push(StoredVersion {
                    sha: dev_sha(),
                    text: String::new(),
                    deleted: true,
                    date: now_iso(),
                    message: message.clone(),
                });
                dev_store(self.app, path, &versions)
            }
        }
    }

    async fn removed(&self, dir: &str) -> Result<Vec<RemovedFile>, Error> {
        let dir = dir.trim_end_matches('/');
        let mut found: Vec<RemovedFile> = match &self.backend {
            Backend::Github { token } => {
                let folder = repo_path(self.app, dir);
                let prefix = format!("{folder}/");
                let mut found: Vec<RemovedFile> = Vec::new();
                let mut candidates = Vec::new();
                'pages: for page in 1..=REMOVED_PAGES {
                    let commits = commits_page(self.app, token, &folder, page).await?;
                    if commits.is_empty() {
                        break;
                    }
                    for c in &commits {
                        if !may_remove(c["commit"]["message"].as_str().unwrap_or_default()) {
                            continue;
                        }
                        if candidates.len() == REMOVED_CHECKS {
                            break 'pages;
                        }
                        candidates.extend(commit_of(c));
                    }
                }
                let details = read_all(candidates, |commit| async move {
                    let url = format!("{}/commits/{}", base_url(self.app), encode(&commit.sha));
                    let response = call(token, &url, "GET", None).await?;
                    if !response.ok() {
                        return Err(failure(&response).await);
                    }
                    Ok((commit, json_of(&response).await.unwrap_or_default()))
                })
                .await?;
                for (commit, detail) in details {
                    for file in detail["files"].as_array().map(Vec::as_slice).unwrap_or_default() {
                        if file["status"].as_str() != Some("removed") {
                            continue;
                        }
                        let Some(name) = file["filename"]
                            .as_str()
                            .and_then(|f| f.strip_prefix(&prefix))
                            .filter(|n| !n.is_empty() && !n.contains('/'))
                        else {
                            continue;
                        };
                        // Newest first: an earlier removal of the same name is older.
                        if !found.iter().any(|r| r.name == name) {
                            found.push(RemovedFile { name: name.to_owned(), removed: commit.clone() });
                        }
                    }
                }
                found
            }
            Backend::Browser { .. } => {
                dev_offline(self.app)?;
                let files: Vec<(String, Vec<StoredVersion>)> =
                    dev_paths(self.app).into_iter().map(|p| (p.clone(), dev_versions(self.app, &p))).collect();
                removed_of(files.iter().map(|(p, v)| (p.as_str(), v.as_slice())), dir)
            }
        };
        // Some may have come back since.
        let present: Vec<String> = self.list(dir).await?.into_iter().map(|e| e.name).collect();
        found.retain(|r| !present.contains(&r.name));
        Ok(found)
    }
}
