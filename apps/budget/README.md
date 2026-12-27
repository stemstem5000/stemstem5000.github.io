# Budget

A monthly budget with a flow diagram: where the money comes from, where it goes and whether it adds up.

**Website:** https://stemstem5000.github.io/budget/

There are two ways to keep a budget:

- **Online**: encrypted in the private repository `app-data` (folder `budget/`), alone or shared with others (e.g. one of your own and one for the
  household). Changes are saved automatically and synced with other devices; if two people change something at the same time, both changes are
  merged. A device can know several budgets and switch between them at the top of the app. A budget can be downloaded as a file, and a file can be
  taken over. A new online budget starts with the assistant or with a file.
- **File on this device**: a JSON file to open, edit and save. Nothing of it is uploaded.

Online needs an access link from the admin; it is valid for all apps. Encryption, syncing, access and invitations come from
[`spaces`](../../crates/spaces).

## What the app does

- **Assistant for new budgets**: asks for income and fixed costs, suggests a split into three pots (50/30/20, 60/20/20 or 50/20/30) and makes
  suggestions for saving, provisions and leisure. At the end it shows whether the budget adds up.
- **13th and 14th monthly salary** (common in Switzerland): the assistant asks for each whether it is spread over 12 months or already reserved,
  e.g. for taxes. Reserved salaries do not count towards the month; they are under «Plan» with yearly amount and purpose (`reserved` in the file,
  absent without entries).
- **Month or year**: the overview shows both. The year is twelve times the month plus the reserved salaries, as income and in the category
  «Reserviert» (`core/src/yearly.rs`).
- **Plan**: any number of incomes and categories. A category either has its own amount or consists of items. Categories and items are sorted by
  dragging the six dots, or with the arrow keys there (`DragHandle` in `spaces_web`).
- **Evaluation**: at the top, whether the budget adds up: how much of the income is allocated (as a bar with the categories), what is left or missing,
  and for a deficit the largest categories. The same card is shown in compact form next to the inputs. Below it a flow diagram (Sankey) income →
  categories → items including «Nicht verteilt» (not allocated) or «Fehlbetrag» (deficit), alternatively a ring chart, and a table with shares of the
  income and checks.
- **Without a connection**: a service worker (`assets/sw.js`) keeps the app on the device. Online budgets the device has opened before open from an
  encrypted copy; changes are sent once the connection is back. A new version loads itself on opening; if you are already working, a notice offers to
  reload (`shared/update.js`). To try it in a debug build: `localStorage.setItem('budget-app:dev-offline', '1')` makes the storage answer like an
  unreachable GitHub; the service worker runs at `127.0.0.1`, not at `localhost`.
- **Reliability**: input is checked immediately. Every save is a new version. If the file was changed elsewhere, it is not silently overwritten
  (Chrome/Edge). A working copy is kept in the browser.

## Layout

| Folder | Content |
|---|---|
| `core/` | data model, validation, evaluation, data of the flow diagram, geometry of Sankey and ring, assistant, file format with versions, merging simultaneous changes (`merge.rs`) and the budget as content of a shared space (`shared.rs`). Pure Rust without a browser. |
| `core/tests/` | tests with made-up data |
| `web/` | interface with [Leptos](https://leptos.dev) (CSR), opening and saving files, working copy in the browser, shared budgets through `spaces-web` |
| `assets/` | stylesheet, icons, manifest and `boot.js`, which starts the WebAssembly |
| `index.html`, `Trunk.toml` | entry point for [Trunk](https://trunk-rs.github.io/trunk/), which builds the website |

## Develop

Setup, and trying the online features without GitHub: see the [main README](../../README.md#develop).

```bash
# in the folder apps/budget
cargo test -p budget-core   # tests of this app
trunk serve                 # http://localhost:8080 (reload the page after changes)
```

The built app is about 750 KB (around 300 KB compressed).

## Security

The page has a Content Security Policy. It forbids inline scripts, forms and other servers. WebAssembly needs two exceptions:

- `script-src 'wasm-unsafe-eval'` lets the browser compile the app's own WebAssembly.
- `connect-src 'self' https://api.github.com` lets the page load the `.wasm` file from its own address and sync online budgets, encrypted, with
  GitHub. Connections to other servers stay forbidden.

That is why `assets/boot.js` starts the app and Trunk's live reload is off: both would otherwise need an inline script.

The working copy in the browser is not encrypted and is stored under the key `budget-app:working-copy`. **Do not commit budget files.**

## Release

Together with all apps, see the [main README](../../README.md#release).
