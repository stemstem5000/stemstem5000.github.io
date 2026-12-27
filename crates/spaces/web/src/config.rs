//! What differs between the apps: names, storage keys, the data repository and
//! the admin key. Each app sets it once at start with [`configure`].

use std::cell::Cell;

pub use spaces_core::app::{SpaceApp, Words};

thread_local! {
    static APP: Cell<Option<&'static SpaceApp>> = const { Cell::new(None) };
}

/// Call once before anything else of this crate.
pub fn configure(app: &'static SpaceApp) {
    APP.with(|a| a.set(Some(app)));
    crate::language::start_language(app);
    crate::account::note_app(app);
}

pub fn app() -> &'static SpaceApp {
    APP.with(Cell::get).expect("spaces_web::configure was called")
}
