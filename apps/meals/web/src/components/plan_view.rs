//! The plan for the coming days, plus the recent past that counts as history.

use leptos::ev::DragEvent;
use leptos::prelude::*;
use mahlzeiten_core::dates::{add_days, date_range, iso_week, weekday_index};
use mahlzeiten_core::format::format_day;
use mahlzeiten_core::{
    EntryContent, EntryKind, IsoDate, MealPlan, SlotRef, find_entry, plan_dates, reroll_slot, rules_for_date,
    set_entry, suggest_plan, swap_entries, toggle_pinned,
};
use recipes::shopping_link::ToShopping;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::handover::use_handover;
use spaces_web::components::info::Info;
use spaces_web::tabs::slide_marker;
use take_over::send::ToListButton;

use super::parts::{MealPhoto, PhotoOf};
use crate::browser::{clear_after_a_moment, compare_names, random_seed};
use crate::plan_ctx::{PlanCtx, use_plan};

const HISTORY_DAYS: i64 = 14;
const DRAG_TYPE: &str = "application/x-meal-slot";

fn value_of(plan: &MealPlan, date: &str, slot_id: &str) -> String {
    match find_entry(plan, date, slot_id) {
        None => String::new(),
        Some(entry) => match entry.kind {
            EntryKind::Meal => format!("meal:{}", entry.meal_id.clone().unwrap_or_default()),
            EntryKind::Out => "out".into(),
            EntryKind::Leftovers => "leftovers".into(),
        },
    }
}

fn content_of(value: &str) -> Option<EntryContent> {
    match value {
        "" => None,
        "out" => Some(EntryContent::Out),
        "leftovers" => Some(EntryContent::Leftovers),
        other => other.strip_prefix("meal:").map(|id| EntryContent::Meal(id.to_owned())),
    }
}

#[derive(Clone, Copy)]
struct Moves {
    moving: RwSignal<Option<SlotRef>>,
    notice: RwSignal<Option<String>>,
}

impl Moves {
    fn swap(self, ctx: PlanCtx, source: SlotRef, target: SlotRef) {
        ctx.edit(|p| swap_entries(p, &source, &target));
        self.moving.set(None);
    }

    fn reroll(self, ctx: PlanCtx, slot: SlotRef) {
        let seed = random_seed();
        match ctx.plan.with_untracked(|p| reroll_slot(p, &slot, seed)) {
            None => self.notice.set(Some(trf!(
                "Für {} passt gerade kein anderes Gericht (Aufwand, Abstand oder Mahlzeit). Wähle direkt eines aus der Liste.", "No other dish fits {} at the moment (effort, interval or meal). Choose one directly from the list.",
                format_day(&slot.date)
            ))),
            Some(next) => {
                self.notice.set(None);
                ctx.edit(|p| *p = next);
            }
        }
    }
}

fn dragged_slot(ev: &DragEvent) -> Option<SlotRef> {
    let data = ev.data_transfer()?.get_data(DRAG_TYPE).ok()?;
    serde_json::from_str(&data).ok()
}

fn carries_slot(ev: &DragEvent) -> bool {
    ev.data_transfer().is_some_and(|t| t.types().iter().any(|v| v.as_string().as_deref() == Some(DRAG_TYPE)))
}

#[component]
fn SlotCell(date: IsoDate, slot_id: String, moves: Moves) -> impl IntoView {
    let ctx = use_plan();
    let drag_over = RwSignal::new(false);
    let here = SlotRef { date: date.clone(), slot_id: slot_id.clone() };
    let is_past = Memo::new({
        let date = date.clone();
        move |_| ctx.today.with(|t| date < *t)
    });
    let entry = {
        let (date, slot_id) = (date.clone(), slot_id.clone());
        Memo::new(move |_| ctx.plan.with(|p| find_entry(p, &date, &slot_id).cloned()))
    };
    let meal = Memo::new(move |_| {
        let entry = entry.get().filter(|e| e.kind == EntryKind::Meal)?;
        ctx.plan.with(|p| p.meal(entry.meal_id.as_deref().unwrap_or_default()).cloned())
    });
    let rule = {
        let (date, slot_id) = (date.clone(), slot_id.clone());
        Memo::new(move |_| ctx.plan.with(|p| rules_for_date(p, &date).iter().find(|r| r.slot_id == slot_id).cloned()))
    };
    let slot_name = {
        let slot_id = slot_id.clone();
        Memo::new(move |_| {
            ctx.plan.with(|p| {
                p.settings.slots.iter().find(|s| s.id == slot_id).map_or("?".to_owned(), |s| s.shown_name().to_owned())
            })
        })
    };
    let is_source = {
        let here = here.clone();
        Memo::new(move |_| moves.moving.with(|m| m.as_ref() == Some(&here)))
    };
    let is_target = Memo::new(move |_| moves.moving.with(Option::is_some) && !is_source.get());
    let state = move || match entry.get() {
        None => "empty",
        Some(e) if e.pinned || e.kind != EntryKind::Meal => "pinned",
        Some(_) => "suggested",
    };
    let too_much_effort = move || {
        meal.with(|m| rule.with(|r| matches!((m, r), (Some(m), Some(r)) if m.effort.rank() > r.max_effort.rank())))
    };

    let pin = {
        let (date, slot_id) = (date.clone(), slot_id.clone());
        move |_| ctx.edit(|p| toggle_pinned(p, &date, &slot_id))
    };
    let reroll = {
        let here = here.clone();
        move |_| moves.reroll(ctx, here.clone())
    };
    let start_move = {
        let here = here.clone();
        move |_| moves.moving.set(if is_source.get_untracked() { None } else { Some(here.clone()) })
    };
    let drag_start = {
        let here = here.clone();
        move |ev: DragEvent| {
            if let Some(transfer) = ev.data_transfer() {
                let _ = transfer.set_data(DRAG_TYPE, &serde_json::to_string(&here).unwrap_or_default());
                transfer.set_effect_allowed("move");
            }
        }
    };
    let drop = {
        let here = here.clone();
        move |ev: DragEvent| {
            ev.prevent_default();
            drag_over.set(false);
            if let Some(source) = dragged_slot(&ev) {
                moves.swap(ctx, source, here.clone());
            }
        }
    };
    let swap_here = {
        let here = here.clone();
        move |_| {
            if let Some(source) = moves.moving.get_untracked() {
                moves.swap(ctx, source, here.clone());
            }
        }
    };
    let choose = {
        let (date, slot_id) = (date.clone(), slot_id.clone());
        move |ev| {
            let content = content_of(&event_target_value(&ev));
            ctx.edit(|p| set_entry(p, &date, &slot_id, content, true));
        }
    };
    let value = {
        let (date, slot_id) = (date.clone(), slot_id.clone());
        Memo::new(move |_| ctx.plan.with(|p| value_of(p, &date, &slot_id)))
    };
    let options = move || {
        // A linked recipe that lost its star is only offered where it already stands.
        let mut meals: Vec<(String, String, bool)> = ctx.plan.with(|p| {
            p.meals
                .iter()
                .filter(|m| !m.dropped || value.with(|v| *v == format!("meal:{}", m.id)))
                .map(|m| (m.id.clone(), m.name.clone(), m.active))
                .collect()
        });
        meals.sort_by(|a, b| compare_names(&a.1, &b.1));
        meals
            .into_iter()
            .map(|(id, name, active)| {
                let option_value = format!("meal:{id}");
                let selected = {
                    let option_value = option_value.clone();
                    move || value.with(|v| *v == option_value)
                };
                let label = format!(
                    "{}{}",
                    if name.is_empty() { tr("(ohne Name)", "(no name)") } else { &name },
                    if active { "" } else { tr(" (pausiert)", " (paused)") }
                );
                view! { <option value=option_value selected=selected>{label}</option> }
            })
            .collect_view()
    };
    let aria = {
        let date = date.clone();
        move || trf!("{} am {}", "{} on {}", slot_name.get(), format_day(&date))
    };

    view! {
        <div class=move || format!("cell cell--{}", state())
            class:cell--source=move || is_source.get()
            class:cell--target=move || is_target.get()
            class:cell--dragover=move || drag_over.get()
            on:dragover=move |ev: DragEvent| { if carries_slot(&ev) { ev.prevent_default(); drag_over.set(true); } }
            on:dragleave=move |_| drag_over.set(false)
            on:drop=drop>
            <div class="cell__head">
                <span class="cell__slot">{move || slot_name.get()}</span>
                {move || rule.get().map(|r| view! { <span class="cell__rule">{r.max_effort.max_label()}</span> })}
                <span class="cell__actions">
                    {move || entry.get().filter(|e| e.kind == EntryKind::Meal).map(|e| {
                        let pinned = e.pinned;
                        view! {
                            <button type="button" class="icon-button" class:icon-button--on=pinned
                                aria-pressed=pinned.to_string()
                                title=if pinned { tr("Fixiert – Lösen", "Pinned – unpin") } else { tr("Fixieren (bleibt bei neuem Vorschlag)", "Pin (stays with a new suggestion)") }
                                aria-label=if pinned { tr("Lösen", "Unpin") } else { tr("Fixieren", "Pin") } on:click=pin.clone()>
                                "📌"
                            </button>
                        }
                    })}
                    <Show when=move || !is_past.get()>
                        <button type="button" class="icon-button" title=tr("Anderes Gericht vorschlagen", "Suggest another dish")
                            aria-label=tr("Anderes Gericht vorschlagen", "Suggest another dish") on:click=reroll.clone()>
                            "🎲"
                        </button>
                    </Show>
                    <button type="button" class="icon-button drag-handle" class:icon-button--on=move || is_source.get()
                        draggable="true" title=tr("Verschieben: ziehen oder antippen und Ziel wählen", "Move: drag, or tap and choose where to") aria-label=tr("Verschieben", "Move")
                        on:click=start_move on:dragstart=drag_start>
                        "⇄"
                    </button>
                </span>
            </div>
            <div class="cell__body">
                {move || meal.get().map(|m| {
                    let of = PhotoOf::from(&m);
                    view! { <MealPhoto of=of class="cell__photo" /> }
                })}
                <div class="cell__main">
                    {move || if is_target.get() {
                        view! {
                            <button type="button" class="button button--primary cell__drop" on:click=swap_here.clone()>
                                {tr("Hierhin tauschen", "Swap here")}
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <select class="cell__select" aria-label=aria.clone() on:change=choose.clone()>
                                <option value="" selected=move || value.with(String::is_empty)>{tr("– leer –", "– empty –")}</option>
                                <optgroup label=tr("Gerichte", "Dishes")>{options}</optgroup>
                                <optgroup label=tr("Anderes", "Other")>
                                    <option value="out" selected=move || value.with(|v| v == "out")>{EntryKind::Out.label()}</option>
                                    <option value="leftovers" selected=move || value.with(|v| v == "leftovers")>{EntryKind::Leftovers.label()}</option>
                                </optgroup>
                            </select>
                        }.into_any()
                    }}
                    <span class="cell__meta">
                        <Show when=move || state() == "suggested">
                            <span class="tag tag--suggested">{tr("Vorschlag", "Suggestion")}</span>
                        </Show>
                        {move || meal.get().map(|m| view! { <span>{m.effort.label()}</span> })}
                        <Show when=too_much_effort>
                            <span class="cell__warn">{tr("aufwändiger als vorgesehen", "more elaborate than intended")}</span>
                        </Show>
                    </span>
                </div>
            </div>
        </div>
    }
}

/// The slots shown on a day: those planned on the weekday plus any other slot that holds an entry.
#[component]
fn DayRow(date: IsoDate, show_week: bool, moves: Moves) -> impl IntoView {
    let ctx = use_plan();
    let slot_ids = {
        let date = date.clone();
        Memo::new(move |_| {
            ctx.plan.with(|p| {
                let rules = rules_for_date(p, &date);
                p.settings
                    .slots
                    .iter()
                    .map(|s| s.id.clone())
                    .filter(|id| rules.iter().any(|r| r.slot_id == *id) || find_entry(p, &date, id).is_some())
                    .collect::<Vec<_>>()
            })
        })
    };
    let relative = {
        let date = date.clone();
        move || {
            ctx.today.with(|today| {
                if date == *today {
                    Some(tr("Heute", "Today"))
                } else if date == add_days(today, 1) {
                    Some(tr("Morgen", "Tomorrow"))
                } else {
                    None
                }
            })
        }
    };
    let is_today = {
        let date = date.clone();
        move || ctx.today.with(|t| *t == date)
    };
    let cells_date = date.clone();
    view! {
        {show_week.then(|| view! { <li class="week-divider" aria-hidden="true">{tr("KW ", "Week ")} {iso_week(&date)}</li> })}
        <li class="day" class:day--today=is_today>
            <div class="day__label">
                <span class="day__date">{format_day(&date)}</span>
                {move || relative().map(|label| view! { <span class="day__relative">{label}</span> })}
            </div>
            <div class="day__slots">
                <Show when=move || slot_ids.with(Vec::is_empty)>
                    <span class="muted day__none">{tr("nichts geplant", "nothing planned")}</span>
                </Show>
                <For each=move || slot_ids.get() key=|id| id.clone() let:slot_id>
                    <SlotCell date=cells_date.clone() slot_id moves />
                </For>
            </div>
        </li>
    }
}

#[component]
fn DayList(#[prop(into)] dates: Signal<Vec<IsoDate>>, moves: Moves) -> impl IntoView {
    let days = move || {
        dates.with(|dates| {
            dates
                .iter()
                .enumerate()
                .map(|(i, date)| (date.clone(), i == 0 || weekday_index(date) == 0))
                .collect::<Vec<_>>()
        })
    };
    view! {
        <ol class="days">
            <For each=days key=|day| day.clone() let:day>
                <DayRow date=day.0 show_week=day.1 moves />
            </For>
        </ol>
    }
}

#[component]
pub fn PlanView(#[prop(into)] on_go_to_meals: Callback<()>) -> impl IntoView {
    let ctx = use_plan();
    let moves = Moves { moving: RwSignal::new(None), notice: RwSignal::new(None) };
    Effect::new(move |_| {
        if moves.notice.with(Option::is_some) {
            clear_after_a_moment(moves.notice);
        }
    });
    let dates = Memo::new(move |_| ctx.today.with(|today| ctx.plan.with(|p| plan_dates(p, today))));
    let past_dates = Memo::new(move |_| {
        ctx.today.with(|today| {
            let mut dates = date_range(&add_days(today, -HISTORY_DAYS), HISTORY_DAYS);
            dates.reverse();
            dates
        })
    });
    let show_past = RwSignal::new(false);
    let days_row = NodeRef::<leptos::html::Div>::new();
    slide_marker(move || days_row.get().map(Into::into), move || show_past.track());
    let end = move || dates.with(|d| d.last().cloned()).unwrap_or_else(|| ctx.today.get());
    let open_slots = move || {
        ctx.plan.with(|p| {
            dates.with(|dates| {
                dates
                    .iter()
                    .map(|date| {
                        rules_for_date(p, date).iter().filter(|r| find_entry(p, date, &r.slot_id).is_none()).count()
                    })
                    .sum::<usize>()
            })
        })
    };
    let suggestions = move || {
        let (today, end) = (ctx.today.get(), end());
        ctx.plan.with(|p| {
            p.entries
                .iter()
                .filter(|e| e.date >= today && e.date <= end && e.kind == EntryKind::Meal && !e.pinned)
                .count()
        })
    };
    let has_active_meals = move || ctx.plan.with(|p| p.meals.iter().any(|m| m.can_be_suggested()));
    let summary = move || {
        let open = match open_slots() {
            0 => tr("Alle Plätze belegt", "All places filled").to_owned(),
            1 => tr("1 offener Platz", "1 open place").to_owned(),
            n => trf!("{n} offene Plätze", "{n} open places"),
        };
        let suggested = match suggestions() {
            0 => String::new(),
            1 => tr(" · 1 Vorschlag", " · 1 suggestion").to_owned(),
            n => trf!(" · {n} Vorschläge", " · {n} suggestions"),
        };
        format!("{open}{suggested}")
    };
    // What is not on the list yet, read from the online plan.
    // A memo, so the open dialog stays when the plan changes.
    let is_planned = Memo::new(move |_| {
        ctx.today
            .with(|today| ctx.plan.with(|p| p.entries.iter().any(|e| e.date >= *today && e.kind == EntryKind::Meal)))
    });
    let to_list = move || {
        let handover = use_handover()?;
        is_planned.get().then(|| {
            let what = ToShopping::Planned { space: handover.space_id.get_value() };
            view! { <ToListButton what handover label=tr("Alles auf die Einkaufsliste", "Everything to the shopping list") /> }
        })
    };
    let suggest = move |_| {
        let today = ctx.today.get_untracked();
        let seed = random_seed();
        ctx.edit(|p| *p = suggest_plan(p, &today, seed));
    };

    view! {
        <section class="card plan-head">
            <div class="plan-head__text">
                <h2>{tr("Plan ", "Plan ")} {move || format_day(&ctx.today.get())} " – " {move || format_day(&end())}
                    <Info about=tr("Plan", "Plan")>
                        {tr("📌 Fixiertes bleibt bei einem neuen Vorschlag. Mit ⇄ verschiebst du: ziehen oder antippen.", "📌 Pinned dishes stay with a new suggestion. ⇄ moves a dish: drag or tap.")}
                    </Info>
                </h2>
                <p class="muted">{summary}</p>
            </div>
            {move || if has_active_meals() {
                view! {
                    <button type="button" class="button button--primary" on:click=suggest>
                        {move || if suggestions() > 0 { tr("Neu vorschlagen", "Suggest again") } else { tr("Plan vorschlagen", "Suggest a plan") }}
                    </button>
                }.into_any()
            } else {
                view! {
                    <button type="button" class="button button--primary" on:click=move |_| on_go_to_meals.run(())>
                        {tr("Gerichte erfassen", "Enter dishes")}
                    </button>
                }.into_any()
            }}
            {to_list}
        </section>

        {move || moves.notice.get().map(|notice| view! {
            <p class="banner" role="status">
                {notice} " "
                <button type="button" class="link-button" on:click=move |_| moves.notice.set(None)>"OK"</button>
            </p>
        })}

        {move || moves.moving.get().map(|slot| view! {
            <p class="banner" role="status">
                {format_day(&slot.date)} {tr(" wählen: Tippe auf «Hierhin tauschen» beim Ziel. ", ": tap “Swap here” where it should go. ")}
                <button type="button" class="link-button" on:click=move |_| moves.moving.set(None)>{tr("Abbrechen", "Cancel")}</button>
            </p>
        })}

        <section class="card">
            <div class="tabs tabs--compact plan-days" role="tablist" aria-label=tr("Tage", "Days") node_ref=days_row>
                {[(false, tr("Ab heute", "From today")), (true, tr("Frühere Tage", "Earlier days"))].into_iter().map(|(past, label)| view! {
                    <button type="button" role="tab" aria-selected=move || (show_past.get() == past).to_string()
                        class="tab" class:tab--active=move || show_past.get() == past on:click=move |_| show_past.set(past)>
                        {label}
                    </button>
                }).collect_view()}
            </div>
            {move || if show_past.get() {
                view! {
                    <p class="muted">
                        {tr("Was an vergangenen Tagen im Plan steht, gilt als gegessen und bestimmt, wann ein Gericht wieder dran ist. ", "What is in the plan on past days counts as eaten and decides when a dish is due again. ")}
                        {tr("Wurde etwas anderes gekocht, hier korrigieren.", "If something else was cooked, correct it here.")}
                    </p>
                    <DayList dates=past_dates moves />
                }.into_any()
            } else {
                view! { <DayList dates=dates moves /> }.into_any()
            }}
        </section>
    }
}
