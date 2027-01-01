//! The window to choose an investment from: ETFs, coins, plans of the pillar 3a, or an own one.

use finanzapp_core::AssetCategory;
use finanzapp_core::market::{COINS, Coin, FUNDS, Fund, FundKind, PROVIDERS, Pick, Provider};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::modal::Modal;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerTab {
    Etfs,
    Coins,
    Pillar3a,
    Own,
}

impl PickerTab {
    pub const ALL: &'static [Self] = &[Self::Etfs, Self::Coins, Self::Pillar3a, Self::Own];

    fn label(self) -> &'static str {
        match self {
            Self::Etfs => "ETF",
            Self::Coins => tr("Krypto", "Crypto"),
            Self::Pillar3a => tr("Säule 3a", "Pillar 3a"),
            Self::Own => tr("Eigene", "Own"),
        }
    }
}

fn row(name: String, hint: String, choose: impl Fn() + 'static) -> impl IntoView {
    view! {
        <li>
            <button type="button" class="picker__row" on:click=move |_| choose()>
                <span class="picker__name">{name}</span>
                <span class="picker__hint">{hint}</span>
            </button>
        </li>
    }
}

/// `tabs` are the kinds on offer; a single one shows no switch. With `own_category` every own
/// investment is of that category, otherwise it is asked for.
#[component]
pub fn AssetPicker(
    tabs: &'static [PickerTab],
    #[prop(optional)] own_category: Option<AssetCategory>,
    #[prop(into)] on_pick: Callback<Pick>,
    #[prop(into)] on_close: Callback<()>,
) -> impl IntoView {
    let tab = RwSignal::new(tabs[0]);
    let provider = RwSignal::new(None::<&'static Provider>);
    let pick = move |chosen: Pick| {
        on_pick.run(chosen);
        on_close.run(());
    };
    let switch = (tabs.len() > 1).then(|| {
        view! {
            <div class="picker__tabs" role="radiogroup" aria-label=tr("Art der Anlage", "Kind of investment")>
                {tabs.iter().map(|t| view! {
                    <button type="button" role="radio" aria-checked=move || (tab.get() == *t).to_string()
                        on:click=move |_| { provider.set(None); tab.set(*t); }>
                        {t.label()}
                    </button>
                }).collect_view()}
            </div>
        }
    });
    let funds = move || {
        FundKind::ALL
            .map(|kind| {
                view! {
                    <h3>{kind.label()}</h3>
                    <ul class="picks">
                        {FUNDS.iter().filter(|f| f.kind == kind).map(|fund: &'static Fund| {
                            row(fund.name.to_owned(), trf!("Kosten {:.2}%", "Costs {:.2}%", fund.ter), move || pick(fund.pick()))
                        }).collect_view()}
                    </ul>
                }
            })
            .collect_view()
    };
    let coins = move || {
        view! {
            <ul class="picks">
                {COINS.iter().map(|coin: &'static Coin| {
                    row(coin.name.to_owned(), coin.symbol.to_owned(), move || pick(coin.pick()))
                }).collect_view()}
            </ul>
            <p class="muted">
                {tr("Den Kurs holt die App bei Coinbase. Coinbase sieht dabei deine IP-Adresse und die Währung, aber nichts aus deinem Plan.", "The app gets the price from Coinbase. Coinbase sees your IP address and the currency, but nothing of your plan.")}
            </p>
        }
    };
    let plans = move || {
        match provider.get() {
        None => view! {
            <ul class="picks">
                {PROVIDERS.iter().map(|p: &'static Provider| {
                    let (low, high) = p.costs();
                    let costs = if low == high { format!("{low:.2}%") } else { format!("{low:.2}–{high:.2}%") };
                    row(p.name.to_owned(), trf!("Kosten {costs}", "Costs {costs}"), move || provider.set(Some(p)))
                }).collect_view()}
                {row(tr("3a-Konto", "3a account").to_owned(), tr("Nur Zins, keine Wertschriften", "Interest only, no securities").to_owned(),
                    move || pick(Pick::pillar3a_account()))}
            </ul>
        }
        .into_any(),
        Some(p) => view! {
            <button type="button" class="button button--ghost picker__back" on:click=move |_| provider.set(None)>
                {tr("‹ Alle Anbieter", "‹ All providers")}
            </button>
            <h3>{p.name}</h3>
            <ul class="picks">
                {p.plans.iter().map(|plan| {
                    let hint = trf!("{}% Aktien · Kosten {:.2}%", "{}% stocks · costs {:.2}%", plan.stocks, plan.costs);
                    row(plan.name.to_owned(), hint, move || pick(p.pick(plan)))
                }).collect_view()}
            </ul>
        }
        .into_any(),
    }
    };
    let name = RwSignal::new(String::new());
    let category = RwSignal::new(own_category.unwrap_or(AssetCategory::Free));
    let own = move || {
        view! {
            <form class="picker__own" on:submit=move |ev| {
                ev.prevent_default();
                if !name.with_untracked(|n| n.trim().is_empty()) {
                    pick(Pick::own(&name.get_untracked(), category.get_untracked()));
                }
            }>
                <label class="field">
                    <span class="field__label">{tr("Name", "Name")}</span>
                    <input maxlength="100" placeholder=tr("z. B. Aktienfonds meiner Bank", "e.g. stock fund of my bank")
                        prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                </label>
                {own_category.is_none().then(|| view! {
                    <label class="field">
                        <span class="field__label">{tr("Kategorie", "Category")}</span>
                        <select on:change=move |ev| {
                            if let Some(c) = AssetCategory::from_key(&event_target_value(&ev)) { category.set(c); }
                        }>
                            {AssetCategory::ALL.into_iter().map(|c| view! {
                                <option value=c.key() prop:selected=move || category.get() == c>{c.label()}</option>
                            }).collect_view()}
                        </select>
                    </label>
                })}
                <button class="button button--primary" disabled=move || name.with(|n| n.trim().is_empty())>
                    {tr("Übernehmen", "Use this")}
                </button>
            </form>
        }
    };
    let has_own = tabs.contains(&PickerTab::Own);
    view! {
        <Modal label=tr("Anlage auswählen", "Choose an investment") on_close>
            <div class="close-year stack picker">
                <div class="picker__head">
                    <h2>{tr("Anlage auswählen", "Choose an investment")}</h2>
                    <button type="button" class="button button--ghost" on:click=move |_| on_close.run(())>{tr("Abbrechen", "Cancel")}</button>
                </div>
                {switch}
                <div>
                    {move || match tab.get() {
                        PickerTab::Etfs => funds().into_any(),
                        PickerTab::Coins => coins().into_any(),
                        PickerTab::Pillar3a => plans().into_any(),
                        PickerTab::Own => own().into_any(),
                    }}
                </div>
                <Show when=move || has_own && tab.get() != PickerTab::Own>
                    <button type="button" class="button" on:click=move |_| tab.set(PickerTab::Own)>
                        {tr("Nicht dabei? Selbst erfassen", "Not there? Enter it yourself")}
                    </button>
                </Show>
            </div>
        </Modal>
    }
}
