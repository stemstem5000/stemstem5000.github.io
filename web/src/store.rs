//! The core's [`DataStore`] in the browser: the private data repository on
//! GitHub, and for development a store in local storage.

use std::rc::Rc;

use js_sys::encode_uri_component;
use serde_json::{Value, json};
use spaces_core::PublicJwk;
use spaces_core::encoding::{base64_to_bytes, bytes_to_base64};
use spaces_core::links::Commit;
use spaces_core::store::{EntryType, HISTORY_PAGE_SIZE, StoredVersion, history_page, list_of, live, read_version};
use spaces_core::{DataStore, DirEntry, Error, RemoteFile};
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Headers, RequestCache, RequestInit, Response};

use crate::browser::{load_setting, now_iso, now_millis, setting_keys, store_setting, window};
use crate::config::app;

const REPO_BRANCH: &str = "main";

/// Development only (`trunk serve`): the token «dev» uses local storage
/// instead of GitHub, and a public key can be set in local storage, so the
/// whole flow can be tried without the real repository. Release builds drop it.
const DEV_TOKEN: &str = "dev";

fn dev_key_storage() -> String {
    app().key("dev-admin-public-key")
}

fn dev_repo_prefix() -> String {
    app().key("dev-repo:")
}

/// Development only: while local storage has `<prefix>:dev-offline`, the
/// development store fails like GitHub without a connection.
fn dev_offline() -> Result<(), Error> {
    if cfg!(debug_assertions) && load_setting(&app().key("dev-offline")).is_some() {
        Err(Error::Offline)
    } else {
        Ok(())
    }
}

/// Public half of the admin key: only registries signed with the matching private key are accepted.
pub fn admin_public_key() -> PublicJwk {
    if cfg!(debug_assertions)
        && let Some(key) = load_setting(&dev_key_storage()).and_then(|text| serde_json::from_str(&text).ok())
    {
        return key;
    }
    app().admin_public_key()
}

/// Development only: sets the public key the app accepts (see the admin area).
pub fn set_dev_admin_key(key: &PublicJwk) {
    if cfg!(debug_assertions) {
        store_setting(&dev_key_storage(), &serde_json::to_string(key).unwrap_or_default());
    }
}

pub fn open_data_store(token: &str) -> Rc<Store> {
    Rc::new(if cfg!(debug_assertions) && token == DEV_TOKEN {
        Store::Browser
    } else {
        Store::Github { token: token.to_owned() }
    })
}

pub enum Store {
    Github {
        token: String,
    },
    /// Development: kept in this browser's local storage.
    Browser,
}

// GitHub

const API: &str = "https://api.github.com";

fn encode(text: &str) -> String {
    encode_uri_component(text).into()
}

fn base_url() -> String {
    format!("{API}/repos/{}/{}", encode(app().repo_owner), encode(app().repo_name))
}

/// The path in the repository: inside the app's folder.
fn repo_path(path: &str) -> String {
    let dir = app().data_dir;
    if dir.is_empty() { path.to_owned() } else { format!("{dir}/{path}") }
}

fn contents_url(path: &str) -> String {
    let path = repo_path(path);
    let encoded: Vec<String> = path.split('/').map(encode).collect();
    format!("{}/contents/{}", base_url(), encoded.join("/"))
}

async fn json_of(response: &Response) -> Option<Value> {
    let value = JsFuture::from(response.json().ok()?).await.ok()?;
    serde_json::from_str(&js_sys::JSON::stringify(&value).ok()?.as_string()?).ok()
}

async fn failure(response: &Response) -> Error {
    let message = json_of(response).await.and_then(|b| b["message"].as_str().map(str::to_owned));
    let suffix = message.map(|m| format!(": {m}")).unwrap_or_default();
    Error::Remote(format!("GitHub antwortet mit {}{suffix}", response.status()))
}

async fn call(token: &str, url: &str, method: &str, body: Option<Value>) -> Result<Response, Error> {
    let headers = Headers::new().map_err(|_| Error::Remote("Keine Verbindung zu GitHub".into()))?;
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
    if response.status() == 401 || response.status() == 403 {
        return Err(Error::Access);
    }
    Ok(response)
}

/// A private repository answers 404 to anyone without access, so a 404 needs a second look.
async fn ensure_repo_access(token: &str) -> Result<(), Error> {
    let response = call(token, &base_url(), "GET", None).await?;
    if response.status() == 404 {
        return Err(Error::Access);
    }
    if !response.ok() {
        return Err(failure(&response).await);
    }
    Ok(())
}

async fn read_ref(token: &str, path: &str, reference: &str) -> Result<Option<RemoteFile>, Error> {
    let response = call(token, &format!("{}?ref={}", contents_url(path), encode(reference)), "GET", None).await?;
    if response.status() == 404 {
        ensure_repo_access(token).await?;
        return Ok(None);
    }
    if !response.ok() {
        return Err(failure(&response).await);
    }
    let body = json_of(&response).await.unwrap_or_default();
    let too_big = || Error::Remote(format!("{path} ist zu gross oder keine Datei"));
    let (Some(sha), Some(content), Some("base64")) =
        (body["sha"].as_str(), body["content"].as_str(), body["encoding"].as_str())
    else {
        return Err(too_big());
    };
    let text = base64_to_bytes(content).and_then(|b| String::from_utf8(b).ok()).ok_or_else(too_big)?;
    Ok(Some(RemoteFile { sha: sha.to_owned(), text }))
}

// Development store in local storage.

fn dev_key(path: &str) -> String {
    format!("{}{path}", dev_repo_prefix())
}

fn dev_versions(path: &str) -> Vec<StoredVersion> {
    load_setting(&dev_key(path)).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn dev_store(path: &str, versions: &[StoredVersion]) -> Result<(), Error> {
    let text = serde_json::to_string(versions).unwrap_or_default();
    if store_setting(&dev_key(path), &text) { Ok(()) } else { Err(Error::Remote("Lokaler Speicher voll".into())) }
}

fn dev_sha() -> String {
    format!("{:x}{:04x}", now_millis() as u64, (js_sys::Math::random() * 65536.0) as u32)
}

fn dev_paths() -> Vec<String> {
    let prefix = dev_repo_prefix();
    setting_keys(&prefix).into_iter().map(|k| k[prefix.len()..].to_owned()).collect()
}

impl DataStore for Store {
    async fn read(&self, path: &str) -> Result<Option<RemoteFile>, Error> {
        match self {
            Store::Github { token } => read_ref(token, path, REPO_BRANCH).await,
            Store::Browser => dev_offline().map(|()| live(&dev_versions(path))),
        }
    }

    async fn write(&self, path: &str, text: &str, sha: Option<&str>, message: &str) -> Result<String, Error> {
        match self {
            Store::Github { token } => {
                let mut body =
                    json!({ "message": message, "content": bytes_to_base64(text.as_bytes()), "branch": REPO_BRANCH });
                if let Some(sha) = sha {
                    body["sha"] = sha.into();
                }
                let response = call(token, &contents_url(path), "PUT", Some(body)).await?;
                // 409: sha no longer current; 422: file exists but no sha given.
                if response.status() == 409 || response.status() == 422 {
                    return Err(Error::Conflict);
                }
                if response.status() == 404 {
                    ensure_repo_access(token).await?;
                }
                if !response.ok() {
                    return Err(failure(&response).await);
                }
                let body = json_of(&response).await.unwrap_or_default();
                body["content"]["sha"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| Error::Remote("Unerwartete Antwort von GitHub".into()))
            }
            Store::Browser => {
                dev_offline()?;
                let mut versions = dev_versions(path);
                if live(&versions).as_ref().map(|f| f.sha.as_str()) != sha {
                    return Err(Error::Conflict);
                }
                let sha = dev_sha();
                versions.push(StoredVersion {
                    sha: sha.clone(),
                    text: text.to_owned(),
                    deleted: false,
                    date: now_iso(),
                });
                dev_store(path, &versions)?;
                Ok(sha)
            }
        }
    }

    async fn history(&self, path: &str, page: usize) -> Result<Vec<Commit>, Error> {
        match self {
            Store::Github { token } => {
                let query = format!(
                    "path={}&sha={}&per_page={HISTORY_PAGE_SIZE}&page={page}",
                    encode(&repo_path(path)),
                    encode(REPO_BRANCH)
                );
                let response = call(token, &format!("{}/commits?{query}", base_url()), "GET", None).await?;
                if response.status() == 404 {
                    ensure_repo_access(token).await?;
                    return Ok(Vec::new());
                }
                if !response.ok() {
                    return Err(failure(&response).await);
                }
                let body = json_of(&response).await.unwrap_or_default();
                let commits = body.as_array().map(Vec::as_slice).unwrap_or_default();
                Ok(commits
                    .iter()
                    .filter_map(|c| {
                        let date = c["commit"]["committer"]["date"].as_str().or(c["commit"]["author"]["date"].as_str());
                        Some(Commit { sha: c["sha"].as_str()?.to_owned(), date: date.unwrap_or_default().to_owned() })
                    })
                    .collect())
            }
            Store::Browser => dev_offline().map(|()| history_page(&dev_versions(path), page)),
        }
    }

    async fn read_at(&self, path: &str, commit_sha: &str) -> Result<Option<String>, Error> {
        match self {
            Store::Github { token } => Ok(read_ref(token, path, commit_sha).await?.map(|f| f.text)),
            Store::Browser => dev_offline().map(|()| read_version(&dev_versions(path), commit_sha)),
        }
    }

    async fn list(&self, dir: &str) -> Result<Vec<DirEntry>, Error> {
        match self {
            Store::Github { token } => {
                let response =
                    call(token, &format!("{}?ref={}", contents_url(dir), encode(REPO_BRANCH)), "GET", None).await?;
                if response.status() == 404 {
                    ensure_repo_access(token).await?;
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
            Store::Browser => {
                dev_offline()?;
                let paths: Vec<String> = dev_paths().into_iter().filter(|p| live(&dev_versions(p)).is_some()).collect();
                Ok(list_of(paths.iter().map(String::as_str), dir))
            }
        }
    }

    async fn remove(&self, path: &str, sha: &str, message: &str) -> Result<(), Error> {
        match self {
            Store::Github { token } => {
                let body = json!({ "message": message, "sha": sha, "branch": REPO_BRANCH });
                let response = call(token, &contents_url(path), "DELETE", Some(body)).await?;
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
            Store::Browser => {
                dev_offline()?;
                let mut versions = dev_versions(path);
                let Some(current) = live(&versions) else { return Ok(()) };
                if current.sha != sha {
                    return Err(Error::Conflict);
                }
                versions.push(StoredVersion { sha: dev_sha(), text: String::new(), deleted: true, date: now_iso() });
                dev_store(path, &versions)
            }
        }
    }
}
