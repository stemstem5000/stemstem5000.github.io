# Home

The home screen of the apps: it leads to them and holds what applies to all (account, access, invitations, feedback, news, admin area).

**Website:** https://stemstem5000.github.io/

## Admin

Only the accounts in `ADMINS` (`crates/spaces/core/src/account.rs`) see the admin area (`#admin` in the hub; the same address in an app leads here). The hub opens the
account with the device's key for this. That keeps the curious away; it is not a lock, because every token can read and change the data repository directly through
GitHub.

- **Accounts** (`users/`): who has an account, how they sign in and when it last changed.
- **Spaces**: all spaces of all apps in the data repository, per app with the last change and the account that made it. Names are encrypted and only appear for spaces in
  the admin's own account. The page removes readable names from older files when it is opened.
- **Giving access** («Zugang geben»): personal access links, one token per person, without an expiry date. The link opens the hub, which stores the access for all apps.

Forgotten spaces and accounts can be deleted, and restored under «Gelöschte anzeigen». Everything is read with the access of this device. The apps are listed in
`SPACE_APPS` in `web/src/main.rs`; their settings (`SPACE_APP`) are in the `core` of each app.

Someone without access asks for it under «Anmelden» (sign in): this creates a link with name and message, which the person sends to the admin. When the admin opens it,
the request appears in the admin area with the name already filled in.

## Without a connection

A service worker (`shared/sw.js`, the same as in the apps) keeps the home screen with the app icons on the device. It is at the root of the website and therefore above the
apps: it leaves addresses in their folders alone, since every app has its own. Feedback, admin area and signing in need a connection. It runs at `127.0.0.1`, not at
`localhost`.

## Invitations

If an invitation to a space of any app is waiting, it is at the top of the hub, with «Annehmen» (accept) and «Ablehnen» (decline). How it works is explained in
[`spaces`](../../crates/spaces#invitations).

## Online or local

Without signing in, every app works locally with a file; the top of its start screen shows how to sign in (`#anmelden/<app>`, which leads back to the app) or ask for access
(`#zugang`). Signed in, Kochen, Backen and Einkaufen are always online: their data is not sensitive and meant for sharing. Files and copies can still be opened there.
Budget and Finanzen have a switch at `#einstellungen` (`SpaceApp::local_choice`); their start screen only shows what was chosen, and online without a choice. The choice is
stored in the browser (`spaces:mode:<prefix>`), so it applies per device and survives signing out. An opened access link, or the link from «Bescheid geben» (telling
someone about an invitation), sets the app to online. Unfinished work on a file stays available under «Weiterarbeiten». Code: `crates/spaces/web/src/mode.rs`.

## Feedback

Under «Feedback» (`#feedback`) everyone with an account reports bugs, suggestions and wishes for new features or apps. Every ticket is a file `tickets/<id>.json` in the data
repository, with status and comments. Everyone signed in sees the public tickets and can comment; admins change the status, and admins and the author can remove it.

**Private tickets** are only visible to the admins and the author (that is also how the answer arrives). Because every token reads the whole data repository, they are
encrypted, including title and name. What remains readable is that a private ticket exists and when it was changed. Every admin has a key pair for this in
`tickets/admins/<name>.json`, the private part encrypted with their account key. It is created when the admin first opens the hub signed in; before that, nothing can be
reported privately. A new admin only reads private tickets that come afterwards. If someone swaps the key, the admin's device restores the right one from the history, and
devices that already knew it warn before sending.

Code: `crates/spaces/core/src/tickets.rs` and `web/src/tickets.rs`.

## News

«Neuigkeiten» (`#neuigkeiten`, also without an account) says what is new in the apps. The entries are in `core/src/news.rs`, the newest first: add one with every release that
changes something visible, in simple words. The home screen shows per device how many entries are unread.

## Layout

| Folder | Content |
|---|---|
| `core/` | list of the apps, news and the texts of «Über die Apps» (`#info`) (pure Rust), with tests in `core/tests/` |
| `web/` | interface with [Leptos](https://leptos.dev) (CSR) |
| `assets/` | stylesheet, icons (`icons/src/` with the SVG sources), manifest and `boot.js`, which starts the WebAssembly |
| `index.html`, `Trunk.toml` | entry point for [Trunk](https://trunk-rs.github.io/trunk/) |

## Develop

Setup, and trying the online features without GitHub: see the [main README](../../README.md#develop).

```bash
# in the folder apps/hub
cargo test -p hub-core
trunk serve          # http://localhost:8080
```

## Add a new app

1. Create the app as a folder `apps/<path>/` (like `apps/budget/`: `core/`, `web/`, `assets/`, `index.html`, `Trunk.toml`). In the main `Cargo.toml`, add `core` and `web`
   under `members` (one by one, Dependabot does not understand wildcards) and the `core` in `[workspace.dependencies]`. `scripts/build.sh` builds it to `/<path>/`; to be
   published it has to be in the list `matrix.app` in `deploy.yml`.
2. Copy its icon (square PNG, e.g. the app's `icon-192.png`) to `assets/icons/`.
3. Add an entry to `APPS` in `core/src/lib.rs` (`about` is shown on the page «Über die Apps») and to `ALL_APPS` in `crates/spaces/core/src/app.rs`. The tests check that the
   icon exists and that both lists match.
4. If the app has shared spaces: add its `SPACE_APP` to `SPACE_APPS` (`web/src/main.rs`), so that it appears in the admin area.

## Release

Together with all apps, see the [main README](../../README.md#release).
