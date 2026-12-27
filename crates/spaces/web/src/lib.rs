//! The browser side of shared spaces (Leptos): WebCrypto, the GitHub data
//! repository, what a device remembers, the autosaving editor and the views
//! every app needs (unlock, set up, repair, versions, invitation, switcher, admin).
//!
//! An app calls [`config::configure`] once at start.

pub mod account;
pub mod browser;
pub mod components;
pub mod config;
pub mod device;
pub mod editor;
pub mod file_access;
pub mod history;
pub mod idb;
pub mod invites;
pub mod language;
pub mod launch;
mod lens;
pub mod local_file;
pub mod mode;
pub mod offline;
pub mod outside;
pub mod passkey;
pub mod pictures;
pub mod slides;
pub mod state;
pub mod store;
pub mod tabs;
pub mod typing;
pub mod web_crypto;

pub use config::{SpaceApp, Words, app, configure};
