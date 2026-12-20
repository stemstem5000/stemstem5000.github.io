//! Inputs: assumptions, assets and the history of past years.
//!
//! Lists are keyed by asset id and year, so typing never re-creates an input
//! (and the cursor stays where it is).

use finanzapp_core::pensions::{estimated_ahv_monthly, estimated_pension_fund_at_retirement};
use finanzapp_core::{
    AssetCategory, AssumptionField, Assumptions, FinancialPlan, add_asset, add_past_year, asset_mut, next_past_year,
    remove_asset, remove_snapshot, set_snapshot_balance, set_snapshot_contribution,
};
use leptos::prelude::*;

use super::number_field::NumberField;
use crate::browser::{confirm, format_amount};
use crate::draft::PlanDraft;

fn error_at(editor: PlanDraft, path: String) -> Signal<Option<String>> {
    Signal::derive(move || {
        editor.issues.with(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
    })
}

struct AssumptionInput {
    field: AssumptionField,
    unit: Option<&'static str>,
    percent: bool,
    hint: &'static str,
}

const fn input(field: AssumptionField, unit: Option<&'static str>, percent: bool) -> AssumptionInput {
    AssumptionInput { field, unit, percent, hint: "" }
}

const ASSUMPTION_GROUPS: [(&str, &[AssumptionInput]); 3] = [
    (
        "Zeitraum",
        &[input(AssumptionField::CurrentYear, None, false), input(AssumptionField::RetirementYear, None, false)],
    ),
    (
        "Einkommen",
        &[
            input(AssumptionField::MonthlyNetSalary, Some("CHF"), false),
            input(AssumptionField::SalaryPaymentsPerYear, None, false),
            AssumptionInput {
                hint: "Höchstbetrag für die Säule 3a mit Pensionskasse, 2026: 7'258. Der Bund passt ihn ab und zu an.",
                ..input(AssumptionField::Pillar3aMaxYearly, Some("CHF"), false)
            },
        ],
    ),
    (
        "Pension",
        &[
            input(AssumptionField::WithdrawalRate, None, true),
            input(AssumptionField::Inflation, None, true),
            input(AssumptionField::TargetReplacementRate, None, true),
        ],
    ),
];

/// 12, 13 or 14 salaries a year; only these are valid.
#[component]
fn SalaryPaymentsSelect(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    let payments = move || draft.with(|p| p.assumptions.salary_payments_per_year);
    view! {
        <label class="field">
            <span class="field__label">{AssumptionField::SalaryPaymentsPerYear.label()}</span>
            <select data-path="assumptions.salaryPaymentsPerYear" on:change=move |ev| {
                if let Ok(n) = event_target_value(&ev).parse::<f64>() {
                    draft.update(|p| p.assumptions.salary_payments_per_year = n);
                }
            }>
                {[(12.0, "12"), (13.0, "13 (mit 13. Monatslohn)"), (14.0, "14")].into_iter().map(|(n, label)| view! {
                    <option value=n.to_string() prop:selected=move || payments() == n>{label}</option>
                }).collect_view()}
            </select>
        </label>
    }
}

/// AHV and PK per month; an empty field uses the estimate shown in it.
#[component]
fn PensionInputs(editor: PlanDraft) -> impl IntoView {
    type Get = fn(&Assumptions) -> Option<f64>;
    type Set = fn(&mut Assumptions, Option<f64>);
    let draft = editor.draft;
    let field = move |label: &'static str,
                      key: &'static str,
                      hint: &'static str,
                      get: Get,
                      set: Set,
                      estimate: fn(&Assumptions) -> f64| {
        let placeholder =
            Signal::derive(move || draft.with(|p| format!("Schätzung {}", format_amount(estimate(&p.assumptions)))));
        view! {
            <NumberField label unit="CHF" optional=true hint placeholder
                path=format!("assumptions.{key}")
                value=Signal::derive(move || draft.with(|p| get(&p.assumptions)))
                error=error_at(editor, format!("assumptions.{key}"))
                on_change={move |v: Option<f64>| draft.update(|p| set(&mut p.assumptions, v))} />
        }
    };
    view! {
        <fieldset class="form-group">
            <legend>"Renten pro Monat"</legend>
            {field("AHV-Rente", "ahvMonthly",
                "Leer lassen: Schätzung aus dem Lohn. Genau: Rentenvorausberechnung der Ausgleichskasse. Die 13. AHV-Rente rechnet die App dazu.",
                |a| a.ahv_monthly, |a, v| a.ahv_monthly = v, estimated_ahv_monthly)}
            {field("Pensionskasse", "pensionFundMonthly",
                "Leer lassen: Schätzung (25 % des Lohns). Genau: «voraussichtliche Altersrente» auf dem PK-Ausweis, pro Jahr ÷ 12. Sie gilt in Franken des Pensionierungsjahres; die App rechnet sie mit der Inflation in heutige Kaufkraft um.",
                |a| a.pension_fund_monthly, |a, v| a.pension_fund_monthly = v, estimated_pension_fund_at_retirement)}
        </fieldset>
    }
}

#[component]
fn AssumptionsSection(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    view! {
        <div class="form-groups">
            {ASSUMPTION_GROUPS.iter().map(|(title, fields)| view! {
                <fieldset class="form-group">
                    <legend>{*title}</legend>
                    {fields.iter().map(|f| {
                        let field = f.field;
                        if field == AssumptionField::SalaryPaymentsPerYear {
                            return view! { <SalaryPaymentsSelect editor /> }.into_any();
                        }
                        view! {
                            <NumberField
                                label=field.label()
                                path=format!("assumptions.{}", field.key())
                                unit=f.unit.unwrap_or_default()
                                percent=f.percent
                                hint=f.hint
                                value=Signal::derive(move || Some(draft.with(|p| field.get(&p.assumptions))))
                                error=error_at(editor, format!("assumptions.{}", field.key()))
                                on_change={move |v: Option<f64>| draft.update(|p| field.set(&mut p.assumptions, v.unwrap_or(f64::NAN)))}
                            />
                        }.into_any()
                    }).collect_view()}
                </fieldset>
            }).collect_view()}
            <PensionInputs editor />
            <CalculationSettings editor />
        </div>
    }
}

/// Two choices about how the projection counts.
#[component]
fn CalculationSettings(editor: PlanDraft) -> impl IntoView {
    type Get = fn(&Assumptions) -> bool;
    type Set = fn(&mut Assumptions, bool);
    let draft = editor.draft;
    let setting = move |label: &'static str, hint: &'static str, get: Get, set: Set| {
        view! {
            <div class="setting">
                <label class="checkbox">
                    <input type="checkbox"
                        prop:checked=move || draft.with(|p| get(&p.assumptions))
                        on:change=move |ev| draft.update(|p| set(&mut p.assumptions, event_target_checked(&ev))) />
                    {label}
                </label>
                <span class="field__hint">{hint}</span>
            </div>
        }
    };
    view! {
        <fieldset class="form-group">
            <legend>"Rechnung"</legend>
            {setting("Liquidität fürs Alter einrechnen",
                "Angehakt: Notgroschen und andere Liquidität zählen zum Vermögen, aus dem deine Rente kommt. Sonst bleiben sie Reserve.",
                |a| a.cash_counts_for_retirement, |a, v| a.cash_counts_for_retirement = v)}
            {setting("Sparraten steigen mit der Inflation",
                "Angehakt: Du sparst jedes Jahr um die Inflation mehr, z. B. weil dein Lohn mitwächst. Sonst bleibt der Betrag gleich.",
                |a| a.contributions_grow_with_inflation, |a, v| a.contributions_grow_with_inflation = v)}
        </fieldset>
    }
}

#[component]
fn AssetRow(editor: PlanDraft, id: String) -> impl IntoView {
    let draft = editor.draft;
    let index = {
        let id = id.clone();
        Memo::new(move |_| draft.with(|p| p.assets.iter().position(|a| a.id == id)))
    };
    let path = move |field: &'static str| Signal::derive(move || Some(format!("assets.{}.{field}", index.get()?)));
    let err = move |field: &'static str| {
        Signal::derive(move || {
            let path = path(field).get()?;
            editor.issues.with(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
        })
    };
    // Reads a field of this asset; None once the asset is gone.
    let read = {
        let id = id.clone();
        move |get: fn(&finanzapp_core::Asset) -> Option<f64>| {
            let id = id.clone();
            Signal::derive(move || draft.with(|p| p.assets.iter().find(|a| a.id == id).and_then(get)))
        }
    };
    let write = {
        let id = id.clone();
        move |set: fn(&mut finanzapp_core::Asset, Option<f64>)| {
            let id = id.clone();
            Callback::new(move |v: Option<f64>| {
                draft.update(|p| {
                    if let Some(a) = asset_mut(p, &id) {
                        set(a, v)
                    }
                })
            })
        }
    };
    let name = {
        let id = id.clone();
        move || draft.with(|p| p.assets.iter().find(|a| a.id == id).map(|a| a.name.clone()).unwrap_or_default())
    };
    let category = {
        let id = id.clone();
        move || draft.with(|p| p.assets.iter().find(|a| a.id == id).map(|a| a.category))
    };
    let id_name = id.clone();
    let id_category = id.clone();
    let id_remove = id.clone();
    let name_for_label = name.clone();

    view! {
        <fieldset class="asset-row">
            <label class="field" class:field--invalid=move || err("name").get().is_some()>
                <span class="field__label">"Name"</span>
                <input
                    data-path=move || path("name").get()
                    prop:value=name
                    on:input=move |ev| {
                        let value = event_target_value(&ev);
                        draft.update(|p| if let Some(a) = asset_mut(p, &id_name) { a.name = value });
                    }
                />
            </label>
            <label class="field">
                <span class="field__label">"Kategorie"</span>
                <select data-path=move || path("category").get() on:change=move |ev| {
                    if let Some(c) = AssetCategory::from_key(&event_target_value(&ev)) {
                        draft.update(|p| if let Some(a) = asset_mut(p, &id_category) { a.category = c });
                    }
                }>
                    {AssetCategory::ALL.into_iter().map(|c| {
                        let category = category.clone();
                        view! { <option value=c.key() prop:selected=move || category() == Some(c)>{c.label()}</option> }
                    }).collect_view()}
                </select>
            </label>
            <NumberField label="Stand heute" unit="CHF" value=read(|a| Some(a.balance)) error=err("balance") path=path("balance")
                on_change=write(|a, v| a.balance = v.unwrap_or(f64::NAN)) />
            <NumberField label="Sparen / Monat" unit="CHF" value=read(|a| Some(a.monthly_contribution)) error=err("monthlyContribution") path=path("monthlyContribution")
                on_change=write(|a, v| a.monthly_contribution = v.unwrap_or(f64::NAN)) />
            <NumberField label="Rendite p.a." percent=true value=read(|a| Some(a.expected_return)) error=err("expectedReturn") path=path("expectedReturn")
                on_change=write(|a, v| a.expected_return = v.unwrap_or(f64::NAN)) />
            <NumberField label="Kurs (optional)" unit="CHF" optional=true value=read(|a| a.unit_price) error=err("unitPrice") path=path("unitPrice")
                hint="Preis pro Stück, z. B. für Bitcoin. Die Auswertung zeigt dann den Kurs bei der Pensionierung."
                on_change=write(|a, v| a.unit_price = v) />
            <button
                type="button"
                class="button button--ghost"
                aria-label=move || format!("{} entfernen", name_for_label())
                on:click=move |_| {
                    if confirm(&remove_asset_question(&draft.get_untracked(), &id_remove)) {
                        draft.update(|p| remove_asset(p, &id_remove));
                    }
                }
            >
                "Entfernen"
            </button>
        </fieldset>
    }
}

#[component]
fn AssetsSection(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    view! {
        <div class="asset-list">
            <For
                each=move || draft.with(|p| p.assets.iter().map(|a| a.id.clone()).collect::<Vec<_>>())
                key=|id| id.clone()
                children=move |id| view! { <AssetRow editor id /> }
            />
            {move || draft.with(|p| p.pillar3a_excess().map(|excess| view! {
                <p class="form-note" role="status">
                    "In die Säule 3a sind " {format_amount(p.pillar3a_yearly_contribution())} " pro Jahr geplant, "
                    {format_amount(excess)} " mehr als das Maximum von " {format_amount(p.assumptions.pillar3a_max_yearly)}
                    ". Mehr lässt sich nicht einzahlen: Senke die Sparrate oder spare den Rest frei an."
                </p>
            }))}
            <button type="button" class="button" on:click=move |_| draft.update(add_asset)>"+ Anlage hinzufügen"</button>
        </div>
    }
}

/// The question before removing an asset, saying how many recorded years go with it.
fn remove_asset_question(plan: &FinancialPlan, id: &str) -> String {
    let name = plan.assets.iter().find(|a| a.id == id).map(|a| a.name.trim()).unwrap_or_default();
    let name = if name.is_empty() { "Diese Anlage" } else { name };
    let years = plan
        .history
        .iter()
        .filter(|s| [&s.balances, &s.contributions].iter().any(|m| m.get(id).is_some_and(|v| *v != 0.0)))
        .count();
    match years {
        0 => format!("«{name}» entfernen?"),
        1 => format!("«{name}» entfernen? Auch die Werte in der Historie (1 Jahr) werden gelöscht."),
        n => format!("«{name}» entfernen? Auch die Werte in der Historie ({n} Jahre) werden gelöscht."),
    }
}

fn asset_ids(plan: &FinancialPlan) -> Vec<(String, String)> {
    plan.assets.iter().map(|a| (a.id.clone(), a.name.clone())).collect()
}

#[component]
fn HistoryCell(editor: PlanDraft, year: i32, asset_id: String) -> impl IntoView {
    let draft = editor.draft;
    let index = Memo::new(move |_| draft.with(|p| p.history.iter().position(|s| s.year == year)));
    let label = {
        let asset_id = asset_id.clone();
        move || {
            draft.with(|p| {
                let name =
                    p.assets.iter().find(|a| a.id == asset_id).map(|a| a.name.trim().to_owned()).unwrap_or_default();
                if name.is_empty() { "Anlage ohne Name".to_owned() } else { name }
            })
        }
    };
    let field_path = {
        let asset_id = asset_id.clone();
        move |field: &'static str| {
            let asset_id = asset_id.clone();
            Signal::derive(move || Some(format!("history.{}.{field}.{asset_id}", index.get()?)))
        }
    };
    let field_error = {
        let field_path = field_path.clone();
        move |field: &'static str| {
            let path = field_path(field);
            Signal::derive(move || {
                let path = path.get()?;
                editor.issues.with(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
            })
        }
    };
    let value_of = {
        let asset_id = asset_id.clone();
        move |balances: bool| {
            let asset_id = asset_id.clone();
            Signal::derive(move || {
                draft.with(|p| {
                    let snapshot = p.history.iter().find(|s| s.year == year)?;
                    let amounts = if balances { &snapshot.balances } else { &snapshot.contributions };
                    Some(amounts.get(&asset_id).copied().unwrap_or(0.0))
                })
            })
        }
    };
    let id_balance = asset_id.clone();
    let id_contribution = asset_id.clone();

    view! {
        <td data-label=label>
            <div class="history-cell">
                <NumberField label="Stand Ende Jahr" unit="CHF" value=value_of(true) error=field_error("balances") path=field_path("balances")
                    on_change={move |v: Option<f64>| draft.update(|p| set_snapshot_balance(p, year, &id_balance, v.unwrap_or(f64::NAN)))} />
                <NumberField label="Eingezahlt" unit="CHF" value=value_of(false) error=field_error("contributions") path=field_path("contributions")
                    on_change={move |v: Option<f64>| draft.update(|p| set_snapshot_contribution(p, year, &id_contribution, v.unwrap_or(f64::NAN)))} />
            </div>
        </td>
    }
}

#[component]
fn HistorySection(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    let current_year = move || draft.with(|p| p.assumptions.current_year());
    let past_year = move || draft.with(next_past_year);
    let assets = move || draft.with(asset_ids);

    view! {
        <div>
            <p class="muted">
                "Tatsächliche Werte vergangener Jahre: Stand am Jahresende und im Jahr eingezahlter Betrag "
                "(Entnahmen negativ). Daraus berechnet der Reiter «Rendite» die erzielte Rendite. "
                "«Jahr abschliessen» fragt die Stände am 31.12." {current_year}
                " und die Einzahlungen ab und wechselt ins Folgejahr. Frühere Jahre fügst du mit «Jahr " {past_year} " hinzufügen» nachträglich ein."
            </p>
            <div class="table-scroll">
                <table class="table history-table">
                    <thead>
                        <tr>
                            <th>"Jahr"</th>
                            <For each=assets key=|a| a.clone() children=|(_, name)| view! { <th>{name}</th> } />
                            <th></th>
                        </tr>
                    </thead>
                    <tbody>
                        <For
                            each=move || draft.with(|p| p.history.iter().map(|s| s.year).collect::<Vec<_>>())
                            key=|year| *year
                            children=move |year| view! {
                                <tr>
                                    <td class="history-table__year">{year}</td>
                                    <For
                                        each=move || draft.with(|p| p.assets.iter().map(|a| a.id.clone()).collect::<Vec<_>>())
                                        key=|id| id.clone()
                                        children=move |asset_id| view! { <HistoryCell editor year asset_id /> }
                                    />
                                    <td class="history-table__actions">
                                        <button type="button" class="button button--ghost"
                                            on:click=move |_| {
                                                if confirm(&format!("Die Werte von {year} aus der Historie löschen?")) {
                                                    draft.update(|p| remove_snapshot(p, year));
                                                }
                                            }>
                                            "Entfernen"
                                        </button>
                                    </td>
                                </tr>
                            }
                        />
                    </tbody>
                </table>
            </div>
            <div class="button-row">
                <button type="button" class="button" on:click=move |_| draft.update(add_past_year)>
                    "+ Jahr " {past_year} " hinzufügen"
                </button>
                <button type="button" class="button" on:click=move |_| editor.closing_year.set(true)>
                    "Jahr " {current_year} " abschliessen …"
                </button>
            </div>
        </div>
    }
}

#[component]
pub fn PlanForm(editor: PlanDraft) -> impl IntoView {
    view! {
        <section class="card">
            <h2>"Eingaben"</h2>
            <h3>"Annahmen"</h3>
            <AssumptionsSection editor />
            <h3>"Anlagen"</h3>
            <AssetsSection editor />
            <h3>"Historie"</h3>
            <HistorySection editor />
        </section>
    }
}
