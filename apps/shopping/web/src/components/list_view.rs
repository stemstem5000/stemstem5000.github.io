//! The list itself: adding, ticking off by department, and the cart.

use einkaufen_core::quantity::{format_quantity, parse_entry};
use einkaufen_core::{
    Group, add_entries_in, entry_names, frequent, groups, open_by_department, open_elsewhere, running_out, set_done,
    still_enough, suggest,
};
use leptos::html;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::account::signed_in_user;

use super::item_dialog::ItemDialog;
use super::parts::ShopChoice;
use super::take_dialog::{Take, TakeDialog, Waiting};
use crate::browser::{clear_after_a_moment, local_today, random_id};
use crate::list_ctx::use_list;

const SUGGESTIONS: usize = 6;
const FREQUENT: usize = 8;
const RUNNING_OUT: usize = 6;

/// What was typed before the last comma, and the entry being typed after it.
fn last_entry(typed: &str) -> (&str, &str) {
    match typed.rfind(", ") {
        Some(at) => (&typed[..at + 2], &typed[at + 2..]),
        None => ("", typed),
    }
}

/// What was typed with its last article replaced by a suggestion: «2 l mi» becomes «2 l Milch».
fn completed(typed: &str, suggestion: &str) -> String {
    let (before, entry) = last_entry(typed);
    let quantity = format_quantity(&parse_entry(entry).0);
    format!("{before}{quantity} {suggestion}")
}

#[component]
fn AddForm() -> impl IntoView {
    let ctx = use_list();
    let typed = RwSignal::new(String::new());
    let notice = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        if notice.with(Option::is_some) {
            clear_after_a_moment(notice);
        }
    });
    let input = NodeRef::<html::Input>::new();

    let add = move |text: String| {
        let mut already = vec![];
        let shop = untrack(|| ctx.shop());
        ctx.edit(|list| already = add_entries_in(list, shop.as_deref(), &text, random_id));
        typed.set(String::new());
        // What belongs to another shop is not in sight.
        let elsewhere = ctx.list.with_untracked(|list| {
            let names = entry_names(&text).into_iter().filter(|n| !list.is_sold_in(n, shop.as_deref()));
            names
                .filter_map(|n| Some(trf!("«{n}» steht bei «{}».", "“{n}” is under “{}”.", list.shop_of(&n)?.name)))
                .collect::<Vec<_>>()
        });
        notice.set(if !elsewhere.is_empty() {
            Some(elsewhere.join(" "))
        } else if !already.is_empty() {
            let verb = if already.len() == 1 { tr("steht", "is") } else { tr("stehen", "are") };
            Some(trf!("«{}» {verb} schon auf der Liste.", "“{}” {verb} already on the list.", already.join("», «")))
        } else {
            None
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = typed.get_untracked();
        if !text.trim().is_empty() {
            add(text);
        }
        if let Some(input) = input.get_untracked() {
            let _ = input.focus();
        }
    };
    let chips = move || {
        let text = typed.get();
        let often = text.trim().is_empty();
        let shop = ctx.shop();
        let names = ctx.list.with(|list| {
            if often {
                let due = running_out(list, &local_today(), usize::MAX);
                let mut names = frequent(list, usize::MAX);
                names.retain(|name| !due.contains(name) && list.is_sold_in(name, shop.as_deref()));
                names.truncate(FREQUENT);
                names
            } else {
                suggest(list, &parse_entry(last_entry(&text).1).1, SUGGESTIONS)
            }
        });
        (!names.is_empty()).then(|| {
            let chips = names
                .into_iter()
                .map(|name| {
                    let label = name.clone();
                    view! {
                        // The field keeps the focus, so the keyboard stays open for the next article.
                        <button type="button" class="chip" on:mousedown=move |ev| ev.prevent_default()
                            on:click=move |_| add(completed(&typed.get_untracked(), &name))>
                            "+ " {label}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="chips" aria-label=if often { tr("Oft gekauft", "Often bought") } else { tr("Vorschläge", "Suggestions") } role="group">
                    {often.then(|| view! { <span class="chips__label">{tr("Oft gekauft", "Often bought")}</span> })}
                    {chips}
                </div>
            }
        })
    };
    // What is probably empty soon: put it on the list, or say that there is enough.
    let due = move || {
        let shop = ctx.shop();
        let names = ctx.list.with(|list| {
            let mut names = running_out(list, &local_today(), usize::MAX);
            names.retain(|name| list.is_sold_in(name, shop.as_deref()));
            names.truncate(RUNNING_OUT);
            names
        });
        (!names.is_empty() && typed.with(|t| t.trim().is_empty())).then(|| {
            let chips = names
                .into_iter()
                .map(|name| {
                    let (label, enough, to_add) = (name.clone(), name.clone(), name.clone());
                    view! {
                        <span class="due">
                            <button type="button" class="due__add" on:click=move |_| add(to_add.clone())>"+ " {label}</button>
                            <button type="button" class="known__forget" title=tr("Hat noch", "Still have some") aria-label=trf!("{name}: hat noch", "{name}: still have some")
                                on:click=move |_| ctx.edit(|list| still_enough(list, &enough, &local_today()))>"✕"</button>
                        </span>
                    }
                })
                .collect_view();
            view! {
                <div class="chips" aria-label=tr("Wohl bald leer", "Probably running out") role="group">
                    <span class="chips__label">{tr("Wohl bald leer", "Probably running out")}</span>
                    {chips}
                </div>
            }
        })
    };
    view! {
        <section class="card add">
            <form class="add__row" on:submit=submit>
                <input node_ref=input aria-label=tr("Was fehlt?", "What do you need?") placeholder=tr("Was fehlt? Z. B. 2 l Milch, Brot", "What do you need? E.g. 2 l milk, bread") maxlength="500"
                    autocomplete="off" enterkeyhint="done"
                    prop:value=move || typed.get() on:input=move |ev| typed.set(event_target_value(&ev)) />
                <button type="submit" class="button button--primary" disabled=move || typed.with(|t| t.trim().is_empty())>
                    {tr("Hinzufügen", "Add")}
                </button>
            </form>
            {due}
            {chips}
            <p class="add__notice" role="status">{move || notice.get()}</p>
        </section>
    }
}

#[component]
fn Row(group: Group, on_edit: Callback<Group>) -> impl IntoView {
    let ctx = use_list();
    let done = group.done;
    let key = group.key.clone();
    let edit_label = trf!("{} bearbeiten", "Edit {}", group.name);
    let (name, quantity) = (group.name.clone(), group.quantity.clone());
    let note = (!group.note.is_empty()).then(|| view! { <span class="item__note">{group.note.clone()}</span> });
    let mut dishes: Vec<String> = vec![];
    for origin in &group.origins {
        if !dishes.contains(&origin.dish) {
            dishes.push(origin.dish.clone());
        }
    }
    let shop = group.shop.clone().map(|shop| view! { <span class="item__shop">{shop}</span> });
    let dishes = (!dishes.is_empty()).then(|| view! { <span class="item__origin">{dishes.join(" · ")}</span> });
    view! {
        <li class="item" class:item--done=done>
            <button type="button" class="item__check" role="checkbox" aria-checked=done.to_string()
                on:click=move |_| ctx.edit(|list| set_done(list, &key, !done))>
                <span class="item__box" aria-hidden="true">{done.then_some("✓")}</span>
                <span class="item__name"><span class="item__title">{name}{shop}</span>{note}{dishes}</span>
                <span class="item__quantity">{quantity}</span>
            </button>
            <button type="button" class="item__edit" aria-label=edit_label on:click=move |_| on_edit.run(group.clone())>"⋯"</button>
        </li>
    }
}

#[component]
pub fn ListView() -> impl IntoView {
    let ctx = use_list();
    let editing = RwSignal::new(None::<Group>);
    let waiting = expect_context::<Waiting>();
    let on_edit = Callback::new(move |group| editing.set(Some(group)));
    // Only what changes the view draws it again, not every edit.
    let open = Memo::new(move |_| {
        let shop = ctx.shop();
        ctx.list.with(|list| open_by_department(list, shop.as_deref()))
    });
    let elsewhere = Memo::new(move |_| {
        let shop = ctx.shop();
        ctx.list.with(|list| open_elsewhere(list, shop.as_deref()))
    });
    let cart = Memo::new(move |_| ctx.list.with(|list| groups(list, true)));
    let rows = move |groups: Vec<Group>| {
        view! { <ul class="items">{groups.into_iter().map(|group| view! { <Row group on_edit /> }).collect_view()}</ul> }
    };

    view! {
        <div class="shopping">
            <AddForm />
            // Kochen and Backen are read with the account.
            {signed_in_user().is_some().then(|| view! {
                <button type="button" class="button take-open" on:click=move |_| waiting.0.set(Some(Take::Choose))>
                    {tr("Aus Kochen und Backen übernehmen", "Add from Cooking and Baking")}
                </button>
            })}
            <ShopChoice all=tr("Alles", "All") with_special=true />
            {move || {
                let open = open.get();
                if open.is_empty() {
                    let text = if elsewhere.get() > 0 {
                        tr("Hier braucht ihr nichts.", "You need nothing here.")
                    } else if cart.with(Vec::is_empty) {
                        tr("Die Liste ist leer.", "The list is empty.")
                    } else {
                        tr("Alles im Wagen.", "Everything is in the trolley.")
                    };
                    view! { <p class="empty">{text}</p> }.into_any()
                } else {
                    open.into_iter().map(|(department, groups)| view! {
                        <section class="card department">
                            <h2>{department.shown_name().to_owned()}</h2>
                            {rows(groups)}
                        </section>
                    }).collect_view().into_any()
                }
            }}
            {move || (elsewhere.get() > 0).then(|| view! {
                <button type="button" class="button button--ghost" on:click=move |_| ctx.choose_shop(None)>
                    {move || match elsewhere.get() {
                        1 => tr("1 Artikel für andere Läden", "1 item for other shops").to_owned(),
                        n => trf!("{n} Artikel für andere Läden", "{n} items for other shops"),
                    }}
                </button>
            })}
            {move || {
                let cart = cart.get();
                (!cart.is_empty()).then(|| view! {
                    <section class="card department department--cart">
                        <div class="card__head">
                            <h2>{trf!("Im Wagen ({})", "In the trolley ({})", cart.len())}</h2>
                            <button type="button" class="button" on:click=move |_| ctx.finish_shopping()>{tr("Einkauf fertig", "Finish shopping")}</button>
                        </div>
                        {rows(cart)}
                    </section>
                })
            }}
            {move || waiting.0.get().map(|take| view! { <TakeDialog take on_close=move || waiting.0.set(None) /> })}
            {move || editing.get().map(|group| view! { <ItemDialog group on_close=move || editing.set(None) /> })}
        </div>
    }
}
