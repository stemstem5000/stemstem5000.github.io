//! Changing one line of the list: name, quantity, department.

use einkaufen_core::{Group, edit_group, remove_group, set_department};
use leptos::prelude::*;

use super::parts::{CloseButton, Modal};
use crate::list_ctx::use_list;

#[component]
pub fn ItemDialog(group: Group, #[prop(into)] on_close: Callback<()>) -> impl IntoView {
    let ctx = use_list();
    let name = RwSignal::new(group.name.clone());
    let quantity = RwSignal::new(group.quantity.clone());
    // Until somebody chooses one, the department follows the name.
    let chosen = RwSignal::new(None::<String>);
    let department =
        move || chosen.get().unwrap_or_else(|| ctx.list.with(|list| name.with(|n| list.department_id(n).to_owned())));
    let departments = ctx.list.with_untracked(|list| list.departments.clone());
    let has_name = move || name.with(|n| !n.trim().is_empty());

    let group = StoredValue::new(group);
    let save = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !name.with_untracked(|n| !n.trim().is_empty()) {
            return;
        }
        let group = group.get_value();
        let (name, quantity) = (name.get_untracked(), quantity.get_untracked());
        ctx.edit_step(|list| {
            // An unchanged sum leaves the quantities it is made of alone.
            let quantity = (quantity.trim() != group.quantity).then_some(quantity.as_str());
            edit_group(list, &group.key, group.done, &name, quantity);
            if let Some(department) = chosen.get_untracked() {
                set_department(list, &name, &department);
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
                <label class="field">
                    <span class="field__label">"Abteilung"</span>
                    <select on:change=move |ev| chosen.set(Some(event_target_value(&ev)))>{options}</select>
                    <span class="field__hint">"Die Liste merkt sich die Abteilung für das nächste Mal."</span>
                </label>
                <div class="modal__actions">
                    <button type="submit" class="button button--primary" disabled=move || !has_name()>"Fertig"</button>
                    <button type="button" class="button button--ghost button--danger" on:click=remove>"Von der Liste nehmen"</button>
                </div>
            </form>
        </Modal>
    }
}
