# Einkaufen

A shopping list for the household, sorted by the departments of the shop.

**Website:** https://stemstem5000.github.io/shopping/

## What the app does

- **Two ways to keep a list**: *online*, encrypted in the private repository `app-data` (folder `shopping/`), alone or shared; or as a *file on this device*,
  without an account. Access, account and invitations are the same as in the other apps ([`crates/spaces`](../../crates/spaces)).
- **Typing**: «2 l Milch», «Milch 2 l», «500g Mehl, Brot, 6 Eier» (several with commas). Suggestions appear while typing: first what is bought often, then from
  the built-in catalogue (in German and English).
- **Adding up**: the same article is one line («Zwiebel» and «Zwiebeln», too). Only g/kg and ml/cl/dl/l are converted, anything else is shown side by side
  («2 EL + 1 dl»).
- **Ingredients from Kochen and Backen**: «Aus Kochen und Backen übernehmen» shows what is planned and the names of all dishes and recipes; one button takes
  everything planned. In Kochen (at the plan and at the dish) and in Backen (at the recipe), also for published recipes, «Auf die Einkaufsliste» adds directly to
  the online list without switching apps (`crates/take-over`). An overview of all ingredients comes first: amount per dish ½× to 2×, deselect what you have. What
  is «Immer im Haus» (always in the house: salt, oil, pepper, water; editable under «Läden») is already deselected. Dishes taken over are marked. Needs an account
  and a connection; Einkaufen only reads and saves nothing in Kochen and Backen.
- **Comment** on every article («die grosse Packung»), under «⋯».
- **Departments** in the order of the shop, which can be renamed and moved by dragging the six dots. Moving an article to another department applies to everyone,
  permanently.
- **Shops** (supermarket, pharmacy, bakery …), created in the tab «Läden». A *supermarket* has everything, with its own order of departments; any other shop only
  the articles assigned to it under «⋯». They have their own section on the list. If you choose a shop on the list, you only see what to get there; what you type
  in a specialist shop belongs to it. The choice only applies to this device.
- **Regular purchases**: from the last eight purchase dates the list recognises, from the third purchase on, how often an article is bought, and suggests it under
  «Wohl bald leer» (probably running out). ✕ means there is still some and postpones the suggestion by about a third of the interval. The interval can also be set
  or switched off at the article.
- **Inviting the household**: whoever is still alone in an online list gets the people from their households in Kochen suggested. Nobody is invited without
  pressing the button.
- **Ticking off**: what is in the trolley moves down; «Einkauf fertig» clears it away and remembers what was bought.
- **For two, and without reception**: the open app looks for news every 10 seconds (the other apps every 30). Changes are merged. If someone adds milk while it is
  being ticked off in the shop, the new one stays open: every entry is separate on the list, and only the display combines equal articles.

## On purpose

- **Ingredients**: rather two lines than a wrong sum. What the app does not recognise with certainty stays as it was written. Recipes have no field for servings,
  hence factors instead of "for 3 people".
- The app cannot read **ingredients in a photo**; such dishes are marked with a note.
- **Inviting**: spaces are per app. Members of the household need a separate invitation for the list.
- **Several lists** side by side are several spaces.
- **Not included**: prices, barcodes, stock keeping and notifications (they would need a server).

## Layout

| Folder | Content |
|---|---|
| `core/` | data model, amounts (`quantity.rs`), catalogue of articles (`catalog.rs`), ingredient lines (`ingredients.rs`), dishes and taking over (`dishes.rs`, `take.rs`), display and suggestions (`view.rs`), regular purchases (`regular.rs`), merging, file format. Pure Rust, tests in `core/tests/`. |
| `web/` | interface with [Leptos](https://leptos.dev) (CSR). Unlocking, saving, inviting, switching and admin come from `spaces-web`. |
| `assets/` | stylesheet, icons, manifest and `boot.js`. The SVG source of the icon is `apps/hub/assets/icons/src/einkaufen.svg`. |

Formats: online file `shopping-space` (content under `list`), file on the device `einkaufen-app`, downloaded copy `einkaufen-export`. Data in the browser is stored
under `einkaufen-app:…`.

## Develop

Setup, and trying the online features without GitHub: see the [main README](../../README.md#develop).

```bash
# in the folder apps/shopping
cargo test -p einkaufen-core   # tests of this app
trunk serve                    # http://localhost:8080
```

`cargo run -p einkaufen-core --example zutaten < zutaten.txt` shows how ingredient lines are read.

## Release

Together with all apps, see the [main README](../../README.md#release).
