# Finanzen

Plan your wealth and see whether it is enough for retirement. Made for Switzerland and its three pillars: AHV (state pension), Pensionskasse or
PK (occupational pension) and Säule 3a (tax-privileged private savings, pillar 3a).

**Website:** https://stemstem5000.github.io/finance/

There are two ways to keep a plan:

- **Online**: encrypted in the private repository `app-data` (folder `finance/`), alone or shared with others. Changes are saved automatically and
  synced with other devices; if two people change something at the same time, both changes are merged (`core/src/merge.rs`). A new online plan
  starts with the assistant or with a file.
- **File on this device**: a JSON file to open, edit and save. Nothing of it is uploaded.

Online needs an access link from the admin; it is valid for all apps. Encryption, syncing, access and invitations come from
[`spaces`](../../crates/spaces).

> **Note:** simplified model calculations based on your own assumptions, not financial, tax or pension advice.

## What the app does

- **Assistant**: asks step by step for person, income, emergency fund, pillar 3a, other investments and assumptions, and shows at the end whether the
  pension gap is closed.
- **Plan**: investments (pillar 3a, freely invested, liquidity) with balance, saving rate, return, and optionally costs and a price. The return is
  a compound rate per year (CAGR) before inflation; the costs are taken off it everywhere (`Asset::net_return`). Only the balance can be changed directly; everything else and the assumptions are shown as text until you choose «Bearbeiten» (edit). Explanations open through an info icon.
  You can set whether the saving rates rise with inflation and whether the emergency fund grows with it (until retirement; what its interest does not
  bring counts as additional saving). Liquidity (emergency fund) stays a reserve in old age, too, and does not count towards the wealth that pays the
  pension.
- **Pensions**: AHV and PK pension per month. Left empty they are estimated from the salary (AHV pension formula with the values of the plan's year,
  including the 13th AHV pension; PK 25 % of the salary). Cautious by default: both estimates assume gaps and are 15 % lower, a rule of thumb; a
  checkbox switches to the full pension. As on a PK statement, the PK pension is in francs of the retirement year and is converted into today's
  purchasing power with inflation, the estimate as well; the AHV pension is in today's purchasing power.
- **Pillar 3a maximum**: a notice appears when the saving rate is above it. Self-employed people without a Pensionskasse tick a box: then 20 % of the
  income up to the high maximum applies, and no PK pension is estimated. The amounts per year are in `core/src/yearly_limits.rs`; new ones are added
  there, and until then the last known ones apply.
- **History**: past years with «Jahr abschliessen» (close the year) are under «Rendite»; from 31 December a notice in all tabs suggests it.
- **Retirement year**: follows from the year of birth (at 65) until someone enters another one in the assumptions.
- **Evaluation**: at the top, whether the pension gap is closed: how many percent of the need are covered (AHV + PK and own wealth as bars) and, if not,
  how much additional saving per month or wealth would close it. A switch above it shows the result of saving only, the bear, base and bull case, and all
  figures of the card follow the chosen one. Below it how likely it is to have which amount per month (`income_chances`), key figures and moving a part
  into bonds. The statement for the base case is also a line above the inputs and changes while typing.
  - «Projektion» shows the way there: development of wealth, the investments today and at retirement in every scenario, growth per year (saving and
    return), the path to the goal as a curve, the tax on wealth per year (`yearly_wealth_tax`, also if it is paid out of the salary) and, in a window, all numbers as a table; in retirement, who covers the need.
  - «Risiko» (risk) shows how likely the money lasts, what single events do to it, and crypto and single shares compared with a world ETF.
  - «Rendite» shows the return achieved from the history (Modified Dietz), plus the current year until today, with today's balances and the planned
    saving rates of the past months. With the optional «Einzahlungstag» (deposit day) per investment, the current month counts as paid in from that day,
    and deposits are weighted accordingly. Only closed years count towards the average.
- **Retirement mode**: «Plan» says whether you are working or retired; the same plan serves both. When the retirement year is reached, the app offers to
  switch. In retirement you enter the pensions paid out and how much you take from your wealth per month; together that is the need
  (`core/src/drawdown.rs`). The app shows whether the wealth grows, stays about the same (±10 %) or shrinks in today's purchasing power up to the planned
  age (95 by default), and if it shrinks, until when it lasts (at most until 110). Also, how much you can take at most so that it is preserved or lasts.
  Older plans with a need instead of a withdrawal stay valid: the withdrawal is what the pensions do not cover.
  - Need and AHV rise with inflation, the PK pension does not. Without the tick at «Entnahme steigt mit der Inflation» the withdrawal stays the same in
    francs. Before 65 the AHV may still be outstanding (`ahvStartsLater`); until then more comes from the wealth. Withdrawals are taken from all
    investments proportionally at the beginning of the year; a surplus of the pensions is not saved.
  - Not calculated: couples, income tax, one-off expenses.
- **Retiring before 65** (`core/src/bridge.rs`, needs the year of birth): the AHV starts at 65, without early withdrawal and without reduction. The
  estimated PK pension is 6 % lower per year before 65 and comes at 58 at the earliest; whoever stops earlier receives it from 60. Wealth is reserved for
  the missing pensions, without return; the withdrawal rate applies to the rest. If that is not enough, what counts is what is possible per month until 65.
  Not calculated: AHV contributions without a salary.
- **Choosing an investment** (`core/src/market.rs`, `web/src/components/asset_picker.rs`): when adding one you choose a common ETF, a coin or a plan of a
  pillar 3a provider, or enter an own one. A choice fills in name, category, costs and risk, and suggests a careful return for a new investment. The lists
  are part of the app; when renewing them, change `costs_checked` too.
- **Price of a coin**: for investments named after a coin the app asks Coinbase for the price in francs when the plan is opened (`api.coinbase.com`, public,
  no key). The request contains the coin, nothing of the plan, and the price is not saved. There is no price for ETFs: no free source allows a page to ask.
- **Tax on wealth** (`core/src/wealth_tax.rs`, optional): deducted every year until retirement from what is freely invested, with the amounts of the federal
  tax calculator (2026, main town of the canton, single, no church tax). The pillar 3a does not count. In retirement nothing is deducted, as the need
  includes taxes. Not calculated: debts, property, married couples, municipalities.
- **Tax on withdrawing pillar 3a** (`core/src/capital_tax.rs`): it is deducted from the wealth you live on, at retirement, and in retirement from what is
  still in pillar 3a. The amounts come from the federal tax calculator (2026, main town of the canton, single, 65, no church tax), with interpolation in
  between (at most 0.5 % of the withdrawal off). Without `canton` the average of the cantons applies; `pillar3aPayoutYears` spreads the withdrawal over up
  to 5 years. Not calculated: capital from the Pensionskasse, married couples, municipalities, church tax.
- **Emergency fund** («Notgroschen», `core/src/emergency_fund.rs`): a fixed part of every plan, without renaming or removing. Plans without one get one with
  balance 0 when loaded.
- **Likelihood** (`core/src/likelihood.rs`): the plan runs through 10,000 courses of the markets with good and bad years in random order, always the same
  ones, so the same plan gives the same figures. It shows in how many the money lasts until the planned age, the amount per month that lasts in 85 % of
  them, and while working the range of the wealth at retirement. Only returns vary, all funds and shares in the same direction; crypto follows them in part (correlation 0.5, the cautious end of
  what was measured since 2020). Assumed ups and downs per year:
  account 0 %, mixed 10, shares 15, single shares 30, crypto 60. The expected return is the median of the courses for every
  investment, also for crypto and single shares: people take it from forecasts. So the result depends on the forecast being right. Without a year of birth, retirement at 65 is assumed. The PK pension stays the same in francs.
  - All courses are drawn as a bell curve (`density` in `core/src/chart.rs`): what could be lived on per month in each of them, with the need as a line, or
    the wealth at retirement. The axis presses large amounts together (`CentredScale`), more than a
    logarithmic one, so that the median is at or near the centre. While working it starts at about AHV and PK, which are there in every course, otherwise where the first courses end.
  - Dashed lines show the four cases, which have the same return every year (`steady_ends`), and below the curve in how many courses there is at least
    that much. While working, the amounts per month are those of the overview, with the withdrawal rate; the courses themselves spend everything by the planned age.
  - Below it: how much of the need (in retirement of the withdrawal) there is in 95 % of the courses. A switch shows how long the money lasts by age.
- **What makes it safer** (`core/src/levers.rs`, only while working and below 85 %): the same courses with one thing changed at a time: the smallest
  additional saving that reaches 85 % (at most 30 % of the net salary), the two best ways to invest differently (saving rates, accounts or crypto and
  single shares into a broad fund, or half into bonds in the last five years, with 1 % a year), working two years longer, and living on less. The fund brings what the largest
  one in the plan is expected to, at most 7 %. The emergency fund stays, pillar 3a stays pillar 3a. Only what helps by 2 points or more is shown.
- **Scenarios** (`core/src/scenarios.rs`): the return you enter is the base case. A switch above
  «Übersicht» and «Projektion», shared by both pages, chooses the case they show. The overview compares it with, and «Risiko» with the single events:
  - «Nur sparen» (only saving): nothing is invested; everything free is in an account with the interest of the emergency fund, pillar 3a is in one 3a
    account with the same interest, liquidity stays as it is. At most as much is withdrawn per year as lasts until the planned age in the account, as the usual 4 % need
    investments that go on growing.
  - A bear and a bull case, with lower or higher returns every year, depending on how the investment is classified: account ±0.5 percentage points, mixed
    ±1.5, shares ±2, single shares and crypto ±5 (never below 0 %).
  - Single events («Einzelereignisse»), in the bear, base or bull case: inflation 1.5 points higher, and a stock market crash at the worst moment (in the
    last year before retirement; in retirement in the first full year, followed by the normal return without catching up). Loss in the crash: account 0 %,
    mixed 20 %, shares 40 %, single shares and crypto 70 %. If the plan contains crypto, its total loss at the same moment is a third test.
  - Each event also shows in how many courses of the markets the money still lasts, compared with none.
  - While working, you choose when the loss comes (next year, middle, five years before the last, last year). After a crash, shares and mixed investments
    are back at their previous level after 6 years; in the last year there is no time for that. If crypto is at zero, its saving rate goes into a world ETF
    at 7 % (`WORLD_ETF_RETURN`; bear 5 %, bull 9 %).
  - «Womit gerechnet wird» shows returns and losses per investment in a window. Without a choice the app recognises crypto by name (Bitcoin, BTC, ETH …) and
    estimates the rest from category and return; single shares you choose yourself.
- **The cases by investment** (`core/src/asset_cases.rs`, under «Projektion», while working): what each investment is worth at retirement in the four cases,
  nominal, and how much more in per cent than with saving only. They add up to the nominal wealth at retirement on the overview.
- **Covering the gap** (`core/src/gap_coverage.rs`, on the overview while working): how many times the own wealth closes the gap that AHV and PK leave, since
  they are paid anyway. At most «more than 5 times», as a small gap makes the figure huge. With it the share of the courses under «Likelihood» in which
  the money lasts for the whole gap, and for that many times the gap.
- **Moving into bonds** (`core/src/shift.rs`, on the overview, for everyone with something that fluctuates): a quarter, half or three quarters go into bonds
  (1 % a year, ups and downs 4 %, 5 % loss in a crash). Before retirement in equal steps over the last 5 or 10 years, with the need covered with and
  without a crash in the last year; in retirement from now on, with the careful amount. Both show how often the money lasts.
- **Crypto or single shares against a world ETF** (`core/src/fund_comparison.rs`, under «Risiko», a card each, only with such assets): keep them, take gains
  (whatever is above 30, 20, 10 or 5 % of the investments at the beginning of a year goes into the ETF), save only into the ETF from now on, or move
  everything, all through the same courses of the markets. Shown are a low (1 in 10 ends lower), the median and a high course of the wealth at retirement (in retirement
  what is left at the end) and how often the money lasts, plus in how many courses they beat the ETF. The
  ETF brings what the largest fund in the plan is expected to, at most 7 %. After the costs entered, without taxes, and without a verdict.
- **Without a connection**: a service worker (`assets/sw.js`) keeps the app on the device. Online plans the device has opened before open from an encrypted
  copy; changes are sent once the connection is back. To try it in a debug build: `localStorage.setItem('finanzapp:dev-offline', '1')` makes the storage
  answer like an unreachable GitHub; the service worker runs at `127.0.0.1`, not at `localhost`.
- **Reliability**: input is checked immediately. Every save is a new version. If the file was changed elsewhere, it is not silently overwritten
  (Chrome/Edge). A working copy is kept in the browser.

## Layout

| Folder | Content |
|---|---|
| `core/` | calculations, validation, file format with versions and migrations, geometry of the chart. Pure Rust without a browser. |
| `core/tests/` | tests with made-up data |
| `web/` | interface with [Leptos](https://leptos.dev) (CSR), opening and saving files, working copy in the browser, online plans through `spaces-web` |
| `assets/` | stylesheet, icons, manifest and `boot.js`, which starts the WebAssembly |
| `index.html`, `Trunk.toml` | entry point for [Trunk](https://trunk-rs.github.io/trunk/), which builds the website |

## File format

The current format is 3. Files in formats 1 and 2 are converted when opened (`core/src/storage/migrations.rs`): instead of one percentage for AHV and PK
together they then have two amounts per month (`ahvMonthly`, `pensionFundMonthly`).

## Develop

Setup, and trying the online features without GitHub: see the [main README](../../README.md#develop).

```bash
# in the folder apps/finance
cargo test -p finanzapp-core   # tests of this app
trunk serve                    # http://localhost:8080 (reload the page after changes)
```

The built app is about 750 KB (around 300 KB compressed).

## Security

The Content Security Policy is the same as in [Budget](../budget/README.md#security). The working copy in the browser is not encrypted and is stored under
the key `finanzapp:working-copy`. **Do not commit plan files.**

## Release

Together with all apps, see the [main README](../../README.md#release).
