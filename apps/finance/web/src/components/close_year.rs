//! Year-end closing: asks for the actual balances and contributions of the
//! year that ends, then moves the plan to the next year.

use finanzapp_core::shown_name;
use finanzapp_core::{YearEndSnapshot, close_year_with, year_end_proposal};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::modal::Modal;
use super::number_field::NumberField;
use crate::draft::PlanDraft;

fn balance_error(value: f64) -> Option<String> {
    if !value.is_finite() {
        Some(tr("Bitte einen Betrag eingeben", "Please enter an amount").to_owned())
    } else if value < 0.0 {
        Some(tr("Darf nicht negativ sein", "Must not be negative").to_owned())
    } else {
        None
    }
}

fn contribution_error(value: f64) -> Option<String> {
    (!value.is_finite()).then(|| tr("Bitte einen Betrag eingeben", "Please enter an amount").to_owned())
}

fn is_complete(snapshot: &YearEndSnapshot) -> bool {
    snapshot.balances.values().all(|v| balance_error(*v).is_none())
        && snapshot.contributions.values().all(|v| contribution_error(*v).is_none())
}

/// The dialog, shown while `plan.closing_year` is set.
#[component]
pub fn CloseYearDialog(plan: PlanDraft) -> impl IntoView {
    move || plan.closing_year.get().then(|| view! { <CloseYearForm plan /> })
}

#[component]
fn CloseYearForm(plan: PlanDraft) -> impl IntoView {
    let values = RwSignal::new(plan.draft.with_untracked(year_end_proposal));
    let year = values.with_untracked(|v| v.year);
    let assets: Vec<(String, String)> = plan
        .draft
        .with_untracked(|p| p.assets.iter().map(|a| (a.id.clone(), shown_name(&a.name).to_owned())).collect());
    // In retirement money is taken out: the field asks for that, the plan keeps it negative.
    let retired = plan.draft.with_untracked(|p| p.assumptions.is_retired());
    let signed = move |v: f64| if retired { 0.0 - v } else { v };
    let close = move || plan.closing_year.set(false);
    let confirm = move |_| {
        let actual = values.get_untracked();
        plan.draft.update(|p| close_year_with(p, &actual));
        close();
    };

    let rows = assets
        .into_iter()
        .map(|(id, name)| {
            let (id_balance, id_contribution, id_read_balance, id_read_contribution) =
                (id.clone(), id.clone(), id.clone(), id);
            let balance = Signal::derive(move || values.with(|v| v.balances.get(&id_read_balance).copied()));
            let contribution =
                Signal::derive(move || values.with(|v| v.contributions.get(&id_read_contribution).copied()).map(signed));
            view! {
                <fieldset class="close-year__asset">
                    <legend>{name}</legend>
                    <NumberField label=tr("Stand am 31.12.", "Balance on 31.12.") unit="CHF" value=balance
                        error=Signal::derive(move || balance.get().and_then(balance_error))
                        on_change={move |v: Option<f64>| values.update(|s| {
                            s.balances.insert(id_balance.clone(), v.unwrap_or(f64::NAN));
                        })} />
                    <NumberField label=if retired { tr("Im Jahr entnommen", "Withdrawn in the year") } else { tr("Im Jahr eingezahlt", "Paid in during the year") } unit="CHF" value=contribution
                        error=Signal::derive(move || contribution.get().and_then(contribution_error))
                        on_change={move |v: Option<f64>| values.update(|s| {
                            s.contributions.insert(id_contribution.clone(), signed(v.unwrap_or(f64::NAN)));
                        })} />
                </fieldset>
            }
        })
        .collect_view();

    view! {
        <Modal label=trf!("Jahr {year} abschliessen", "Close the year {year}") on_close=move |()| close()>
            <div class="close-year stack">
                <h2>{tr("Jahr ", "Close the year ")} {year} {tr(" abschliessen", "")}</h2>
                <p class="muted">
                    {tr("Trag pro Anlage den tatsächlichen Stand am 31. Dezember ", "For each investment, enter the actual balance on 31 December ")} {year} {tr(" ein und wie viel du im Jahr ", " and how much you ")}
                    {if retired {
                        tr("entnommen hast (Einzahlungen negativ). Beides steht im Jahresauszug deiner Bank. Vorgeschlagen sind \
                         die heutigen Stände und die geplanten Entnahmen.", "withdrew during the year (payments in as negative amounts). Both are in the yearly statement of your bank. Suggested are today's balances and the planned withdrawals.")
                    } else {
                        tr("eingezahlt hast (Entnahmen negativ). Beides steht im Jahresauszug deiner Bank. Vorgeschlagen sind \
                         die heutigen Stände und die geplanten Sparraten.", "paid in during the year (withdrawals as negative amounts). Both are in the yearly statement of your bank. Suggested are today's balances and the planned savings.")
                    }}
                </p>
                <p class="muted">
                    {tr("Danach rechnet der Plan ab ", "After that the plan continues from ")} {year + 1} {tr(" weiter, und unter «Rendite» siehst du, was ", ", and under “Return” you see what ")} {year}
                    {tr(" tatsächlich gebracht hat.", " actually brought.")}
                </p>
                <div class="close-year__assets">{rows}</div>
                <div class="modal__actions">
                    <button type="button" class="button button--primary"
                        disabled=move || !values.with(is_complete) on:click=confirm>
                        {tr("Jahr ", "Close the year ")} {year} {tr(" abschliessen", "")}
                    </button>
                    <button type="button" class="button button--ghost" on:click=move |_| close()>{tr("Abbrechen", "Cancel")}</button>
                </div>
            </div>
        </Modal>
    }
}
