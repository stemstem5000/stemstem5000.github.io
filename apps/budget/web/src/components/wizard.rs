//! Guided setup of a new budget: income, fixed costs, a split model with
//! explanations, then suggested amounts for savings and lifestyle that the
//! user can adjust. Empty amount fields count as 0.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::BTreeMap;

use budget_core::math::round_cents;
use budget_core::wizard::{
    Amounts, ExtraSalaries, ExtraSalary, ModelId, POTS, Shares, WizardAnswers, WizardField, budget_from_wizard,
    compare_pots, extra_salaries, fixed_fields, lifestyle_fields, model_by_id, monthly_income, recommend_model,
    reserve_fields, reserved_salaries, savings_fields, split_models, suggest_lifestyle, suggest_savings, total,
};
use budget_core::{Budget, validate_budget};
use leptos::prelude::*;
use spaces_web::components::info::Info;

use super::number_field::NumberField;
use super::overview::{StatusIcon, reserved_note};
use crate::browser::{format_chf, format_percent, scroll_to_top};

/// Amounts as entered; a missing or None entry is an empty field.
type DraftAmounts = BTreeMap<&'static str, Option<f64>>;

#[derive(Clone, PartialEq)]
struct Draft {
    name: String,
    monthly_salary: Option<f64>,
    salary_payments_per_year: f64,
    extra_salaries: ExtraSalaries,
    other_income: Option<f64>,
    fixed: DraftAmounts,
    model_id: Option<ModelId>,
    has_emergency_fund: Option<bool>,
    savings: DraftAmounts,
    lifestyle: DraftAmounts,
}

fn is_amount(value: Option<f64>) -> bool {
    value.is_none_or(|v| v.is_finite() && v >= 0.0)
}

fn all_amounts(amounts: &DraftAmounts) -> bool {
    amounts.values().all(|v| is_amount(*v))
}

fn filled(fields: &[WizardField], amounts: &DraftAmounts) -> Amounts {
    fields.iter().map(|f| (f.key, amounts.get(f.key).copied().flatten().unwrap_or(0.0))).collect()
}

fn to_draft(amounts: Amounts) -> DraftAmounts {
    amounts.into_iter().map(|(key, value)| (key, Some(value))).collect()
}

impl Draft {
    fn new(name: String) -> Self {
        Self {
            name,
            monthly_salary: None,
            salary_payments_per_year: 12.0,
            extra_salaries: ExtraSalaries::default(),
            other_income: None,
            fixed: DraftAmounts::new(),
            model_id: None,
            has_emergency_fund: None,
            savings: DraftAmounts::new(),
            lifestyle: DraftAmounts::new(),
        }
    }

    fn income(&self) -> f64 {
        monthly_income(
            self.monthly_salary.unwrap_or(0.0),
            self.salary_payments_per_year,
            self.extra_salaries,
            self.other_income.unwrap_or(0.0),
        )
    }

    /// Whether an extra salary already pays the taxes.
    fn taxes_reserved(&self) -> bool {
        extra_salaries(self.salary_payments_per_year, self.extra_salaries).any(|(_, e)| e == ExtraSalary::Taxes)
    }

    fn fixed_total(&self) -> f64 {
        total(&filled(&fixed_fields(), &self.fixed))
    }

    fn savings_total(&self) -> f64 {
        total(&filled(&savings_fields(), &self.savings))
    }

    fn lifestyle_amounts(&self) -> Amounts {
        let fields: Vec<WizardField> = reserve_fields().into_iter().chain(lifestyle_fields()).collect();
        filled(&fields, &self.lifestyle)
    }

    fn fixed_share(&self) -> f64 {
        let income = self.income();
        if income > 0.0 { self.fixed_total() / income } else { 0.0 }
    }

    fn remaining(&self) -> f64 {
        round_cents(self.income() - self.fixed_total() - self.savings_total())
    }

    fn model(&self) -> ModelId {
        self.model_id.unwrap_or(ModelId::Classic)
    }

    fn answers(&self) -> WizardAnswers {
        WizardAnswers {
            monthly_salary: self.monthly_salary.unwrap_or(0.0),
            salary_payments_per_year: self.salary_payments_per_year,
            extra_salaries: self.extra_salaries,
            other_income: self.other_income.unwrap_or(0.0),
            fixed: filled(&fixed_fields(), &self.fixed),
            model_id: self.model(),
            savings: filled(&savings_fields(), &self.savings),
            lifestyle: self.lifestyle_amounts(),
        }
    }
}

// ---------------------------------------------------------------------------
// Steps

const STEP_COUNT: usize = 5;

fn title(step: usize) -> &'static str {
    match step {
        0 => tr("Hallo! Wie viel kommt jeden Monat rein?", "Hello! How much comes in every month?"),
        1 => tr("Was geht fix weg?", "What are your fixed costs?"),
        2 => tr("Wie möchtest du aufteilen?", "How would you like to split it?"),
        3 => tr("Sparen & Vorsorge", "Savings & pension"),
        4 => tr("Rückstellungen & Freizeit", "Reserves & leisure"),
        _ => tr("Dein Budget auf einen Blick", "Your budget at a glance"),
    }
}

/// Why the step cannot be finished yet, or None if it can.
fn blocker(step: usize, d: &Draft) -> Option<&'static str> {
    match step {
        0 if d.name.trim().is_empty() => {
            Some(tr("Bitte gib deinem Budget einen Namen.", "Please give your budget a name."))
        }
        0 if d.monthly_salary.is_none_or(|v| !is_amount(Some(v)) || v == 0.0) => {
            Some(tr("Bitte gib deinen Nettolohn pro Monat ein.", "Please enter your net salary per month."))
        }
        0 if !is_amount(d.other_income) => {
            Some(tr("Bitte prüfe die weiteren Einnahmen.", "Please check the other income."))
        }
        1 if !all_amounts(&d.fixed) => Some(tr(
            "Bitte prüfe die Beträge – negative Zahlen gehen nicht.",
            "Please check the amounts – negative numbers are not possible.",
        )),
        2 if d.model_id.is_none() => Some(tr("Bitte wähle eine Aufteilung.", "Please choose a split.")),
        3 if d.has_emergency_fund.is_none() => Some(tr(
            "Bitte sag mir, ob du schon einen Notgroschen hast.",
            "Please tell me whether you already have an emergency fund.",
        )),
        3 if !all_amounts(&d.savings) => Some(tr("Bitte prüfe die Beträge.", "Please check the amounts.")),
        4 if !all_amounts(&d.lifestyle) => Some(tr("Bitte prüfe die Beträge.", "Please check the amounts.")),
        _ => None,
    }
}

/// Changes applied when a step is entered (suggestions).
fn prepare(step: usize, d: &mut Draft) {
    match step {
        2 if d.model_id.is_none() => d.model_id = Some(recommend_model(d.fixed_share())),
        4 if d.lifestyle.values().all(Option::is_none) => d.lifestyle = to_draft(suggest_lifestyle(d.remaining())),
        _ => {}
    }
}

#[derive(Clone, Copy)]
enum Group {
    Fixed,
    Savings,
    Lifestyle,
}

impl Group {
    fn of(self, d: &Draft) -> &DraftAmounts {
        match self {
            Group::Fixed => &d.fixed,
            Group::Savings => &d.savings,
            Group::Lifestyle => &d.lifestyle,
        }
    }

    fn of_mut(self, d: &mut Draft) -> &mut DraftAmounts {
        match self {
            Group::Fixed => &mut d.fixed,
            Group::Savings => &mut d.savings,
            Group::Lifestyle => &mut d.lifestyle,
        }
    }
}

fn taxes_covered_hint() -> &'static str {
    tr(
        "Leer lassen, wenn dein reservierter Lohn reicht. Sonst: was pro Monat noch fehlt.",
        "Leave empty if your reserved salary is enough. Otherwise: what is still missing per month.",
    )
}

#[component]
fn AmountFields(draft: RwSignal<Draft>, #[prop(into)] fields: Vec<WizardField>, group: Group) -> impl IntoView {
    view! {
        <div class="wizard-fields">
            {fields.iter().map(|f| {
                let key = f.key;
                // The usual advice to set taxes aside each month would be wrong here.
                let covered = key == "taxes" && draft.with_untracked(Draft::taxes_reserved);
                let (hint, info) = if covered { (taxes_covered_hint(), "") } else { (f.hint, f.info) };
                view! {
                    <NumberField label=f.label unit="CHF" optional=true hint=hint info=info
                        value=Signal::derive(move || draft.with(|d| group.of(d).get(key).copied().flatten()))
                        on_change={move |v: Option<f64>| draft.update(|d| { group.of_mut(d).insert(key, v); })}
                    />
                }
            }).collect_view()}
        </div>
    }
}

/// A live line comparing an amount with a target.
fn gauge(label: &'static str, amount: f64, target: f64) -> impl IntoView {
    let diff = round_cents(target - amount);
    let rest = if diff == 0.0 {
        tr(" – genau aufgeteilt.", " – allocated exactly.").to_owned()
    } else if diff > 0.0 {
        trf!(" – noch {} frei.", " – {} left.", format_chf(diff))
    } else {
        trf!(" – {} mehr als vorgesehen.", " – {} more than planned.", format_chf(-diff))
    };
    view! {
        <p class="wizard-note" class:wizard-note--warn=diff < 0.0>
            {label} ": " <strong>{format_chf(amount)}</strong> {tr(" von ", " of ")} {format_chf(target)} {rest}
        </p>
    }
}

fn pot_bar(shares: Shares) -> impl IntoView {
    view! {
        <span class="pot-bar" aria-hidden="true">
            {POTS.iter().map(|&pot| view! {
                <span class=format!("pot-bar__part pot--{}", pot.key()) style:width=format!("{}%", shares.of(pot) * 100.0)>
                    {(shares.of(pot) * 100.0).round()}
                </span>
            }).collect_view()}
        </span>
    }
}

fn intro(step: usize, draft: RwSignal<Draft>) -> AnyView {
    match step {
        0 => tr("Ich helfe dir, dein Einkommen sinnvoll aufzuteilen – das dauert etwa fünf Minuten. Du gibst an, was du \
              verdienst und was fix weggeht; für den Rest mache ich dir Vorschläge, die du anpassen kannst. Alle \
              Beträge sind pro Monat.", "I will help you split your income sensibly – it takes about five minutes. You enter what you earn and your fixed costs; for the rest I make suggestions you can adjust. All amounts are per month.")
            .into_any(),
        1 => tr("Fixkosten sind Ausgaben, die jeden Monat anfallen und die du kurzfristig kaum ändern kannst. Trag ein, \
              was du weisst – leere Felder zählen als 0. Bei jährlichen Rechnungen nimmst du den Jahresbetrag geteilt \
              durch 12.", "Fixed costs are expenses that occur every month and that you can hardly change at short notice. Enter what you know – empty fields count as 0. For yearly bills, take the yearly amount divided by 12.")
            .into_any(),
        2 => tr("Eine bewährte Methode ist, das Einkommen in drei Töpfe aufzuteilen. Jeder Franken bekommt so eine \
              Aufgabe, und du siehst auf einen Blick, ob das Verhältnis stimmt. Die Prozente sind Richtwerte, keine \
              starren Regeln.", "A proven method is to split your income into three pots. That gives every franc a job, and you can see at a glance whether the balance is right. The percentages are guidelines, not rigid rules.")
            .into_any(),
        3 => (move || {
            let d = draft.get();
            let share = model_by_id(d.model()).shares.savings;
            view! {
                {tr("Bei deiner Aufteilung sind ", "Your split sets aside ")} <strong>{format_percent(share)}</strong> {tr(", also ", ", that is ")}
                <strong>{format_chf(d.income() * share)}</strong> {tr(" pro Monat, für deine Zukunft vorgesehen. Tipp: ", " per month, for your future. Tip: ")}
                {tr("Richte einen Dauerauftrag ein, der am Zahltag ausgeführt wird – «zuerst dich selbst bezahlen».", "set up a standing order that runs on payday – “pay yourself first”.")}
            }
        })
        .into_any(),
        4 => (move || {
            view! {
                {tr("Nach Fixkosten und Sparen bleiben dir ", "After fixed costs and savings you have ")} <strong>{format_chf(draft.with(Draft::remaining))}</strong> ". "
                {tr("Einen Teil davon legst du als ", "Set part of it aside as ")} <strong>{tr("Rückstellungen", "reserves")}</strong> {tr(" zurück: Geld für Ausgaben, die nicht ", ": money for expenses that do not come ")}
                {tr("jeden Monat kommen – Ferien, Kleider, Geschenke, Zahnarzt. Wer dafür monatlich einen fixen Betrag auf ein ", "every month – holidays, clothes, gifts, dentist. If you transfer a fixed monthly amount to a ")}
                {tr("separates Konto überweist, wird von grossen Rechnungen nicht überrascht. Der Rest ist für Freizeit und Genuss.", "separate account for them, large bills will not catch you by surprise. The rest is for leisure and enjoyment.")}
            }
        })
        .into_any(),
        _ => tr("Mit «Budget erstellen» übernimmst du alles. Danach kannst du jeden Betrag unter «Plan» anpassen, \
              Positionen ergänzen und das Budget als Datei speichern.", "“Create budget” takes everything over. Afterwards you can adjust every amount under “Plan”, add items and save the budget as a file.")
            .into_any(),
    }
}

/// Asks what happens with the extra salary `number` (13 or 14), if there is one.
fn extra_salary_question(draft: RwSignal<Draft>, number: u32) -> impl IntoView {
    let index = number as usize - 13;
    let exists = Memo::new(move |_| draft.with(|d| d.salary_payments_per_year >= f64::from(number)));
    let question = trf!(
        "Ist dein {number}. Monatslohn schon für etwas reserviert?",
        "Is your {number}th monthly salary already reserved for something?"
    );
    let question = StoredValue::new(question);
    view! {
        <Show when=move || exists.get()>
            <p class="wizard-question">{question.get_value()}</p>
            <div class="button-row" role="radiogroup" aria-label=question.get_value()>
                {ExtraSalary::ALL.into_iter().map(|value| {
                    let active = move || draft.with(|d| d.extra_salaries[index] == value);
                    view! {
                        <button type="button" role="radio" aria-checked=move || active().to_string()
                            class="button" class:button--primary=active
                            on:click=move |_| draft.update(|d| d.extra_salaries[index] = value)>
                            {match value {
                                ExtraSalary::Spread => tr("Nein, verteilen", "No, spread it"),
                                ExtraSalary::Taxes => tr("Ja, für Steuern", "Yes, for taxes"),
                                ExtraSalary::Other => tr("Ja, für anderes", "Yes, for something else"),
                            }}
                        </button>
                    }
                }).collect_view()}
            </div>
        </Show>
    }
}

/// The salaries that are set aside and not in the monthly budget, if any.
fn reserved_text(a: &WizardAnswers) -> Option<String> {
    reserved_note(&reserved_salaries(a.monthly_salary, a.salary_payments_per_year, a.extra_salaries))
}

fn income_step(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <label class="field">
            <span class="field__label">{tr("Name des Budgets", "Name of the budget")}</span>
            <input maxlength="100" placeholder=tr("z. B. Budget 2027", "e.g. Budget 2027") prop:value=move || draft.with(|d| d.name.clone())
                on:input=move |ev| draft.update(|d| d.name = event_target_value(&ev)) />
            <span class="field__hint">{tr("So heisst später auch die Datei.", "The file will have this name, too.")}</span>
        </label>
        <div class="wizard-fields">
            <NumberField label=tr("Nettolohn pro Monat", "Net salary per month") unit="CHF" optional=true
                value=Signal::derive(move || draft.with(|d| d.monthly_salary))
                on_change={move |v: Option<f64>| draft.update(|d| d.monthly_salary = v)}
                info=tr("Der Betrag, der auf deinem Konto landet – nach Abzug von AHV, Pensionskasse usw.", "The amount that arrives in your account – after deductions for AHV, pension fund etc.") />
            <label class="field">
                <span class="field__label">
                    {tr("Monatslöhne pro Jahr", "Monthly salaries per year")}
                    <Info about=tr("Monatslöhne pro Jahr", "Monthly salaries per year")>
                        {tr("Einen 13. oder 14. Monatslohn verteile ich auf 12 Monate, ausser du hast ihn schon für etwas reserviert.", "I spread a 13th or 14th monthly salary over 12 months, unless you have already reserved it for something.")}
                    </Info>
                </span>
                <select aria-label=tr("Monatslöhne pro Jahr", "Monthly salaries per year") prop:value=move || draft.with(|d| d.salary_payments_per_year.to_string())
                    on:change=move |ev| {
                        let value = event_target_value(&ev).parse().unwrap_or(12.0);
                        draft.update(|d| d.salary_payments_per_year = value);
                    }>
                    <option value="12">"12"</option>
                    <option value="13">{tr("13 (mit 13. Monatslohn)", "13 (with a 13th monthly salary)")}</option>
                    <option value="14">"14"</option>
                </select>
            </label>
            <NumberField label=tr("Weitere Einnahmen", "Other income") unit="CHF" optional=true
                value=Signal::derive(move || draft.with(|d| d.other_income))
                on_change={move |v: Option<f64>| draft.update(|d| d.other_income = v)}
                hint=tr("Z. B. Nebenjob oder Kinderzulagen. Sonst leer lassen.", "E.g. a side job or child allowance. Otherwise leave it empty.") />
        </div>
        {extra_salary_question(draft, 13)}
        {extra_salary_question(draft, 14)}
        {move || draft.with(|d| (d.monthly_salary.unwrap_or(0.0) > 0.0).then(|| view! {
            <p class="wizard-note">
                {tr("Du hast jeden Monat ", "You have ")} <strong>{format_chf(d.income())}</strong> {tr(" zur Verfügung.", " available every month.")}
                {reserved_text(&d.answers()).map(|text| format!(" {text}"))}
            </p>
        }))}
    }
}

fn fixed_step(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <AmountFields draft fields=fixed_fields() group=Group::Fixed />
        <p class="wizard-note">
            {tr("Fixkosten: ", "Fixed costs: ")} <strong>{move || format_chf(draft.with(Draft::fixed_total))}</strong> {tr(", das sind ", ", that is ")}
            <strong>{move || format_percent(draft.with(Draft::fixed_share))}</strong> {tr(" deines Einkommens.", " of your income.")}
        </p>
    }
}

fn model_step(draft: RwSignal<Draft>) -> impl IntoView {
    let recommended = move || recommend_model(draft.with(Draft::fixed_share));
    let note = move || {
        let share = draft.with(Draft::fixed_share);
        if share == 0.0 {
            tr("Du hast noch keine Fixkosten eingetragen. Der Klassiker ist ein guter Startpunkt – du kannst die Aufteilung später jederzeit anpassen.", "You have not entered any fixed costs yet. The classic is a good starting point – you can change the split at any time later.").to_owned()
        } else if recommended() == ModelId::HighFixed {
            trf!(
                "Deine Fixkosten machen {} aus – mehr als die Hälfte. Darum empfehle ich dir die Variante mit mehr Platz für Fixkosten.",
                "Your fixed costs take up {} – more than half. That is why I recommend the option with more room for fixed costs.",
                format_percent(share)
            )
        } else {
            trf!(
                "Deine Fixkosten machen {} aus und passen damit gut in den Klassiker.",
                "Your fixed costs take up {}, which fits the classic well.",
                format_percent(share)
            )
        }
    };
    view! {
        <dl class="pot-legend">
            {POTS.iter().map(|&pot| view! {
                <div>
                    <dt><span class=format!("legend__swatch pot--{}", pot.key()) aria-hidden="true"></span> " " {pot.name()}</dt>
                    <dd>{pot.explanation()}</dd>
                </div>
            }).collect_view()}
        </dl>
        <div class="models" role="radiogroup" aria-label=tr("Aufteilung", "Split")>
            {split_models().into_iter().map(|m| {
                let id = m.id;
                let active = move || draft.with(|d| d.model_id == Some(id));
                let amounts = move || {
                    let income = draft.with(Draft::income);
                    format!("{} · {} · {}", format_chf(income * m.shares.needs), format_chf(income * m.shares.wants),
                        format_chf(income * m.shares.savings))
                };
                view! {
                    <button type="button" role="radio" aria-checked=move || active().to_string() class="model"
                        class:model--active=active on:click=move |_| draft.update(|d| d.model_id = Some(id))>
                        <span class="model__head">
                            <strong>{m.name}</strong>
                            {move || (recommended() == id).then(|| view! { <span class="tag tag--recommended">{tr("Empfohlen für dich", "Recommended for you")}</span> })}
                        </span>
                        {pot_bar(m.shares)}
                        <span class="model__amounts">{amounts}</span>
                        <span class="model__text">{m.summary}</span>
                        <span class="model__text muted">{m.suited_for}</span>
                    </button>
                }
            }).collect_view()}
        </div>
        <p class="wizard-note">{note}</p>
    }
}

fn savings_step(draft: RwSignal<Draft>) -> impl IntoView {
    let choose = move |has: bool| {
        draft.update(|d| {
            d.has_emergency_fund = Some(has);
            d.savings = to_draft(suggest_savings(&model_by_id(d.model()), d.income(), has));
        })
    };
    let answered = move || draft.with(|d| d.has_emergency_fund);
    view! {
        <p class="wizard-question">{tr("Hast du schon einen Notgroschen von 3–6 Monatsausgaben?", "Do you already have an emergency fund of 3–6 months of expenses?")}</p>
        <div class="button-row" role="radiogroup" aria-label=tr("Notgroschen vorhanden?", "Emergency fund available?")>
            {[true, false].into_iter().map(|value| view! {
                <button type="button" role="radio" aria-checked=move || (answered() == Some(value)).to_string()
                    class="button" class:button--primary=move || answered() == Some(value) on:click=move |_| choose(value)>
                    {if value { tr("Ja, habe ich", "Yes, I do") } else { tr("Nein, noch nicht", "No, not yet") }}
                </button>
            }).collect_view()}
        </div>
        <Show when=move || answered().is_some()>
            <p class="wizard-note">
                {move || if answered() == Some(true) {
                    tr("Sehr gut! Dann kann dein Sparbetrag ganz in Vorsorge und Anlagen fliessen.", "Very good! Then all your savings can go into retirement and investments.")
                } else {
                    tr("Dann baust du ihn zuerst auf: Die Hälfte deines Sparbetrags geht in den Notgroschen, bis er voll ist. Danach verschiebst du diesen Betrag ins Anlegen.", "Then build it up first: half of your savings go into the emergency fund until it is full. After that you move this amount to investing.")
                }}
                {tr(" Das ist mein Vorschlag – passe die Beträge an, wie es für dich stimmt.", " This is my suggestion – adjust the amounts as it suits you.")}
            </p>
            <AmountFields draft fields=savings_fields() group=Group::Savings />
            {move || draft.with(|d| {
                let target = (d.income() * model_by_id(d.model()).shares.savings + 0.5).floor();
                gauge(tr("Sparen", "Savings"), d.savings_total(), target)
            })}
        </Show>
    }
}

fn lifestyle_step(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <h3 class="wizard-subtitle">{tr("Rückstellungen", "Reserves")}</h3>
        <AmountFields draft fields=reserve_fields() group=Group::Lifestyle />
        <h3 class="wizard-subtitle">{tr("Freizeit & Lebensstil", "Leisure & lifestyle")}</h3>
        <AmountFields draft fields=lifestyle_fields() group=Group::Lifestyle />
        {move || draft.with(|d| gauge(tr("Verteilt", "Allocated"), total(&d.lifestyle_amounts()), d.remaining().max(0.0)))}
        <button type="button" class="button button--ghost button--add"
            on:click=move |_| draft.update(|d| d.lifestyle = to_draft(suggest_lifestyle(d.remaining())))>
            {tr("Vorschlag neu berechnen", "Recalculate suggestion")}
        </button>
    }
}

fn summary(answers: &WizardAnswers, budget: &Budget) -> impl IntoView + use<> {
    let income = monthly_income(
        answers.monthly_salary,
        answers.salary_payments_per_year,
        answers.extra_salaries,
        answers.other_income,
    );
    let pots = compare_pots(answers);
    let rest = round_cents(income - pots.iter().map(|p| p.actual).sum::<f64>());
    let savings = pots[2];
    let model = model_by_id(answers.model_id);
    let good = rest >= 0.0;
    let headline = if good {
        tr("Dein Budget geht auf", "Your budget adds up")
    } else {
        tr("Dein Budget geht nicht auf", "Your budget does not add up")
    };
    let text = if rest > 0.0 {
        trf!(
            "Von {} sind {} verteilt; {} sind noch frei.",
            "Of {}, {} are allocated; {} are left.",
            format_chf(income),
            format_chf(income - rest),
            format_chf(rest)
        )
    } else if rest == 0.0 {
        trf!("Jeder Franken deiner {} hat eine Aufgabe.", "Every franc of your {} has a job.", format_chf(income))
    } else {
        trf!(
            "Du verteilst {} mehr, als du einnimmst. Kürze am besten bei Freizeit oder Rückstellungen.",
            "You allocate {} more than you earn. It is best to cut back on leisure or reserves.",
            format_chf(-rest)
        )
    };
    let savings_end = if savings.actual_share + 0.005 >= savings.target_share {
        tr(" – wie vorgesehen.", " – as planned.").to_owned()
    } else {
        trf!(" – vorgesehen waren {}.", " – {} were planned.", format_percent(savings.target_share))
    };

    view! {
        <div class=if good { "verdict verdict--good" } else { "verdict verdict--gap" } role="status">
            <p class="verdict__headline"><StatusIcon passed=good />{headline}</p>
            <p>{text} {tr(" Du sparst ", " You save ")} <strong>{format_percent(savings.actual_share)}</strong> {tr(" deines Einkommens", " of your income")} {savings_end}</p>
            {reserved_text(answers).map(|text| view! { <p>{text}</p> })}
        </div>
        <h3>{tr("Deine Aufteilung im Vergleich zu «", "Your split compared with “")} {model.name} {tr("»", "”")}</h3>
        <ul class="pots">
            {pots.into_iter().map(|p| view! {
                <li class="pot">
                    <span class="pot__name">
                        <span class=format!("legend__swatch pot--{}", p.pot.key()) aria-hidden="true"></span> " " {p.pot.name()}
                    </span>
                    <span class="pot__value">{format_chf(p.actual)} " · " {format_percent(p.actual_share)}</span>
                    <span class="pot__track">
                        <span class=format!("pot__fill pot--{}", p.pot.key()) style:width=format!("{}%", (p.actual_share * 100.0).min(100.0))></span>
                        <span class="pot__target" style:left=format!("{}%", p.target_share * 100.0)
                            title=trf!("Richtwert {}", "Guideline {}", format_percent(p.target_share))></span>
                    </span>
                    <span class="pot__detail muted">{tr("Richtwert ", "Guideline ")} {format_percent(p.target_share)} " = " {format_chf(p.target)}</span>
                </li>
            }).collect_view()}
        </ul>
        <h3>{tr("Deine Kategorien", "Your categories")}</h3>
        <ul class="wizard-assets">
            {budget.categories.iter().map(|c| {
                let amount: f64 = c.items.iter().map(|i| i.amount).sum();
                let names: Vec<&str> = c.items.iter().map(|i| i.name.as_str()).collect();
                view! { <li><strong>{c.name.clone()}</strong> ": " {format_chf(amount)} " – " {names.join(", ")}</li> }
            }).collect_view()}
        </ul>
        <p class="muted">{tr("Die Aufteilungen sind Faustregeln als Orientierung – keine Finanzberatung.", "The splits are rules of thumb for orientation – not financial advice.")}</p>
    }
}

#[component]
pub fn BudgetWizard(
    initial_name: String,
    #[prop(into)] on_cancel: Callback<()>,
    #[prop(into)] on_finish: Callback<(String, Budget)>,
) -> impl IntoView {
    let draft = RwSignal::new(Draft::new(initial_name));
    let step = RwSignal::new(0usize);
    let shown_last = StoredValue::new(0usize);
    let is_summary = move || step.get() == STEP_COUNT;
    let current_blocker = move || draft.with(|d| blocker(step.get(), d));
    let result = Memo::new(move |_| {
        is_summary().then(|| {
            let answers = draft.with(Draft::answers);
            (answers.clone(), validate_budget(&budget_from_wizard(&answers)))
        })
    });

    let go_to = move |index: usize| {
        draft.update(|d| prepare(index, d));
        step.set(index);
        scroll_to_top();
    };
    let finish = move |_| {
        if let Some((_, Ok(budget))) = result.get_untracked() {
            on_finish.run((draft.with_untracked(|d| d.name.trim().to_owned()), budget));
        }
    };

    // The body only depends on the step, so typing never re-creates an input.
    let body = move || {
        match step.get() {
        0 => income_step(draft).into_any(),
        1 => fixed_step(draft).into_any(),
        2 => model_step(draft).into_any(),
        3 => savings_step(draft).into_any(),
        4 => lifestyle_step(draft).into_any(),
        _ => (move || match result.get() {
            Some((answers, Ok(budget))) => summary(&answers, &budget).into_any(),
            Some((_, Err(issues))) => {
                let message = issues.first().map(|i| i.message.clone()).unwrap_or_default();
                view! { <p class="banner banner--error">{tr("Das Budget ist noch nicht gültig: ", "The budget is not valid yet: ")} {message}</p> }.into_any()
            }
            None => ().into_any(),
        })
        .into_any(),
    }
    };

    view! {
            <main class="app wizard">
                <header class="header">
                    <div class="header__title">
                        <button type="button" class="button button--ghost" on:click=move |_| on_cancel.run(())>{tr("← Abbrechen", "← Cancel")}</button>
                        <h1>{tr("Neues Budget", "New budget")}</h1>
                    </div>
                </header>
                <section class="card wizard-card">
                    <p class="wizard-progress">{tr("Schritt ", "Step ")} {move || step.get() + 1} {tr(" von ", " of ")} {STEP_COUNT + 1}</p>
                    <div class="wizard-progress-bar" aria-hidden="true">
                        <span style:width=move || format!("{}%", (step.get() + 1) as f64 / (STEP_COUNT + 1) as f64 * 100.0)></span>
                    </div>
                    <h2>{move || title(step.get())}</h2>
                    <p class="wizard-intro">{move || intro(step.get(), draft)}</p>
    {move || {
                        // The new step comes in from the side it lies on.
                        let now = step.get();
                        let back = now < shown_last.get_value();
                        shown_last.set_value(now);
                        view! { <div class="wizard-step" class:wizard-step--back=back>{body()}</div> }
                    }}
                    <div class="wizard-nav">
                        <button type="button" class="button button--ghost" disabled=move || step.get() == 0
                            on:click=move |_| go_to(step.get_untracked() - 1)>
                            {tr("Zurück", "Back")}
                        </button>
                        {move || current_blocker().map(|text| view! { <span class="muted wizard-hint">{text}</span> })}
                        {move || if is_summary() {
                            view! {
                                <button type="button" class="button button--primary"
                                    disabled=move || !matches!(result.get(), Some((_, Ok(_)))) on:click=finish>
                                    {tr("Budget erstellen", "Create budget")}
                                </button>
                            }.into_any()
                        } else {
                            view! {
                                <button type="button" class="button button--primary" disabled=move || current_blocker().is_some()
                                    on:click=move |_| go_to(step.get_untracked() + 1)>
                                    {tr("Weiter", "Next")}
                                </button>
                            }.into_any()
                        }}
                    </div>
                </section>
            </main>
        }
}
