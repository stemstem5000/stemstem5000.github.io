# Kochen

A meal plan made of your own dishes: the app suggests what is due again.

**Website:** https://stemstem5000.github.io/meals/

## What the app does

- **Two ways to keep a plan**
  - *Online*: one plan for all devices of a household, encrypted in the private repository `app-data` (folder `meals/`). Changes are saved automatically
    and synced with other devices. A device can belong to several households and switch between them at the top of the app. With an access link (valid for
    all apps) you create households yourself and invite others.
  - *File on this device*: the plan is a JSON file, without account and server. Every save is a new version in the file.
- **Dishes**: how often, category, effort, tags, ingredients, preparation, photo, note. The category (pasta, rice and curry, soups and stews …) follows from
  name and tags (`core/src/category.rs`); it is only stored when chosen by hand. Your own and published recipes can be filtered by it. Ingredients and
  preparation can also be photos (e.g. pages of a cookbook), up to 10 each; they open large for reading.
- **Favourites**: the star, for your own dishes and for published ones of others, with its own tab next to «Veröffentlicht» (published) and «Eigene» (own).
  Someone else's recipe stays linked to the original (new versions arrive by themselves) and is planned like your own. Without the star it disappears from
  lists and suggestions; plan, history and settings for it remain. The star itself is not published.
- **Plan**: suggests dishes that are due again, considering the effort per weekday, the distance between repetitions and tags on neighbouring days. Pin, roll
  again, move (drag or tap), history of the last 14 days.
- **Published recipes**: households can publish signed recipes. Others add them to their favourites with the star (linked) or make their own copy.
- **Fast loading**: the app shows published recipes from the device and checks them with a single request (all files under `public/` with their version). It only
  reads what is new or changed. Missing photos arrive in the background, four at a time.
- **Without a connection**: a service worker (`assets/sw.js`) keeps the app on the device. Households the device has opened before open from an encrypted copy;
  changes are sent once the connection is back. A new version loads itself on opening; if you are already working, a notice offers to reload
  (`shared/update.js`).

## Layout

| Folder | Content |
|---|---|
| `core/` | data model, validation, suggestions, edits, file formats, photos and published recipes. Pure Rust without a browser. Encryption, household files, access and links come from [`spaces-core`](../../crates/spaces). |
| `core/tests/` | tests, plus stored files that must stay readable (`core/tests/compat.rs`, `core/tests/fixtures/`, made-up data) |
| `web/` | interface with [Leptos](https://leptos.dev) (CSR). Unlocking, saving, inviting, switching and admin come from [`spaces-web`](../../crates/spaces); plan, dishes, photos and recipes are here. |
| `assets/` | stylesheet, icons, manifest and `boot.js`, which starts the WebAssembly |
| `index.html`, `Trunk.toml` | entry point for [Trunk](https://trunk-rs.github.io/trunk/), which builds the website |

## Develop

Setup, and trying the online features without GitHub: see the [main README](../../README.md#develop).

```bash
# in the folder apps/meals
cargo test -p mahlzeiten-core   # tests of this app
trunk serve                     # http://localhost:8080 (reload the page after changes)
```

To try it without a connection: `localStorage.setItem('meal-plan-app:dev-offline', '1')` in the console makes this storage answer like an unreachable GitHub
(`removeItem` ends it). The service worker does not run at `localhost` (`trunk serve`), so that no old builds get stuck, but it does at `127.0.0.1` (e.g.
`python3 -m http.server --bind 127.0.0.1 --directory dist`).

The built app is about 1.4 MB (around 550 KB compressed).

## Security

The Content Security Policy is the same as in [Budget](../budget/README.md#security).

Data in the browser is stored under the keys `meal-plan-app:…` and in the IndexedDB databases `meal-plan-app` and `meal-plan-photos`. Do not change these names, or
devices will be signed out.

**Do not commit plan files, tokens or private keys.**

## Release

Together with all apps, see the [main README](../../README.md#release).
