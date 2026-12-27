//! Which meals of the day exist, when they are planned and how far ahead.

use leptos::prelude::*;
use mahlzeiten_core::labels::{EFFORTS, weekday_names};
use mahlzeiten_core::validation::{MAX_HORIZON_DAYS, MAX_REPEAT_DAYS};
use mahlzeiten_core::{
    Effort, add_slot, move_slot, remove_slot, rename_slot, set_horizon_days, set_min_repeat_days, set_slot_rule,
};
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::info::Info;

use crate::browser::confirm;
use crate::plan_ctx::use_plan;

fn error_at(path: &str) -> Option<String> {
    let ctx = use_plan();
    ctx.validation
        .with(|v| v.as_ref().err().and_then(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone())))
}

/// A whole number of days; an empty field is kept as invalid (-1) until it is filled in.
#[component]
fn DaysField(
    label: &'static str,
    /// Explanation behind an info symbol next to the label.
    info: &'static str,
    max: i64,
    error_path: &'static str,
    #[prop(into)] value: Signal<i64>,
    #[prop(into)] on_change: Callback<i64>,
) -> impl IntoView {
    let error = move || error_at(error_path);
    view! {
        <label class="field" class:field--invalid=move || error().is_some()>
            <span class="field__label">{label} <Info about=label>{info}</Info></span>
            <input type="number" aria-label=label inputmode="numeric" min="0" max=max.to_string() step="1"
                prop:value=move || { let v = value.get(); if v < 0 { String::new() } else { v.to_string() } }
                on:input=move |ev| {
                    let text = event_target_value(&ev);
                    let parsed = text.trim().parse::<f64>().ok().filter(|v| v.fract() == 0.0).map_or(-1, |v| v as i64);
                    on_change.run(parsed);
                } />
            {move || error().map(|e| view! { <span class="field__error">{e}</span> })}
        </label>
    }
}

#[component]
pub fn SettingsForm() -> impl IntoView {
    let ctx = use_plan();
    let slots = Memo::new(move |_| ctx.plan.with(|p| p.settings.slots.clone()));

    let remove = move |slot_id: String, name: String| {
        let uses = ctx.plan.with_untracked(|p| p.entries.iter().filter(|e| e.slot_id == slot_id).count());
        let message = if uses > 0 {
            trf!(
                "«{name}» entfernen? {uses} Einträge im Plan (auch im Verlauf) werden ebenfalls entfernt.",
                "Remove “{name}”? {uses} entries in the plan (also in the past) are removed too."
            )
        } else {
            trf!("«{name}» entfernen?", "Remove “{name}”?")
        };
        if confirm(&message) {
            ctx.edit(|p| remove_slot(p, &slot_id));
        }
    };

    let count = move || slots.with(Vec::len);
    let slot_row = move |id: String| {
        let index = {
            let id = id.clone();
            Memo::new(move |_| slots.with(|list| list.iter().position(|s| s.id == id).unwrap_or(0)))
        };
        let name = {
            let id = id.clone();
            Memo::new(move |_| {
                slots.with(|list| {
                    list.iter().find(|s| s.id == id).map(|s| s.shown_name().to_owned()).unwrap_or_default()
                })
            })
        };
        let error = move || error_at(&format!("settings.slots.{}.name", index.get()));
        let (rename_id, up_id, down_id, remove_id) = (id.clone(), id.clone(), id.clone(), id);
        view! {
            <li class="slot-row">
                <label class="field field--text" class:field--invalid=move || error().is_some()>
                    <span class="visually-hidden">{tr("Name", "Name")}</span>
                    <input prop:value=move || name.get() maxlength="100"
                        on:input=move |ev| { let value = event_target_value(&ev); ctx.edit(|p| rename_slot(p, &rename_id, &value)); } />
                    {move || error().map(|e| view! { <span class="field__error">{e}</span> })}
                </label>
                <span class="row-actions">
                    <button type="button" class="button button--ghost button--icon" aria-label=tr("Nach oben", "Up") disabled=move || index.get() == 0
                        on:click=move |_| ctx.edit(|p| move_slot(p, &up_id, -1))>"↑"</button>
                    <button type="button" class="button button--ghost button--icon" aria-label=tr("Nach unten", "Down") disabled=move || index.get() + 1 == count()
                        on:click=move |_| ctx.edit(|p| move_slot(p, &down_id, 1))>"↓"</button>
                    <button type="button" class="button button--ghost button--icon" aria-label=move || trf!("{} entfernen", "Remove {}", name.get())
                        disabled=move || count() == 1 on:click=move |_| remove(remove_id.clone(), name.get_untracked())>"✕"</button>
                </span>
            </li>
        }
    };

    let week_rows = move || {
        let list = slots.get();
        weekday_names()
            .iter()
            .enumerate()
            .map(|(day, day_name)| {
                let cells = list
                    .iter()
                    .map(|slot| {
                        let slot_id = slot.id.clone();
                        let rule_id = slot.id.clone();
                        let current = Memo::new(move |_| {
                            ctx.plan.with(|p| {
                                p.settings.week.get(day).and_then(|rules| rules.iter().find(|r| r.slot_id == rule_id)).map(|r| r.max_effort)
                            })
                        });
                        let options = EFFORTS
                            .iter()
                            .map(|effort| {
                                let effort = *effort;
                                view! {
                                    <option value=effort.key() selected=move || current.get() == Some(effort)>{effort.max_label()}</option>
                                }
                            })
                            .collect_view();
                        view! {
                            <td>
                                <select aria-label=trf!("{} am {day_name}", "{} on {day_name}", slot.shown_name()) class:select--off=move || current.get().is_none()
                                    on:change=move |ev| {
                                        let effort = Effort::from_key(&event_target_value(&ev));
                                        ctx.edit(|p| set_slot_rule(p, day, &slot_id, effort));
                                    }>
                                    <option value="" selected=move || current.get().is_none()>{tr("– nicht planen –", "– do not plan –")}</option>
                                    {options}
                                </select>
                            </td>
                        }
                    })
                    .collect_view();
                view! { <tr><td>{*day_name}</td>{cells}</tr> }
            })
            .collect_view()
    };

    view! {
        <div class="stack">
            <section class="card">
                <h2>
                    {tr("Mahlzeiten am Tag", "Meals of the day")}
                    <Info about=tr("Mahlzeiten am Tag", "Meals of the day")>{tr("Welche Mahlzeiten ihr plant, in der Reihenfolge des Tages.", "Which meals you plan, in the order of the day.")}</Info>
                </h2>
                <ul class="slots">
                    <For each=move || slots.with(|l| l.iter().map(|s| s.id.clone()).collect::<Vec<_>>()) key=|id| id.clone() children=slot_row />
                </ul>
                <button type="button" class="button" on:click=move |_| ctx.edit(add_slot)>{tr("+ Mahlzeit hinzufügen", "+ Add meal")}</button>
            </section>

            <section class="card">
                <h2>
                    {tr("Wochenablauf", "Week")}
                    <Info about=tr("Wochenablauf", "Week")>
                        {tr("Pro Wochentag: welche Mahlzeiten geplant werden und wie viel Aufwand drinliegt. ", "For each weekday: which meals are planned and how much effort is possible. ")}
                        {tr("Aufwändige Gerichte werden nur dort vorgeschlagen, wo «auch aufwändig» steht.", "Elaborate dishes are only suggested where it says “also elaborate”.")}
                    </Info>
                </h2>
                <div class="table-scroll">
                    <table class="table week-table">
                        <thead>
                            <tr>
                                <th>{tr("Tag", "Day")}</th>
                                {move || slots.get().into_iter().map(|s| view! { <th>{s.shown_name().to_owned()}</th> }).collect_view()}
                            </tr>
                        </thead>
                        <tbody>{week_rows}</tbody>
                    </table>
                </div>
            </section>

            <section class="card">
                <h2>{tr("Planung", "Planning")}</h2>
                <div class="form-groups">
                    <DaysField label=tr("Plan reicht (Tage)", "Plan covers (days)") max=MAX_HORIZON_DAYS error_path="settings.horizonDays"
                        info=tr("Wie viele Tage ab heute der Plan zeigt und vorschlägt, z. B. 14 für zwei Wochen.", "How many days from today the plan shows and suggests, e.g. 14 for two weeks.")
                        value=Signal::derive(move || ctx.plan.with(|p| p.settings.horizon_days))
                        on_change=move |v| ctx.edit(|p| set_horizon_days(p, v)) />
                    <DaysField label=tr("Frühestens wieder nach (Tagen)", "Again after (days) at the earliest") max=MAX_REPEAT_DAYS error_path="settings.minRepeatDays"
                        info=tr("Ein Gericht wird innerhalb dieser Anzahl Tage nicht nochmals vorgeschlagen.", "A dish is not suggested again within this number of days.")
                        value=Signal::derive(move || ctx.plan.with(|p| p.settings.min_repeat_days))
                        on_change=move |v| ctx.edit(|p| set_min_repeat_days(p, v)) />
                </div>
            </section>
        </div>
    }
}
