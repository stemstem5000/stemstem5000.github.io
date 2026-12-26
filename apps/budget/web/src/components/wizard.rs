//! Guided setup of a new budget: income, fixed costs, a split model with
//! explanations, then suggested amounts for savings and lifestyle that the
//! user can adjust. Empty amount fields count as 0.

use std::collections::BTreeMap;

use budget_core::math::round_cents;
use budget_core::wizard::{
    Amounts, ExtraSalaries, ExtraSalary, FIXED_FIELDS, LIFESTYLE_FIELDS, ModelId, POTS, RESERVE_FIELDS, SAVINGS_FIELDS,
    SPLIT_MODELS, Shares, WizardAnswers, WizardField, budget_from_wizard, compare_pots, extra_salaries, model_by_id,
    monthly_income, recommend_model, reserved_salaries, suggest_lifestyle, suggest_savings, total,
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
        total(&filled(&FIXED_FIELDS, &self.fixed))
    }

    fn savings_total(&self) -> f64 {
        total(&filled(&SAVINGS_FIELDS, &self.savings))
    }

    fn lifestyle_amounts(&self) -> Amounts {
        let fields: Vec<WizardField> = RESERVE_FIELDS.iter().chain(&LIFESTYLE_FIELDS).copied().collect();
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
            fixed: filled(&FIXED_FIELDS, &self.fixed),
            model_id: self.model(),
            savings: filled(&SAVINGS_FIELDS, &self.savings),
            lifestyle: self.lifestyle_amounts(),
        }
    }
}

// ---------------------------------------------------------------------------
// Steps

const STEP_COUNT: usize = 5;

fn title(step: usize) -> &'static str {
    match step {
        0 => "Hallo! Wie viel kommt jeden Monat rein?",
        1 => "Was geht fix weg?",
        2 => "Wie möchtest du aufteilen?",
        3 => "Sparen & Vorsorge",
        4 => "Rückstellungen & Freizeit",
        _ => "Dein Budget auf einen Blick",
    }
}

/// Why the step cannot be finished yet, or None if it can.
fn blocker(step: usize, d: &Draft) -> Option<&'static str> {
    match step {
        0 if d.name.trim().is_empty() => Some("Bitte gib deinem Budget einen Namen."),
        0 if d.monthly_salary.is_none_or(|v| !is_amount(Some(v)) || v == 0.0) => {
            Some("Bitte gib deinen Nettolohn pro Monat ein.")
        }
        0 if !is_amount(d.other_income) => Some("Bitte prüfe die weiteren Einnahmen."),
        1 if !all_amounts(&d.fixed) => Some("Bitte prüfe die Beträge – negative Zahlen gehen nicht."),
        2 if d.model_id.is_none() => Some("Bitte wähle eine Aufteilung."),
        3 if d.has_emergency_fund.is_none() => Some("Bitte sag mir, ob du schon einen Notgroschen hast."),
        3 if !all_amounts(&d.savings) => Some("Bitte prüfe die Beträge."),
        4 if !all_amounts(&d.lifestyle) => Some("Bitte prüfe die Beträge."),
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

const TAXES_COVERED_HINT: &str = "Leer lassen, wenn dein reservierter Lohn reicht. Sonst: was pro Monat noch fehlt.";

#[component]
fn AmountFields(draft: RwSignal<Draft>, fields: &'static [WizardField], group: Group) -> impl IntoView {
    view! {
        <div class="wizard-fields">
            {fields.iter().map(|f| {
                let key = f.key;
                // The usual advice to set taxes aside each month would be wrong here.
                let covered = key == "taxes" && draft.with_untracked(Draft::taxes_reserved);
                let (hint, info) = if covered { (TAXES_COVERED_HINT, "") } else { (f.hint, f.info) };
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
        " – genau aufgeteilt.".to_owned()
    } else if diff > 0.0 {
        format!(" – noch {} frei.", format_chf(diff))
    } else {
        format!(" – {} mehr als vorgesehen.", format_chf(-diff))
    };
    view! {
        <p class="wizard-note" class:wizard-note--warn=diff < 0.0>
            {label} ": " <strong>{format_chf(amount)}</strong> " von " {format_chf(target)} {rest}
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
        0 => "Ich helfe dir, dein Einkommen sinnvoll aufzuteilen – das dauert etwa fünf Minuten. Du gibst an, was du \
              verdienst und was fix weggeht; für den Rest mache ich dir Vorschläge, die du anpassen kannst. Alle \
              Beträge sind pro Monat."
            .into_any(),
        1 => "Fixkosten sind Ausgaben, die jeden Monat anfallen und die du kurzfristig kaum ändern kannst. Trag ein, \
              was du weisst – leere Felder zählen als 0. Bei jährlichen Rechnungen nimmst du den Jahresbetrag geteilt \
              durch 12."
            .into_any(),
        2 => "Eine bewährte Methode ist, das Einkommen in drei Töpfe aufzuteilen. Jeder Franken bekommt so eine \
              Aufgabe, und du siehst auf einen Blick, ob das Verhältnis stimmt. Die Prozente sind Richtwerte, keine \
              starren Regeln."
            .into_any(),
        3 => (move || {
            let d = draft.get();
            let share = model_by_id(d.model()).shares.savings;
            view! {
                "Bei deiner Aufteilung sind " <strong>{format_percent(share)}</strong> ", also "
                <strong>{format_chf(d.income() * share)}</strong> " pro Monat, für deine Zukunft vorgesehen. Tipp: "
                "Richte einen Dauerauftrag ein, der am Zahltag ausgeführt wird – «zuerst dich selbst bezahlen»."
            }
        })
        .into_any(),
        4 => (move || {
            view! {
                "Nach Fixkosten und Sparen bleiben dir " <strong>{format_chf(draft.with(Draft::remaining))}</strong> ". "
                "Einen Teil davon legst du als " <strong>"Rückstellungen"</strong> " zurück: Geld für Ausgaben, die nicht "
                "jeden Monat kommen – Ferien, Kleider, Geschenke, Zahnarzt. Wer dafür monatlich einen fixen Betrag auf ein "
                "separates Konto überweist, wird von grossen Rechnungen nicht überrascht. Der Rest ist für Freizeit und Genuss."
            }
        })
        .into_any(),
        _ => "Mit «Budget erstellen» übernimmst du alles. Danach kannst du jeden Betrag unter «Plan» anpassen, \
              Positionen ergänzen und das Budget als Datei speichern."
            .into_any(),
    }
}

/// Asks what happens with the extra salary `number` (13 or 14), if there is one.
fn extra_salary_question(draft: RwSignal<Draft>, number: u32) -> impl IntoView {
    let index = number as usize - 13;
    let exists = Memo::new(move |_| draft.with(|d| d.salary_payments_per_year >= f64::from(number)));
    let question = format!("Ist dein {number}. Monatslohn schon für etwas reserviert?");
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
                                ExtraSalary::Spread => "Nein, verteilen",
                                ExtraSalary::Taxes => "Ja, für Steuern",
                                ExtraSalary::Other => "Ja, für anderes",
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
            <span class="field__label">"Name des Budgets"</span>
            <input maxlength="100" placeholder="z. B. Budget 2027" prop:value=move || draft.with(|d| d.name.clone())
                on:input=move |ev| draft.update(|d| d.name = event_target_value(&ev)) />
            <span class="field__hint">"So heisst später auch die Datei."</span>
        </label>
        <div class="wizard-fields">
            <NumberField label="Nettolohn pro Monat" unit="CHF" optional=true
                value=Signal::derive(move || draft.with(|d| d.monthly_salary))
                on_change={move |v: Option<f64>| draft.update(|d| d.monthly_salary = v)}
                info="Der Betrag, der auf deinem Konto landet – nach Abzug von AHV, Pensionskasse usw." />
            <label class="field">
                <span class="field__label">
                    "Monatslöhne pro Jahr"
                    <Info about="Monatslöhne pro Jahr">
                        "Einen 13. oder 14. Monatslohn verteile ich auf 12 Monate, ausser du hast ihn schon für etwas reserviert."
                    </Info>
                </span>
                <select aria-label="Monatslöhne pro Jahr" prop:value=move || draft.with(|d| d.salary_payments_per_year.to_string())
                    on:change=move |ev| {
                        let value = event_target_value(&ev).parse().unwrap_or(12.0);
                        draft.update(|d| d.salary_payments_per_year = value);
                    }>
                    <option value="12">"12"</option>
                    <option value="13">"13 (mit 13. Monatslohn)"</option>
                    <option value="14">"14"</option>
                </select>
            </label>
            <NumberField label="Weitere Einnahmen" unit="CHF" optional=true
                value=Signal::derive(move || draft.with(|d| d.other_income))
                on_change={move |v: Option<f64>| draft.update(|d| d.other_income = v)}
                hint="Z. B. Nebenjob oder Kinderzulagen. Sonst leer lassen." />
        </div>
        {extra_salary_question(draft, 13)}
        {extra_salary_question(draft, 14)}
        {move || draft.with(|d| (d.monthly_salary.unwrap_or(0.0) > 0.0).then(|| view! {
            <p class="wizard-note">
                "Du hast jeden Monat " <strong>{format_chf(d.income())}</strong> " zur Verfügung."
                {reserved_text(&d.answers()).map(|text| format!(" {text}"))}
            </p>
        }))}
    }
}

fn fixed_step(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <AmountFields draft fields=&FIXED_FIELDS group=Group::Fixed />
        <p class="wizard-note">
            "Fixkosten: " <strong>{move || format_chf(draft.with(Draft::fixed_total))}</strong> ", das sind "
            <strong>{move || format_percent(draft.with(Draft::fixed_share))}</strong> " deines Einkommens."
        </p>
    }
}

fn model_step(draft: RwSignal<Draft>) -> impl IntoView {
    let recommended = move || recommend_model(draft.with(Draft::fixed_share));
    let note = move || {
        let share = draft.with(Draft::fixed_share);
        if share == 0.0 {
            "Du hast noch keine Fixkosten eingetragen. Der Klassiker ist ein guter Startpunkt – du kannst die Aufteilung später jederzeit anpassen.".to_owned()
        } else if recommended() == ModelId::HighFixed {
            format!(
                "Deine Fixkosten machen {} aus – mehr als die Hälfte. Darum empfehle ich dir die Variante mit mehr Platz für Fixkosten.",
                format_percent(share)
            )
        } else {
            format!("Deine Fixkosten machen {} aus und passen damit gut in den Klassiker.", format_percent(share))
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
        <div class="models" role="radiogroup" aria-label="Aufteilung">
            {SPLIT_MODELS.iter().map(|m| {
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
                            {move || (recommended() == id).then(|| view! { <span class="tag tag--recommended">"Empfohlen für dich"</span> })}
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
            d.savings = to_draft(suggest_savings(model_by_id(d.model()), d.income(), has));
        })
    };
    let answered = move || draft.with(|d| d.has_emergency_fund);
    view! {
        <p class="wizard-question">"Hast du schon einen Notgroschen von 3–6 Monatsausgaben?"</p>
        <div class="button-row" role="radiogroup" aria-label="Notgroschen vorhanden?">
            {[true, false].into_iter().map(|value| view! {
                <button type="button" role="radio" aria-checked=move || (answered() == Some(value)).to_string()
                    class="button" class:button--primary=move || answered() == Some(value) on:click=move |_| choose(value)>
                    {if value { "Ja, habe ich" } else { "Nein, noch nicht" }}
                </button>
            }).collect_view()}
        </div>
        <Show when=move || answered().is_some()>
            <p class="wizard-note">
                {move || if answered() == Some(true) {
                    "Sehr gut! Dann kann dein Sparbetrag ganz in Vorsorge und Anlagen fliessen."
                } else {
                    "Dann baust du ihn zuerst auf: Die Hälfte deines Sparbetrags geht in den Notgroschen, bis er voll ist. Danach verschiebst du diesen Betrag ins Anlegen."
                }}
                " Das ist mein Vorschlag – passe die Beträge an, wie es für dich stimmt."
            </p>
            <AmountFields draft fields=&SAVINGS_FIELDS group=Group::Savings />
            {move || draft.with(|d| {
                let target = (d.income() * model_by_id(d.model()).shares.savings + 0.5).floor();
                gauge("Sparen", d.savings_total(), target)
            })}
        </Show>
    }
}

fn lifestyle_step(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <h3 class="wizard-subtitle">"Rückstellungen"</h3>
        <AmountFields draft fields=&RESERVE_FIELDS group=Group::Lifestyle />
        <h3 class="wizard-subtitle">"Freizeit & Lebensstil"</h3>
        <AmountFields draft fields=&LIFESTYLE_FIELDS group=Group::Lifestyle />
        {move || draft.with(|d| gauge("Verteilt", total(&d.lifestyle_amounts()), d.remaining().max(0.0)))}
        <button type="button" class="button button--ghost button--add"
            on:click=move |_| draft.update(|d| d.lifestyle = to_draft(suggest_lifestyle(d.remaining())))>
            "Vorschlag neu berechnen"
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
    let headline = if good { "Dein Budget geht auf" } else { "Dein Budget geht nicht auf" };
    let text = if rest > 0.0 {
        format!(
            "Von {} sind {} verteilt; {} sind noch frei.",
            format_chf(income),
            format_chf(income - rest),
            format_chf(rest)
        )
    } else if rest == 0.0 {
        format!("Jeder Franken deiner {} hat eine Aufgabe.", format_chf(income))
    } else {
        format!(
            "Du verteilst {} mehr, als du einnimmst. Kürze am besten bei Freizeit oder Rückstellungen.",
            format_chf(-rest)
        )
    };
    let savings_end = if savings.actual_share + 0.005 >= savings.target_share {
        " – wie vorgesehen.".to_owned()
    } else {
        format!(" – vorgesehen waren {}.", format_percent(savings.target_share))
    };

    view! {
        <div class=if good { "verdict verdict--good" } else { "verdict verdict--gap" } role="status">
            <p class="verdict__headline"><StatusIcon passed=good />{headline}</p>
            <p>{text} " Du sparst " <strong>{format_percent(savings.actual_share)}</strong> " deines Einkommens" {savings_end}</p>
            {reserved_text(answers).map(|text| view! { <p>{text}</p> })}
        </div>
        <h3>"Deine Aufteilung im Vergleich zu «" {model.name} "»"</h3>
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
                            title=format!("Richtwert {}", format_percent(p.target_share))></span>
                    </span>
                    <span class="pot__detail muted">"Richtwert " {format_percent(p.target_share)} " = " {format_chf(p.target)}</span>
                </li>
            }).collect_view()}
        </ul>
        <h3>"Deine Kategorien"</h3>
        <ul class="wizard-assets">
            {budget.categories.iter().map(|c| {
                let amount: f64 = c.items.iter().map(|i| i.amount).sum();
                let names: Vec<&str> = c.items.iter().map(|i| i.name.as_str()).collect();
                view! { <li><strong>{c.name.clone()}</strong> ": " {format_chf(amount)} " – " {names.join(", ")}</li> }
            }).collect_view()}
        </ul>
        <p class="muted">"Die Aufteilungen sind Faustregeln als Orientierung – keine Finanzberatung."</p>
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
    let body = move || match step.get() {
        0 => income_step(draft).into_any(),
        1 => fixed_step(draft).into_any(),
        2 => model_step(draft).into_any(),
        3 => savings_step(draft).into_any(),
        4 => lifestyle_step(draft).into_any(),
        _ => (move || match result.get() {
            Some((answers, Ok(budget))) => summary(&answers, &budget).into_any(),
            Some((_, Err(issues))) => {
                let message = issues.first().map(|i| i.message.clone()).unwrap_or_default();
                view! { <p class="banner banner--error">"Das Budget ist noch nicht gültig: " {message}</p> }.into_any()
            }
            None => ().into_any(),
        })
        .into_any(),
    };

    view! {
            <main class="app wizard">
                <header class="header">
                    <div class="header__title">
                        <button type="button" class="button button--ghost" on:click=move |_| on_cancel.run(())>"← Abbrechen"</button>
                        <h1>"Neues Budget"</h1>
                    </div>
                </header>
                <section class="card wizard-card">
                    <p class="wizard-progress">"Schritt " {move || step.get() + 1} " von " {STEP_COUNT + 1}</p>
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
                            "Zurück"
                        </button>
                        {move || current_blocker().map(|text| view! { <span class="muted wizard-hint">{text}</span> })}
                        {move || if is_summary() {
                            view! {
                                <button type="button" class="button button--primary"
                                    disabled=move || !matches!(result.get(), Some((_, Ok(_)))) on:click=finish>
                                    "Budget erstellen"
                                </button>
                            }.into_any()
                        } else {
                            view! {
                                <button type="button" class="button button--primary" disabled=move || current_blocker().is_some()
                                    on:click=move |_| go_to(step.get_untracked() + 1)>
                                    "Weiter"
                                </button>
                            }.into_any()
                        }}
                    </div>
                </section>
            </main>
        }
}
