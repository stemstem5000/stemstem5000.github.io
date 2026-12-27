# Everyday apps

Five small web apps for the household, plus a shared home screen. They are written in Rust and run entirely in the browser as
WebAssembly. You can use them alone or with others: shared data is end-to-end encrypted, and there is no server of our own.

| App | What for | Try it | Code |
|---|---|---|---|
| Budget | monthly budget with a flow diagram | [open](https://stemstem5000.github.io/budget/) | [`apps/budget`](apps/budget) |
| Finanzen (finances) | plan wealth and retirement, for Switzerland | [open](https://stemstem5000.github.io/finance/) | [`apps/finance`](apps/finance) |
| Kochen (cooking) | meal plan made of your own dishes | [open](https://stemstem5000.github.io/meals/) | [`apps/meals`](apps/meals) |
| Backen (baking) | collection of baking recipes | [open](https://stemstem5000.github.io/baking/) | [`apps/baking`](apps/baking) |
| Einkaufen (shopping) | shopping list, also with ingredients from Kochen and Backen | [open](https://stemstem5000.github.io/shopping/) | [`apps/shopping`](apps/shopping) |
| Home | home screen, account, news, feedback | [open](https://stemstem5000.github.io/) | [`apps/hub`](apps/hub) |

**Without an account** every app works with a file on your own device, so you can try everything right away.
**With an account** the data is stored online, encrypted, on all your devices, and can be shared. On the website above, accounts need
a personal access link from its operator. You can also [run your own copy](#run-your-own-copy).

The home screen, the account pages, Budget and Finances are in German (Swiss spelling) and English, chosen under «Konto» / “Account”;
Cooking, Baking and Shopping are still in German only. Dates, numbers and amounts are written the Swiss way in both languages. Code and
documentation are in English; the documentation quotes labels of the apps in German.

## How it works

- The website is static and hosted on GitHub Pages. All calculations and encryption happen in the browser.
- The online data are encrypted files in a private GitHub repository (`app-data`). The apps read and write them through the GitHub
  API; every save is a commit.
- You sign in with a passkey. It opens your account, which holds the keys to all your budgets, plans and recipe books.
- When two people change something at the same time, both changes are merged. Without a connection, the apps continue with an
  encrypted copy.

[ARCHITECTURE.md](ARCHITECTURE.md) explains this with diagrams, including the limits of the security.

## Layout

A Cargo workspace with [Leptos](https://leptos.dev) for the interface and [Trunk](https://trunk-rs.github.io/trunk/) for the build.

| Folder | Content |
|---|---|
| `apps/<app>/` | one app: `core/` (calculates and validates, no browser, tested), `web/` (interface), `assets/`, `index.html`, `Trunk.toml`, its own README |
| [`crates/spaces/`](crates/spaces) | accounts, encryption, sharing, saving and merging for all apps, plus shared helpers (dates, files, browser) |
| [`crates/recipes/`](crates/recipes), `crates/recipe-web/` | reading recipe texts, and recipe photos, for Kochen, Backen and Einkaufen |
| `crates/take-over/` | puts ingredients on the shopping list |
| `shared/` | shared files of the website: service worker (`sw.js`), loading new versions (`update.js`), version numbers of the files (`cache-bust.sh`) and styles |
| `scripts/` | `build.sh` builds the whole website into `dist/`, `build-app.sh` a single app |
| `docs/` | how to run your own copy, and what belongs into its data repository |

Budget is a good place to start reading: it is the simplest app with everything the others have, too. Its data model is in
`apps/budget/core/src/budget.rs`, the connection to the shared spaces next to it in `shared.rs`.

## Develop

You need [Rust](https://rustup.rs) (stable), the WebAssembly target, Trunk and Python 3:

```bash
rustup target add wasm32-unknown-unknown
```

```bash
cargo install --locked trunk
```

Start an app (then open http://localhost:8080 and reload after changes):

```bash
cd apps/budget && trunk serve
```

The tests and checks that also run before every release:

```bash
cargo test --workspace
```

```bash
cargo fmt --all
```

```bash
cargo clippy --workspace --target wasm32-unknown-unknown -- -D warnings
```

**Online features without GitHub:** in a debug build, the browser's storage replaces the data repository. This link gives the browser
the access token `dev`; then create an account: `http://localhost:8080/#access=eyJ0IjoiZGV2In0`. More test people get tokens that start
with `dev-` ([how to make an access link](docs/self-hosting.md#3-the-first-access)). Release builds do not have this.

### What to watch out for

- **Stored data must stay readable.** Field names, their order and the names in the browser's storage are part of the file format; tests
  compare it with stored example files (`apps/*/core/tests/`, all made-up data).
- **New field in a stored document:** raise the app's `SpaceDocument::VERSION`. Otherwise a device with the old version saves the
  document back without the field.
- **Empty number field:** while typing it is NaN and becomes `null` in JSON. New amounts in Budget and Finanzen therefore need
  `#[serde(deserialize_with = "amount")]`, or an unfinished draft is lost.
- **News:** whatever people notice in an app goes to the top of [`news.rs`](apps/hub/core/src/news.rs).
- **No real data in the repository**, and no tokens or keys.

### Rules for the interface

- A tab is named after what is in it, not after what you do there. Input is allowed everywhere.
- If an app calculates something, «Übersicht» (overview) comes first, otherwise the thing itself («Gerichte», «Rezepte», «Liste»). «Plan»
  is what you intend to do. For local files, «Versionen» comes last; if there is only one tab, the row disappears.
- The main tabs are at the bottom centre on every screen, with an icon above the word (`tabs.rs`). Switches within a page are on the
  right. Neither is ever stretched to the full width. Charts with a switch can also be swiped (`slides.rs`).
- Settings are not a tab: the gear next to the name belongs to the open space (people, name, copy, delete), the picture at the top right
  to the account.
- Nothing is folded away; use tabs, switches or a window instead.

## Release

Every push to `main` tests, checks, builds and publishes through [`deploy.yml`](.github/workflows/deploy.yml). A pull request runs the same
without publishing. An app is only built if its folder or something shared has changed; otherwise its last build comes from the cache.

- **Version number:** «Version 317 vom 27.12.2026» at the bottom of the settings is the number of commits up to this build and the day of
  the last one (`scripts/build-app.sh`). `git rev-list --reverse main | sed -n 317p` shows the commit.
- **Libraries:** if one has a known vulnerability ([RustSec](https://rustsec.org)), nothing is published;
  [`audit.yml`](.github/workflows/audit.yml) also checks every week. If a vulnerability does not affect the apps, its number goes into
  `.cargo/audit.toml` with the reason.

## Run your own copy

A fork, one changed line and a private repository for the data: [docs/self-hosting.md](docs/self-hosting.md) goes through it step by
step. The data of a copy is separate from all others.

## License

[MIT](LICENSE). The website also ships the licences of all libraries it contains (`licenses.txt`, written by `scripts/licenses.py`).
