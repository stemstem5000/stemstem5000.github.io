//! Shared, encrypted spaces in a GitHub data repository, for several apps.
//!
//! A space is one encrypted file with its own passphrase. Whether one person
//! uses it or a whole household only depends on who was invited. An app
//! describes what it keeps in a space through [`SpaceDocument`]; this crate
//! does the rest: file format, encryption,
//! saving with three-way merge, repair after tampering, invitations and
//! the list of spaces a device knows.
//!
//! Encryption and the repository are reached through the traits [`Crypto`]
//! and [`DataStore`]: the browser implements them with WebCrypto and the
//! GitHub API (`spaces-web`), the tests with pure Rust and memory.

pub mod account;
pub mod app;
pub mod crypto;
pub mod dates;
pub mod device;
pub mod encoding;
mod error;
pub mod ids;
pub mod invites;
pub mod keypair;
pub mod lang;
pub mod links;
pub mod merge;
pub mod offline;
pub mod passkey;
pub mod pictures;
pub mod plain_name;
pub mod restore;
pub mod space;
pub mod store;
#[cfg(feature = "test-support")]
pub mod testing;
pub mod tickets;
pub mod usage;
mod validation;

pub use app::{AppMode, English, SpaceApp, Words};
pub use crypto::{Crypto, KdfParams, PublicJwk};
pub use error::{Error, is_rate_limit};
pub use space::{Space, SpaceDocument, Synced};
pub use store::{DataStore, DirEntry, MemoryStore, RemoteFile, TreeFile};
pub use validation::{ValidationIssue, is_hex_id, js_length};
