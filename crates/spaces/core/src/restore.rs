//! Bringing back files that were removed from the data repository: the admin
//! sees what is gone and writes its last version back. It needs no passphrase
//! or password, the files stay as encrypted as they were.

use crate::Error;
use crate::account::ACCOUNTS_DIR;
use crate::links::Commit;
use crate::space::SPACES_DIR;
use crate::store::{DataStore, MAY_REMOVE_LOOKBACK, read_all};

/// How [`crate::space::delete_space`] titles the version it marks as deleted
/// before removing the file. Bringing a space back skips that version, so its
/// people find the one before it.
const MARKED: &str = " zum Löschen markiert";

/// A removed file that can be brought back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    /// Folder it was in, e.g. `households` or `users`.
    pub dir: String,
    /// Its name in the folder, e.g. `0123abcd.json`.
    pub name: String,
    /// The commit that removed it.
    pub removed: Commit,
    /// The version that comes back, and the commit that wrote it.
    pub text: String,
    pub saved: Commit,
}

impl Removed {
    pub fn path(&self) -> String {
        format!("{}/{}", self.dir, self.name)
    }
}

/// The files removed from `dir` that can be brought back, newest removal first.
pub async fn find_removed(store: &impl DataStore, dir: &str) -> Result<Vec<Removed>, Error> {
    let found = read_all(store.removed(dir).await?, async |file| {
        let version = last_version(store, &format!("{dir}/{}", file.name)).await?;
        Ok(version.map(|(saved, text)| Removed {
            dir: dir.to_owned(),
            name: file.name,
            removed: file.removed,
            text,
            saved,
        }))
    })
    .await?;
    Ok(found.into_iter().flatten().collect())
}

/// The newest version of a removed file, leaving out the one marked as deleted.
async fn last_version(store: &impl DataStore, path: &str) -> Result<Option<(Commit, String)>, Error> {
    let commits = store.history(path, 1).await?;
    for commit in commits.into_iter().take(MAY_REMOVE_LOOKBACK) {
        if commit.title.ends_with(MARKED) {
            continue;
        }
        // The commit that removed the file has no version of it.
        if let Some(text) = store.read_at(path, &commit.sha).await? {
            return Ok(Some((commit, text)));
        }
    }
    Ok(None)
}

/// Writes the file back. `Error::Conflict` if a file of that name exists again.
pub async fn restore_removed(store: &impl DataStore, removed: &Removed) -> Result<(), Error> {
    let what = match removed.dir.as_str() {
        SPACES_DIR => "Bereich",
        ACCOUNTS_DIR => "Konto",
        _ => "Datei",
    };
    let stem = removed.name.strip_suffix(".json").unwrap_or(&removed.name);
    let message = format!("{what} {stem} vom Admin wiederhergestellt");
    store.write(&removed.path(), &removed.text, None, &message).await.map(|_| ())
}
