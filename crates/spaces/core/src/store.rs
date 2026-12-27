//! Reading and writing files in the data repository. Every write is a commit;
//! writing requires the version (sha) that was read, so changes made elsewhere
//! are never overwritten.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use futures_util::stream::{self, StreamExt, TryStreamExt};

use crate::Error;
use crate::links::{Commit, message_author, message_title};
use crate::plain_name::REMOVED_TITLE;

/// The most GitHub returns per page.
pub const HISTORY_PAGE_SIZE: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteFile {
    /// Git blob sha of the file: identifies the version that was read.
    pub sha: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryType {
    File,
    Dir,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirEntry {
    pub name: String,
    pub kind: EntryType,
}

/// A file somewhere below a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeFile {
    /// Its path in the folder, e.g. `recipes/0123/4567.json`.
    pub path: String,
    /// The version of the file, as [`RemoteFile::sha`].
    pub sha: String,
}

/// How many entries of a list are read at the same time. The admin area loads
/// the spaces of all apps at once with two requests per entry, and GitHub
/// refuses more than 100 requests at a time.
const AT_ONCE: usize = 6;

/// Runs `read` for every item, several at the same time; the results keep the
/// order, and the first error counts.
pub async fn read_all<I, T, F: Future<Output = Result<T, Error>>>(
    items: impl IntoIterator<Item = I>,
    read: impl FnMut(I) -> F,
) -> Result<Vec<T>, Error> {
    stream::iter(items.into_iter().map(read)).buffered(AT_ONCE).try_collect().await
}

/// Where the files of the spaces are kept. Implemented by GitHub; tests use [`MemoryStore`].
#[allow(async_fn_in_trait)]
pub trait DataStore {
    async fn read(&self, path: &str) -> Result<Option<RemoteFile>, Error>;
    /// `sha` None creates the file. Returns the new sha. `Error::Conflict` if the file changed meanwhile.
    async fn write(&self, path: &str, text: &str, sha: Option<&str>, message: &str) -> Result<String, Error>;
    /// Commits that changed the file, newest first, [`HISTORY_PAGE_SIZE`] per page (from 1); an empty page means there are no more.
    async fn history(&self, path: &str, page: usize) -> Result<Vec<Commit>, Error>;
    /// The newest commit that changed the file, without loading a whole page of them.
    async fn last_change(&self, path: &str) -> Result<Option<Commit>, Error> {
        Ok(self.history(path, 1).await?.into_iter().next())
    }
    async fn read_at(&self, path: &str, commit_sha: &str) -> Result<Option<String>, Error>;
    /// The files and folders directly in a folder; empty if it does not exist.
    async fn list(&self, dir: &str) -> Result<Vec<DirEntry>, Error>;
    /// All files in a folder and its subfolders with their versions, in one
    /// request; empty if it does not exist. Tells what changed without reading it.
    async fn tree(&self, dir: &str) -> Result<Vec<TreeFile>, Error>;
    /// Deletes the file. `Error::Conflict` if it changed meanwhile.
    async fn remove(&self, path: &str, sha: &str, message: &str) -> Result<(), Error>;
    /// Files that were directly in `dir` and are gone now, each with the
    /// commit that removed it (the newest, if it was removed more than once),
    /// newest first. GitHub looks only at commits that [`may_remove`].
    async fn removed(&self, dir: &str) -> Result<Vec<RemovedFile>, Error>;
}

/// A file that was removed from the repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedFile {
    /// Its name in the folder, e.g. `0123abcd.json`.
    pub name: String,
    /// The commit that removed it.
    pub removed: Commit,
}

/// How many versions back a removed file's last real version may be.
pub const MAY_REMOVE_LOOKBACK: usize = 10;

/// How the apps title commits that only write a file. Looking for removed
/// files, GitHub skips those, so it needs not fetch every save.
const WRITE_TITLES: [&str; 6] =
    [" aktualisiert", " eingerichtet", " angelegt", " zum Löschen markiert", " wiederhergestellt", REMOVED_TITLE];

/// Whether a commit with this message may have removed a file.
pub fn may_remove(message: &str) -> bool {
    let title = message_title(message);
    !WRITE_TITLES.iter().any(|suffix| title.ends_with(suffix))
}

/// The removed files in `dir`, from files kept as lists of versions.
pub fn removed_of<'a>(files: impl Iterator<Item = (&'a str, &'a [StoredVersion])>, dir: &str) -> Vec<RemovedFile> {
    let prefix = format!("{}/", dir.trim_end_matches('/'));
    let mut removed: Vec<RemovedFile> = files
        .filter_map(|(path, versions)| {
            let name = path.strip_prefix(&prefix).filter(|n| !n.is_empty() && !n.contains('/'))?;
            let last = versions.last().filter(|v| v.deleted)?;
            Some(RemovedFile { name: name.to_owned(), removed: commit_of(last) })
        })
        .collect();
    removed.sort_by(|a, b| b.removed.date.cmp(&a.removed.date));
    removed
}

fn commit_of(version: &StoredVersion) -> Commit {
    Commit {
        sha: version.sha.clone(),
        date: version.date.clone(),
        author: message_author(&version.message),
        title: message_title(&version.message),
    }
}

/// A stored version; `deleted` marks the commit that removed the file.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StoredVersion {
    pub sha: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub deleted: bool,
    /// When it was written, ISO 8601; empty if unknown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// The commit message.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub message: String,
}

/// The current version of a file kept as a list of versions.
pub fn live(versions: &[StoredVersion]) -> Option<RemoteFile> {
    versions.last().filter(|v| !v.deleted).map(|v| RemoteFile { sha: v.sha.clone(), text: v.text.clone() })
}

/// The names directly in `dir`, from a list of file paths.
pub fn list_of<'a>(paths: impl Iterator<Item = &'a str>, dir: &str) -> Vec<DirEntry> {
    let prefix = format!("{}/", dir.trim_end_matches('/'));
    let mut entries: BTreeMap<String, EntryType> = BTreeMap::new();
    for path in paths {
        let Some(rest) = path.strip_prefix(&prefix) else { continue };
        let (name, more) = rest.split_once('/').map_or((rest, false), |(n, _)| (n, true));
        if !name.is_empty() {
            entries.insert(name.to_owned(), if more { EntryType::Dir } else { EntryType::File });
        }
    }
    entries.into_iter().map(|(name, kind)| DirEntry { name, kind }).collect()
}

/// The files below `dir`, from a list of paths with their versions.
pub fn tree_of<'a>(files: impl Iterator<Item = (&'a str, String)>, dir: &str) -> Vec<TreeFile> {
    let prefix = format!("{}/", dir.trim_end_matches('/'));
    files.filter_map(|(path, sha)| Some(TreeFile { path: path.strip_prefix(&prefix)?.to_owned(), sha })).collect()
}

/// One page of the history, newest first.
pub fn history_page(versions: &[StoredVersion], page: usize) -> Vec<Commit> {
    versions
        .iter()
        .rev()
        .skip(page.saturating_sub(1) * HISTORY_PAGE_SIZE)
        .take(HISTORY_PAGE_SIZE)
        .map(commit_of)
        .collect()
}

pub fn read_version(versions: &[StoredVersion], commit_sha: &str) -> Option<String> {
    versions.iter().find(|v| v.sha == commit_sha && !v.deleted).map(|v| v.text.clone())
}

/// In-memory store with the same behaviour as GitHub (versions, conflicts), for tests.
#[derive(Default)]
pub struct MemoryStore {
    pub files: RefCell<BTreeMap<String, Vec<StoredVersion>>>,
    counter: Cell<u64>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn next_sha(&self) -> String {
        self.counter.set(self.counter.get() + 1);
        format!("sha-{}", self.counter.get())
    }

    /// Every version of a file, oldest first.
    pub fn versions(&self, path: &str) -> Vec<StoredVersion> {
        self.files.borrow().get(path).cloned().unwrap_or_default()
    }
}

impl DataStore for MemoryStore {
    async fn read(&self, path: &str) -> Result<Option<RemoteFile>, Error> {
        Ok(live(&self.versions(path)))
    }

    async fn write(&self, path: &str, text: &str, sha: Option<&str>, message: &str) -> Result<String, Error> {
        let current = live(&self.versions(path));
        if current.as_ref().map(|f| f.sha.as_str()) != sha {
            return Err(Error::Conflict);
        }
        let sha = self.next_sha();
        let version = StoredVersion {
            sha: sha.clone(),
            text: text.to_owned(),
            deleted: false,
            date: String::new(),
            message: message.to_owned(),
        };
        self.files.borrow_mut().entry(path.to_owned()).or_default().push(version);
        Ok(sha)
    }

    async fn history(&self, path: &str, page: usize) -> Result<Vec<Commit>, Error> {
        Ok(history_page(&self.versions(path), page))
    }

    async fn read_at(&self, path: &str, commit_sha: &str) -> Result<Option<String>, Error> {
        Ok(read_version(&self.versions(path), commit_sha))
    }

    async fn list(&self, dir: &str) -> Result<Vec<DirEntry>, Error> {
        let files = self.files.borrow();
        let paths = files.iter().filter(|(_, v)| live(v).is_some()).map(|(p, _)| p.as_str());
        Ok(list_of(paths, dir))
    }

    async fn tree(&self, dir: &str) -> Result<Vec<TreeFile>, Error> {
        let files = self.files.borrow();
        Ok(tree_of(files.iter().filter_map(|(p, v)| Some((p.as_str(), live(v)?.sha))), dir))
    }

    async fn remove(&self, path: &str, sha: &str, message: &str) -> Result<(), Error> {
        let Some(current) = live(&self.versions(path)) else { return Ok(()) };
        if current.sha != sha {
            return Err(Error::Conflict);
        }
        let version = StoredVersion {
            sha: self.next_sha(),
            text: String::new(),
            deleted: true,
            date: String::new(),
            message: message.to_owned(),
        };
        self.files.borrow_mut().entry(path.to_owned()).or_default().push(version);
        Ok(())
    }

    async fn removed(&self, dir: &str) -> Result<Vec<RemovedFile>, Error> {
        let files = self.files.borrow();
        Ok(removed_of(files.iter().map(|(p, v)| (p.as_str(), v.as_slice())), dir))
    }
}
