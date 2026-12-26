//! The copy of a space a device keeps for working without a connection: the
//! state last read from or written to the repository, plus the edits not sent
//! yet. Both parts are encrypted like the file in the repository, so the
//! device holds nothing readable without the space's key.
//!
//! When the app opens again, the copy stands in for the repository if it
//! cannot be reached; the edits not sent yet are put back into the editor
//! (merged with what others saved meanwhile) and sent with the next save.

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::crypto::Crypto;
use crate::store::DataStore;
use crate::space::{
    EditStamp, Space, SpaceContent, SpaceDocument, Synced, decrypt_space, encrypt_space, parse_space_file, rebase_edits,
    serialize_space_file,
};

/// What is stored on the device, one per space.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OfflineCopy {
    /// Version (blob sha) of the file in the repository the copy is based on.
    pub sha: String,
    /// The space file of that version.
    pub synced: String,
    /// Edits not sent yet: the edited document and name, as a space file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<String>,
}

/// Edits that were not sent yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Pending<D> {
    pub document: D,
    pub name: String,
    /// Who edited and when: tells later whether they were sent after all, and what is newer.
    pub edit: EditStamp,
}

/// Encrypts the state of `synced` and, if there is one, the draft not sent yet.
pub async fn make_copy<C: Crypto, D: SpaceDocument>(
    crypto: &C,
    space: &Space<C::Key>,
    synced: &Synced<D>,
    draft: Option<&Pending<D>>,
) -> Result<OfflineCopy, Error> {
    let encrypt = async |document: &D, name: &str, saved_at: &str, saved_by: &str| {
        let content = SpaceContent {
            document: document.clone(),
            name: name.to_owned(),
            saved_at: saved_at.to_owned(),
            revision: synced.revision,
            deleted: false,
            members: synced.members.clone(),
            invited: synced.invited.clone(),
            saved_by: saved_by.to_owned(),
        };
        let mut file = encrypt_space(crypto, &space.key, &synced.kdf, &space.id, &content).await?;
        // The device keeps nothing readable; the name in plain text is only for the repository.
        file.name = None;
        Ok::<_, Error>(serialize_space_file(&file))
    };
    let draft = match draft {
        Some(pending) => {
            Some(encrypt(&pending.document, &pending.name, &pending.edit.at, &pending.edit.editor).await?)
        },
        None => None,
    };
    let text = encrypt(&synced.document, &synced.name, &synced.saved_at, &synced.saved_by).await?;
    Ok(OfflineCopy { sha: synced.sha.clone(), synced: text, draft })
}

/// Opens a copy with the space's key. `Error::Rollback` if it is older than
/// `min_revision` (the device has seen a newer version since).
pub async fn open_copy<C: Crypto, D: SpaceDocument>(
    crypto: &C,
    space: &Space<C::Key>,
    copy: &OfflineCopy,
    min_revision: u64,
) -> Result<(Synced<D>, Option<Pending<D>>), Error> {
    let file = parse_space_file::<D>(&copy.synced, &space.id)?;
    let content = decrypt_space::<C, D>(crypto, &space.key, &file).await?;
    if content.revision < min_revision {
        return Err(Error::Rollback { found: content.revision, expected: min_revision });
    }
    let synced = Synced {
        document: content.document,
        name: content.name.clone(),
        sha: copy.sha.clone(),
        saved_at: content.saved_at,
        kdf: file.kdf,
        revision: content.revision,
        // The copy does not keep it; whether the repository lacks it is checked once online.
        listed_name: content.name,
        members: content.members,
        invited: content.invited,
        saved_by: content.saved_by,
    };
    let pending = match &copy.draft {
        Some(text) => {
            let file = parse_space_file::<D>(text, &space.id)?;
            match decrypt_space::<C, D>(crypto, &space.key, &file).await {
                Ok(content) => {
                    // Copies of older app versions say when the state below was saved: any newer save counts more.
                    let edit = EditStamp { editor: content.saved_by, at: content.saved_at };
                    Some(Pending { document: content.document, name: content.name, edit })
                }
                // Older app versions also kept half-typed fields: the saved state still opens.
                Err(Error::InvalidSpaceFile(_)) => None,
                Err(error) => return Err(error),
            }
        }
        None => None,
    };
    Ok((synced, pending))
}

/// The edits not sent yet, made on top of `base`, applied to `current` (the
/// state in the repository now). See [`rebase_edits`]: edits that were sent
/// after all are left out, and the newer change counts.
pub async fn reapply<C: Crypto, D: SpaceDocument>(
    store: &impl DataStore,
    crypto: &C,
    space: &Space<C::Key>,
    base: &Synced<D>,
    pending: Pending<D>,
    current: &Synced<D>,
) -> Result<Pending<D>, Error> {
    let Pending { document, name, edit } = pending;
    let (document, name) = rebase_edits(store, crypto, space, base, &document, &name, &edit, current).await?;
    Ok(Pending { document, name, edit })
}
