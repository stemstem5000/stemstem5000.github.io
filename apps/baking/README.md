# Backen

A collection of baking recipes. Built like [Kochen](../meals), but without a plan: nobody bakes every day.

**Website:** https://stemstem5000.github.io/baking/

## What the app does

- **Two ways to keep a recipe book**
  - *Online*: alone or shared with others, encrypted in the private repository `app-data` (folder `baking/`). Changes are saved automatically and synced with
    other devices. A device can know several recipe books and switch between them at the top of the app. Access and account are the same as in the other apps
    ([`crates/spaces`](../../crates/spaces)).
  - *File on this device*: the recipe book is a JSON file, without account and server. Every save is a new version in the file.
- **Recipes**: name, category (cakes, gateaux, biscuits, bread, savoury, desserts, other), tags, amount/tin, baking (temperature, time), ingredients,
  preparation, photos (of the result, plus up to 10 each for ingredients and preparation, e.g. book pages), note, favourite and when it was last baked
  («Heute gebacken»).
- **Finding**: search in name, ingredients, preparation, note and tags; filter by category (also for published recipes); favourites in their own tab; sorted by
  name, category, order of entry or last baked.
- **Published recipes** (online only, as in Kochen): a recipe can be published for everyone with access to the app. «Rezepte → Veröffentlicht» shows the recipes
  of all recipe books. You add them **to your favourites** with the star (they stay linked to the original and new versions arrive by themselves; note and "last
  baked" are your own) or take them over **as a copy**. Every recipe book signs its recipes; changes are published again with «Fertig» (done) when editing.
  Stored in the repository under `baking/public/…`.
- **Fast loading** of published recipes and **working without a connection**: as in [Kochen](../meals).

## Layout

| Folder | Content |
|---|---|
| `core/` | data model, validation, merging (three-way, field by field), file format with versions, photos. Pure Rust, tests in `core/tests/`. |
| `web/` | interface with [Leptos](https://leptos.dev) (CSR). Unlocking, saving, inviting, switching and admin come from `spaces-web`. |
| `assets/` | stylesheet, icons, manifest and `boot.js`, which starts the WebAssembly. The SVG source of the icon is `apps/hub/assets/icons/src/backen.svg`. |
| `index.html`, `Trunk.toml` | entry point for [Trunk](https://trunk-rs.github.io/trunk/) |

Formats: online file `baking-space` (content under `book`), photos `baking-photo`, file on the device `backen-app`, downloaded copy `backen-export`. Data in the
browser is stored under `backen-app:…` and in the IndexedDB `backen-photos`.

## Develop

Setup, and trying the online features without GitHub: see the [main README](../../README.md#develop).

```bash
# in the folder apps/baking
cargo test -p backen-core   # tests of this app
trunk serve                 # http://localhost:8080
```

## Release

Together with all apps, see the [main README](../../README.md#release).
