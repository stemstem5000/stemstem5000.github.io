//! Inputs: incomes, categories and their items.
//!
//! Lists are keyed by id, so typing never re-creates an input (and the cursor
//! stays where it is). Every row reads and writes its entry by id.

use budget_core::{
    Budget, ReservedIncome, add_category, add_income, add_item, add_reserved, category_mut, income_mut, item_mut,
    move_category, move_item, remove_category, remove_income, remove_item, remove_reserved, reserved_mut,
};
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;
use spaces_web::components::info::Info;
use spaces_web::components::reorder::DragHandle;

use super::number_field::NumberField;
use super::overview::category_color;
use crate::browser::{confirm, format_chf, format_percent};
use crate::draft::BudgetDraft;

/// Where an entry sits in the budget, for the paths of validation issues.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Position {
    Income(usize),
    Category(usize),
    Item(usize, usize),
    Reserved(usize),
}

impl Position {
    fn path(self, field: &str) -> String {
        match self {
            Position::Income(i) => format!("incomes.{i}.{field}"),
            Position::Category(c) => format!("categories.{c}.{field}"),
            Position::Reserved(r) => format!("reserved.{r}.{field}"),
            Position::Item(c, i) => format!("categories.{c}.items.{i}.{field}"),
        }
    }
}

/// Error message for a field of the entry at `position`, if any.
fn error_of(editor: BudgetDraft, position: Memo<Option<Position>>, field: &'static str) -> Signal<Option<String>> {
    Signal::derive(move || {
        let path = position.get()?.path(field);
        editor.issues.with(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
    })
}

#[component]
fn TextField(
    label: &'static str,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] error: Signal<Option<String>>,
    #[prop(into)] on_change: Callback<String>,
    #[prop(optional)] compact: bool,
) -> impl IntoView {
    let has_error = move || error.with(Option::is_some);
    view! {
        <label class="field field--text" class:field--invalid=has_error>
            <span class=if compact { "visually-hidden" } else { "field__label" }>{label}</span>
            <input maxlength="100" prop:value=move || value.get() aria-invalid=move || has_error().to_string()
                on:input=move |ev| on_change.run(event_target_value(&ev)) />
            {move || error.get().map(|message| view! { <span class="field__error">{message}</span> })}
        </label>
    }
}

#[component]
fn IconButton(
    #[prop(into)] label: Signal<String>,
    #[prop(into, optional)] disabled: Signal<bool>,
    #[prop(into)] on_click: Callback<()>,
    symbol: &'static str,
) -> impl IntoView {
    view! {
        <button type="button" class="button button--ghost button--icon" aria-label=move || label.get()
            title=move || label.get() disabled=move || disabled.get() on:click=move |_| on_click.run(())>
            {symbol}
        </button>
    }
}

/// Text of the entry, or empty once it is gone.
fn text_of(editor: BudgetDraft, read: impl Fn(&Budget) -> Option<String> + Send + Sync + 'static) -> Signal<String> {
    Signal::derive(move || editor.draft.with(|b| read(b).unwrap_or_default()))
}

#[component]
fn IncomeRow(editor: BudgetDraft, id: String) -> impl IntoView {
    let draft = editor.draft;
    let position = {
        let id = id.clone();
        Memo::new(move |_| draft.with(|b| b.incomes.iter().position(|i| i.id == id).map(Position::Income)))
    };
    let (id1, id2, id3, id4, id5) = (id.clone(), id.clone(), id.clone(), id.clone(), id);
    let name = text_of(editor, move |b| b.incomes.iter().find(|i| i.id == id1).map(|i| i.name.clone()));
    let amount = Signal::derive(move || draft.with(|b| b.incomes.iter().find(|i| i.id == id2).map(|i| i.amount)));

    let set_name = move |text: String| editor.edit(|b| set_income_name(b, &id3, text));
    let set_amount = move |v: Option<f64>| editor.edit(|b| set_income_amount(b, &id4, v));
    let remove = move |_| editor.edit(|b| remove_income(b, &id5));
    let remove_label = Signal::derive(move || trf!("{} entfernen", "Remove {}", name.get()));

    view! {
        <div class="row">
            <TextField label=tr("Bezeichnung", "Name") value=name error=error_of(editor, position, "name") on_change=set_name />
            <NumberField label=tr("Betrag / Monat", "Amount / month") unit="CHF" value=amount error=error_of(editor, position, "amount")
                on_change=set_amount />
            <IconButton symbol="✕" label=remove_label on_click=remove />
        </div>
    }
}

/// Income that is already set aside, with its amount per year.
#[component]
fn ReservedRow(editor: BudgetDraft, id: String) -> impl IntoView {
    let id = StoredValue::new(id);
    let is_this = move |r: &ReservedIncome| id.with_value(|id| r.id == *id);
    let read = move |b: &Budget| b.reserved.iter().find(|r| is_this(r)).cloned();
    let change = move |b: &mut Budget, set: &dyn Fn(&mut ReservedIncome)| {
        if let Some(reserved) = id.with_value(|id| reserved_mut(b, id)) {
            set(reserved);
        }
    };
    let draft = editor.draft;
    let position = Memo::new(move |_| draft.with(|b| b.reserved.iter().position(is_this).map(Position::Reserved)));
    let name = text_of(editor, move |b| read(b).map(|r| r.name));
    let purpose = text_of(editor, move |b| read(b).map(|r| r.purpose));
    let amount = Signal::derive(move || draft.with(|b| read(b).map(|r| r.amount)));
    let set_name = move |text: String| editor.edit(|b| change(b, &|r| r.name = text.clone()));
    let set_purpose = move |text: String| editor.edit(|b| change(b, &|r| r.purpose = text.clone()));
    let set_amount = move |v: Option<f64>| editor.edit(|b| change(b, &|r| r.amount = v.unwrap_or(f64::NAN)));
    let remove = move |_| editor.edit(|b| id.with_value(|id| remove_reserved(b, id)));
    let remove_label = Signal::derive(move || trf!("{} entfernen", "Remove {}", name.get()));

    view! {
        <div class="row row--reserved">
            <TextField label=tr("Bezeichnung", "Name") value=name error=error_of(editor, position, "name") on_change=set_name />
            <TextField label=tr("Reserviert für", "Reserved for") value=purpose error=error_of(editor, position, "purpose")
                on_change=set_purpose />
            <NumberField label=tr("Betrag / Jahr", "Amount / year") unit="CHF" value=amount error=error_of(editor, position, "amount")
                on_change=set_amount />
            <IconButton symbol="✕" label=remove_label on_click=remove />
        </div>
    }
}

fn set_income_name(b: &mut Budget, id: &str, text: String) {
    if let Some(income) = income_mut(b, id) {
        income.name = text;
    }
}

fn set_income_amount(b: &mut Budget, id: &str, value: Option<f64>) {
    if let Some(income) = income_mut(b, id) {
        income.amount = value.unwrap_or(f64::NAN);
    }
}

fn set_item_name(b: &mut Budget, (category_id, id): &(String, String), text: String) {
    if let Some(item) = item_mut(b, category_id, id) {
        item.name = text;
    }
}

fn set_item_amount(b: &mut Budget, (category_id, id): &(String, String), value: Option<f64>) {
    if let Some(item) = item_mut(b, category_id, id) {
        item.amount = value.unwrap_or(f64::NAN);
    }
}

fn set_category_name(b: &mut Budget, id: &str, text: String) {
    if let Some(category) = category_mut(b, id) {
        category.name = text;
    }
}

fn set_category_amount(b: &mut Budget, id: &str, value: Option<f64>) {
    if let Some(category) = category_mut(b, id) {
        category.amount = value.unwrap_or(f64::NAN);
    }
}

#[component]
fn ItemRow(editor: BudgetDraft, category_id: String, id: String) -> impl IntoView {
    let draft = editor.draft;
    let position = {
        let (category_id, id) = (category_id.clone(), id.clone());
        Memo::new(move |_| {
            draft.with(|b| {
                let c = b.categories.iter().position(|c| c.id == category_id)?;
                let i = b.categories[c].items.iter().position(|i| i.id == id)?;
                Some(Position::Item(c, i))
            })
        })
    };
    let count = {
        let category_id = category_id.clone();
        Memo::new(move |_| {
            draft.with(|b| b.categories.iter().find(|c| c.id == category_id).map_or(0, |c| c.items.len()))
        })
    };
    let index = move || match position.get() {
        Some(Position::Item(_, i)) => i,
        _ => 0,
    };
    let find = {
        let (category_id, id) = (category_id.clone(), id.clone());
        move |b: &Budget| b.categories.iter().find(|c| c.id == category_id)?.items.iter().find(|i| i.id == id).cloned()
    };
    let find2 = find.clone();
    let name = text_of(editor, move |b| find(b).map(|i| i.name));
    let amount = Signal::derive(move || draft.with(|b| find2(b).map(|i| i.amount)));
    let ids = (category_id, id);
    let (ids1, ids2, ids3, ids4) = (ids.clone(), ids.clone(), ids.clone(), ids);
    let set_name = move |text: String| editor.edit(|b| set_item_name(b, &ids1, text));
    let set_amount = move |v: Option<f64>| editor.edit(|b| set_item_amount(b, &ids2, v));
    let move_by = move |by: isize| editor.edit(|b| move_item(b, &ids3.0, &ids3.1, by));
    let remove = move |_| editor.edit(|b| remove_item(b, &ids4.0, &ids4.1));
    let amount_label = Signal::derive(move || trf!("{} Betrag", "{} amount", name.get()));
    let remove_label = Signal::derive(move || trf!("{} entfernen", "Remove {}", name.get()));
    let place = Signal::derive(move || (index(), count.get()));

    view! {
        <div class="row" data-sortable="">
            <TextField compact=true label=tr("Position", "Item") value=name error=error_of(editor, position, "name") on_change=set_name />
            <NumberField compact=true label=amount_label unit="CHF" value=amount error=error_of(editor, position, "amount")
                on_change=set_amount />
            <div class="category__actions">
                <DragHandle name place on_move=move_by />
                <IconButton symbol="✕" label=remove_label on_click=remove />
            </div>
        </div>
    }
}

#[component]
fn CategoryCard(editor: BudgetDraft, id: String) -> impl IntoView {
    let draft = editor.draft;
    let position = {
        let id = id.clone();
        Memo::new(move |_| draft.with(|b| b.categories.iter().position(|c| c.id == id).map(Position::Category)))
    };
    let index = move || match position.get() {
        Some(Position::Category(c)) => c,
        _ => 0,
    };
    let count = Memo::new(move |_| draft.with(|b| b.categories.len()));
    let item_ids = {
        let id = id.clone();
        Memo::new(move |_| {
            draft.with(|b| {
                b.categories
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.items.iter().map(|i| i.id.clone()).collect::<Vec<_>>())
                    .unwrap_or_default()
            })
        })
    };
    let has_items = move || item_ids.with(|ids| !ids.is_empty());
    let name = {
        let id = id.clone();
        text_of(editor, move |b| b.categories.iter().find(|c| c.id == id).map(|c| c.name.clone()))
    };
    let amount = {
        let id = id.clone();
        Signal::derive(move || draft.with(|b| b.categories.iter().find(|c| c.id == id).map(|c| c.amount)))
    };
    let total = {
        let id = id.clone();
        Memo::new(move |_| {
            editor.evaluation.with(|e| {
                e.monthly
                    .summary
                    .categories
                    .iter()
                    .find(|c| c.id == id)
                    .map_or((0.0, 0.0), |c| (c.total, c.share_of_income))
            })
        })
    };
    let ids = move || id.clone();
    let (id1, id2, id3, id4, id5) = (ids(), ids(), ids(), ids(), ids());
    let id6 = StoredValue::new(ids());

    let remove = move |_| {
        let items = item_ids.with_untracked(Vec::len);
        let message = trf!(
            "Kategorie «{}» mit {items} Positionen entfernen?",
            "Remove the category “{}” with {items} items?",
            name.get_untracked()
        );
        if items > 0 && !confirm(&message) {
            return;
        }
        editor.edit(|b| remove_category(b, &id4));
    };

    let set_name = move |text: String| editor.edit(|b| set_category_name(b, &id1, text));
    let amount_field = move || {
        let id = id2.clone();
        let set_amount = move |v: Option<f64>| editor.edit(|b| set_category_amount(b, &id, v));
        view! {
            <NumberField label=tr("Betrag / Monat", "Amount / month") unit="CHF" value=amount error=error_of(editor, position, "amount")
                on_change=set_amount />
        }
    };
    let move_by = move |by: isize| editor.edit(|b| move_category(b, &id3, by));
    let remove_label = Signal::derive(move || trf!("{} entfernen", "Remove {}", name.get()));
    let place = Signal::derive(move || (index(), count.get()));

    view! {
        <fieldset class="category" data-sortable="" style:border-left-color=move || category_color(index())>
            <div class="category__head">
                <TextField label=tr("Kategorie", "Category") value=name error=error_of(editor, position, "name") on_change=set_name />
                <Show when=has_items fallback=amount_field
                >
                    <div class="field">
                        <span class="field__label">{tr("Total / Monat", "Total / month")}</span>
                        <span class="category__total">
                            {move || format_chf(total.get().0)}
                            <span class="muted"><span class="category__dot">" · "</span>{move || format_percent(total.get().1)}</span>
                        </span>
                    </div>
                </Show>
                <div class="category__actions">
                    <DragHandle name place on_move=move_by />
                    <IconButton symbol="✕" label=remove_label on_click=remove />
                </div>
            </div>
            <Show when=has_items>
                <div class="rows rows--items">
                    <For each=move || item_ids.get() key=|item_id| item_id.clone() let:item_id>
                        <ItemRow editor category_id=id6.get_value() id=item_id />
                    </For>
                </div>
            </Show>
            <button type="button" class="button button--ghost button--add" on:click=move |_| editor.edit(|b| add_item(b, &id5))>
                {move || if has_items() { tr("+ Position", "+ Item") } else { tr("+ In Positionen aufteilen", "+ Split into items") }}
            </button>
        </fieldset>
    }
}

#[component]
pub fn BudgetForm(editor: BudgetDraft) -> impl IntoView {
    let draft = editor.draft;
    let income_ids = Memo::new(move |_| draft.with(|b| b.incomes.iter().map(|i| i.id.clone()).collect::<Vec<_>>()));
    let reserved_ids = Memo::new(move |_| draft.with(|b| b.reserved.iter().map(|r| r.id.clone()).collect::<Vec<_>>()));
    let category_ids =
        Memo::new(move |_| draft.with(|b| b.categories.iter().map(|c| c.id.clone()).collect::<Vec<_>>()));
    view! {
        <section class="card">
            <h2>
                {tr("Plan pro Monat", "Plan per month")}
                <Info about=tr("Plan", "Plan")>
                    {tr("Alle Beträge gelten pro Monat, ausser bei den reservierten Löhnen. Eine Kategorie hat entweder einen eigenen Betrag oder setzt sich aus Positionen zusammen.", "All amounts are per month, except for the reserved salaries. A category either has its own amount or consists of items.")}
                </Info>
            </h2>
            <h3>{tr("Einkommen", "Income")}</h3>
            <div class="rows">
                <For each=move || income_ids.get() key=|id| id.clone() let:id>
                    <IncomeRow editor id />
                </For>
                <button type="button" class="button" on:click=move |_| editor.edit(add_income)>{tr("+ Einkommen hinzufügen", "+ Add income")}</button>
            </div>
            <h3>
                {tr("Reservierte Löhne", "Reserved salaries")}
                <Info about=tr("Reservierte Löhne", "Reserved salaries")>
                    {tr("Zum Beispiel ein 13. Monatslohn, den du für die Steuern zurücklegst. Er zählt nicht zum Monatsbudget und erscheint nur in der Übersicht «Pro Jahr».", "For example a 13th monthly salary that you set aside for taxes. It does not count towards the monthly budget and only appears in the “Per year” overview.")}
                </Info>
            </h3>
            <div class="rows">
                <For each=move || reserved_ids.get() key=|id| id.clone() let:id>
                    <ReservedRow editor id />
                </For>
                <button type="button" class="button" on:click=move |_| editor.edit(add_reserved)>{tr("+ Reservierten Lohn hinzufügen", "+ Add reserved salary")}</button>
            </div>
            <h3>{tr("Ausgaben & Sparen", "Spending & saving")}</h3>
            <div class="categories">
                <For each=move || category_ids.get() key=|id| id.clone() let:id>
                    <CategoryCard editor id />
                </For>
                <button type="button" class="button" on:click=move |_| editor.edit(add_category)>{tr("+ Kategorie hinzufügen", "+ Add category")}</button>
            </div>
        </section>
    }
}
