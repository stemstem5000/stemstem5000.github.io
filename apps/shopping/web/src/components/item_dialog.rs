//! Changing one line of the list: name, quantity, department, how often it is bought.

use einkaufen_core::{
    Group, NEVER, RHYTHMS, edit_group, remove_group, rhythm_text, set_department, set_note, set_rhythm, set_shop,
    set_staple,
};
use leptos::prelude::*;

use super::parts::{CloseButton, Modal};
use crate::list_ctx::use_list;

#[component]
pub fn ItemDialog(group: Group, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let ctx = use_list();
    let name = RwSignal::new(group.name.clone());
    let quantity = RwSignal::new(group.quantity.clone());
    let note = RwSignal::new(group.note.clone());
    // Until somebody chooses one, the department follows the name.
    let chosen = RwSignal::new(None::<String>);
    let department =
        move || chosen.get().unwrap_or_else(|| ctx.list.with(|list| name.with(|n| list.department_id(n).to_owned())));
    let departments = ctx.list.with_untracked(|list| list.departments.clone());
    let has_name = move || name.with(|n| !n.trim().is_empty());

    // Until somebody changes it, it follows the name, like the department.
    let staple = RwSignal::new(None::<bool>);
    let is_staple = move || staple.get().unwrap_or_else(|| ctx.list.with(|list| name.with(|n| list.is_staple(n))));
    // The same for how often it is bought; what is chosen is None for working it out.
    let every = RwSignal::new(None::<Option<u32>>);
    let rhythms = move || {
        let (set, found) = ctx.list.with(|list| {
            let article = name.with(|n| list.article(n).cloned()).unwrap_or_default();
            (article.every, article.found_rhythm())
        });
        let current = every.get().unwrap_or(set);
        let by_itself = match found {
            Some(days) => format!("Von selbst: {}", rhythm_text(days)),
            None => "Von selbst erkennen".to_owned(),
        };
        let fixed = RHYTHMS.iter().map(|days| (Some(*days), rhythm_text(i64::from(*days))));
        [(None, by_itself), (Some(NEVER), "Nicht erinnern".to_owned())]
            .into_iter()
            .chain(fixed)
            .map(|(value, text)| {
                let key = value.map(|v| v.to_string()).unwrap_or_default();
                view! { <option value=key selected=value == current>{text}</option> }
            })
            .collect_view()
    };
    // The shop as well; Some(None) is «überall».
    let shop = RwSignal::new(None::<Option<String>>);
    let shops = ctx.list.with_untracked(|list| list.shops.clone());
    let shop_field = (!shops.is_empty()).then(|| {
        let options = move || {
            let remembered = || ctx.list.with(|list| name.with(|n| list.shop_of(n).map(|s| s.id.clone())));
            let current = shop.get().unwrap_or_else(remembered);
            let shops = shops.iter().map(|s| (Some(s.id.clone()), s.name.clone()));
            std::iter::once((None, "Egal, wo".to_owned()))
                .chain(shops)
                .map(|(id, text)| {
                    let selected = id == current;
                    view! { <option value=id.unwrap_or_default() selected=selected>{text}</option> }
                })
                .collect_view()
        };
        view! {
            <label class="field">
                <span class="field__label">"Laden"</span>
                <select on:change=move |ev| shop.set(Some(Some(event_target_value(&ev)).filter(|id| !id.is_empty())))>
                    {options}
                </select>
                <span class="field__hint">"Die Liste merkt sich den Laden für das nächste Mal."</span>
            </label>
        }
    });
    let origins = group
        .origins
        .iter()
        .map(|o| view! { <li><strong>{o.label()}</strong> ": " {o.line.clone()}</li> })
        .collect_view();
    let has_origins = !group.origins.is_empty();

    let group = StoredValue::new(group);
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !name.with_untracked(|n| !n.trim().is_empty()) {
            return;
        }
        let group = group.get_value();
        let (name, quantity) = (name.get_untracked(), quantity.get_untracked());
        ctx.edit_step(|list| {
            let note = note.get_untracked();
            if note.trim() != group.note {
                set_note(list, &group.key, group.done, &note);
            }
            // An unchanged sum leaves the quantities it is made of alone.
            let quantity = (quantity.trim() != group.quantity).then_some(quantity.as_str());
            edit_group(list, &group.key, group.done, &name, quantity);
            if let Some(department) = chosen.get_untracked() {
                set_department(list, &name, &department);
            }
            if let Some(shop) = shop.get_untracked() {
                set_shop(list, &name, shop.as_deref());
            }
            if let Some(staple) = staple.get_untracked() {
                set_staple(list, &name, staple);
            }
            if let Some(every) = every.get_untracked() {
                set_rhythm(list, &name, every);
            }
        });
        on_close.run(());
    };
    let remove = move |_| {
        let group = group.get_value();
        ctx.edit_step(|list| remove_group(list, &group.key, group.done));
        on_close.run(());
    };
    let options = move || {
        let current = department();
        departments
            .iter()
            .map(|d| view! { <option value=d.id.clone() selected=d.id == current>{d.name.clone()}</option> })
            .collect_view()
    };
    view! {
        <Modal label="Artikel bearbeiten" on_close>
            <CloseButton label="Schliessen" on_close />
            <form class="item-form" on:submit=save>
                <h2>"Artikel bearbeiten"</h2>
                <label class="field field--text">
                    <span class="field__label">"Artikel"</span>
                    <input maxlength="100" autocomplete="off" prop:value=move || name.get()
                        on:input=move |ev| name.set(event_target_value(&ev)) />
                </label>
                <label class="field field--text">
                    <span class="field__label">"Menge"</span>
                    <input maxlength="40" autocomplete="off" placeholder="z. B. 2 l, 500 g oder ein paar" prop:value=move || quantity.get()
                        on:input=move |ev| quantity.set(event_target_value(&ev)) />
                </label>
                <label class="field field--text">
                    <span class="field__label">"Kommentar"</span>
                    <input maxlength="200" autocomplete="off" placeholder="z. B. die grosse Packung" prop:value=move || note.get()
                        on:input=move |ev| note.set(event_target_value(&ev)) />
                </label>
                {shop_field}
                <label class="field">
                    <span class="field__label">"Abteilung"</span>
                    <select on:change=move |ev| chosen.set(Some(event_target_value(&ev)))>{options}</select>
                    <span class="field__hint">"Die Liste merkt sich die Abteilung für das nächste Mal."</span>
                </label>
                <label class="field">
                    <span class="field__label">"Wie oft gekauft"</span>
                    <select on:change=move |ev| every.set(Some(event_target_value(&ev).parse().ok()))>{rhythms}</select>
                    <span class="field__hint">"Ist es wohl bald leer, schlägt die Liste es vor."</span>
                </label>
                <label class="checkbox">
                    <input type="checkbox" prop:checked=is_staple on:change=move |ev| staple.set(Some(event_target_checked(&ev))) />
                    "Immer im Haus (aus Rezepten nicht übernehmen)"
                </label>
                {has_origins.then(|| view! {
                    <div class="field">
                        <span class="field__label">"Für"</span>
                        <ul class="origins">{origins}</ul>
                    </div>
                })}
                <div class="modal__actions">
                    <button type="submit" class="button button--primary" disabled=move || !has_name()>"Fertig"</button>
                    <button type="button" class="button button--ghost button--danger" on:click=remove>"Von der Liste nehmen"</button>
                </div>
            </form>
        </Modal>
    }
}
