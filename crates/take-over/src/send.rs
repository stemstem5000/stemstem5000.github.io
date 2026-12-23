//! «Auf die Einkaufsliste» in Kochen and Backen: the ingredients go straight
//! to the online list in the account, without leaving the app.

use einkaufen_core::{Dish, SPACE_APP, ShoppingList};
use leptos::prelude::*;
use leptos::task::spawn_local;
use recipes::shopping_link::ToShopping;
use spaces_core::Error;
use spaces_web::account::{change_space_of, read_spaces_of};
use spaces_web::browser::{load_setting, store_setting};
use spaces_web::components::handover::Handover;
use spaces_web::launch::is_alone;
use spaces_web::state::activate_space_of;

use crate::check::{Check, Taken};
use crate::parts::{CloseButton, Modal, local_today};
use crate::sources::{load, load_problem, pick};

/// The list chosen last on this device, for those who have several.
fn last_list_key() -> String {
    SPACE_APP.key("send-to")
}

/// An online shopping list, as it was read.
#[derive(Clone, PartialEq)]
struct Target {
    id: String,
    name: String,
    list: ShoppingList,
}

#[derive(Clone, PartialEq)]
enum Step {
    Loading,
    Failed(String),
    NoList,
    Choose { dishes: Vec<Dish>, targets: Vec<Target> },
    Done { count: usize, id: String, name: String },
}

/// Reads the lists that can be opened, and the dishes.
async fn prepare(handover: Handover, what: &ToShopping) -> Step {
    handover.settle().await;
    let lists = match read_spaces_of::<ShoppingList>(&SPACE_APP, None).await {
        Ok(lists) => lists,
        Err(error) => return Step::Failed(load_problem(&error)),
    };
    let mut problem = None;
    let mut targets = vec![];
    for list in lists {
        match list.content {
            Ok(content) => targets.push(Target { id: list.id, name: list.name, list: content }),
            Err(error) => problem = Some(format!("«{}» lässt sich nicht lesen: {error}", list.name)),
        }
    }
    if targets.is_empty() {
        return problem.map_or(Step::NoList, Step::Failed);
    }
    match load(Some(what), &local_today()).await {
        Err(error) => Step::Failed(load_problem(&error)),
        Ok(found) => match pick(found, what) {
            Err(why) => Step::Failed(why),
            Ok(dishes) => Step::Choose { dishes, targets },
        },
    }
}

#[component]
fn Choose(dishes: Vec<Dish>, targets: Vec<Target>, step: RwSignal<Step>) -> impl IntoView {
    let several = targets.len() > 1;
    let last = load_setting(&last_list_key());
    let first = targets.iter().position(|t| Some(&t.id) == last.as_ref()).unwrap_or(0);
    let chosen = RwSignal::new(first);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let options = targets
        .iter()
        .enumerate()
        .map(|(i, t)| view! { <option value=i.to_string() selected=i == first>{t.name.clone()}</option> })
        .collect_view();
    let targets = StoredValue::new(targets);
    let take = move |taken: Taken| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let (id, name) = targets.with_value(|t| {
            let target = &t[chosen.get_untracked()];
            (target.id.clone(), target.name.clone())
        });
        spawn_local(async move {
            let result = change_space_of::<ShoppingList>(&SPACE_APP, &id, |list| taken.put_on(list)).await;
            busy.try_set(false);
            match result {
                Ok(()) => {
                    store_setting(&last_list_key(), &id);
                    step.try_set(Step::Done { count: taken.count(), id, name });
                }
                Err(Error::Offline) => {
                    error
                        .try_set(Some("Keine Verbindung: Es wurde nichts eingetragen. Versuch es noch einmal.".into()));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let check = move || {
        let list = targets.with_value(|t| t[chosen.get()].list.clone());
        let open: Vec<Dish> = dishes.iter().filter(|d| !list.is_taken(d)).cloned().collect();
        if open.is_empty() {
            view! { <p class="take__body" role="status">"Alles Geplante ist schon auf dieser Liste."</p> }.into_any()
        } else {
            view! { <Check dishes=open list=Signal::stored(list) busy on_take=take /> }.into_any()
        }
    };
    view! {
        {several.then(|| view! {
            <label class="field take__list">
                <span class="field__label">"Liste"</span>
                <select disabled=move || busy.get()
                    on:change=move |ev| { error.set(None); chosen.set(event_target_value(&ev).parse().unwrap_or(0)); }>
                    {options}
                </select>
            </label>
        })}
        {move || error.get().map(|e| view! {
            <div class="take__body"><p class="banner banner--error" role="alert">{e}</p></div>
        })}
        {check}
    }
}

#[component]
fn SendDialog(what: ToShopping, handover: Handover, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let step = RwSignal::new(Step::Loading);
    spawn_local(async move {
        let next = prepare(handover, &what).await;
        step.try_set(next);
    });
    let close = move || {
        view! { <button type="button" class="button button--primary" on:click=move |_| on_close.run(())>"Fertig"</button> }
    };
    let content = move || {
        match step.get() {
        Step::Loading => view! { <p class="take__body muted" role="status">"Liste und Zutaten werden gelesen …"</p> }.into_any(),
        Step::Failed(text) => {
            view! { <div class="take__body"><p class="banner banner--error" role="alert">{text}</p></div> }.into_any()
        }
        Step::NoList => view! {
            <p class="take__body" role="status">
                "Du hast noch keine Einkaufsliste online. Leg zuerst in der App Einkaufen eine an, dann geht es hier weiter."
            </p>
            <div class="take__foot">
                {close}
                {(!is_alone()).then(|| view! { <a class="button" href="/shopping/">"Zu Einkaufen"</a> })}
            </div>
        }
        .into_any(),
        Step::Choose { dishes, targets } => view! { <Choose dishes targets step /> }.into_any(),
        Step::Done { count, id, name } => {
            let text = if count == 1 { "1 Artikel ist".to_owned() } else { format!("{count} Artikel sind") };
            view! {
                <p class="take__body" role="status">{text} " jetzt auf «" {name} "»."</p>
                <div class="take__foot">
                    {close}
                    // Installed on its own, an app does not lead to another one.
                    {(!is_alone()).then(|| view! {
                        <a class="button" href="/shopping/" on:click=move |_| activate_space_of(&SPACE_APP, &id)>"Liste öffnen"</a>
                    })}
                </div>
            }
            .into_any()
        }
    }
    };
    view! {
        <Modal label="Auf die Einkaufsliste" on_close>
            <CloseButton label="Schliessen" on_close />
            <div class="take">
                <h2>"Auf die Einkaufsliste"</h2>
                {content}
            </div>
        </Modal>
    }
}

/// Opens the dialog for `what`.
#[component]
pub fn ToListButton(what: ToShopping, handover: Handover, label: &'static str) -> impl IntoView {
    let open = RwSignal::new(false);
    view! {
        <button type="button" class="button" on:click=move |_| open.set(true)>{label}</button>
        {move || open.get().then(|| view! { <SendDialog what=what.clone() handover on_close=move || open.set(false) /> })}
    }
}
