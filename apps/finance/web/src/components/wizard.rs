//! Guided setup of a new client: one topic per step, with sensible defaults.
//! Answers are kept as a draft (fields may still be empty) and turned into a
//! validated plan at the end.

use std::borrow::Cow;

use finanzapp_core::pensions::{ahv_pension_for_net_salary, career_share, pension_fund_for_net_salary};
use finanzapp_core::yearly_limits::limits_of;
use finanzapp_core::{
    DEFAULT_INFLATION, DEFAULT_PLAN_UNTIL_AGE, DEFAULT_RETIREMENT_AGE, DEFAULT_TARGET_REPLACEMENT_RATE,
    DEFAULT_WITHDRAWAL_RATE, FinancialPlan, InvestmentAnswer, RetiredAnswers, SavingsAnswer, WizardAnswers,
    evaluate_plan, plan_from_wizard, retired_plan_from_wizard, retirement_year_of, validate_plan,
};
use leptos::prelude::*;

use super::number_field::NumberField;
use super::overview::StatusIcon;
use super::plan_form::{CAREER_GAPS_HINT, CAREER_GAPS_LABEL, WITHOUT_PENSION_FUND_INFO, WITHOUT_PENSION_FUND_LABEL};
use super::retirement::DrawdownStatus;
use crate::browser::{format_amount, format_chf, format_percent, today};

#[derive(Clone, Default, PartialEq)]
struct SavingsDraft {
    balance: Option<f64>,
    monthly_contribution: Option<f64>,
    expected_return: Option<f64>,
}

#[derive(Clone, PartialEq)]
struct InvestmentDraft {
    /// Stable key for the list, independent of the position.
    key: u32,
    name: String,
    savings: SavingsDraft,
}

#[derive(Clone, PartialEq)]
struct Draft {
    name: String,
    /// The first question; None until answered.
    retired: Option<bool>,
    birth_year: Option<f64>,
    retirement_age: Option<f64>,
    monthly_net_salary: Option<f64>,
    salary_payments_per_year: f64,
    emergency_fund: SavingsDraft,
    has_pillar3a: Option<bool>,
    pillar3a: SavingsDraft,
    investments: Vec<InvestmentDraft>,
    next_key: u32,
    withdrawal_rate: Option<f64>,
    inflation: Option<f64>,
    /// None: estimated from the salary.
    ahv_monthly: Option<f64>,
    pension_fund_monthly: Option<f64>,
    career_gaps: bool,
    without_pension_fund: bool,
    target_replacement_rate: Option<f64>,
    /// Only in retirement.
    monthly_need: Option<f64>,
    plan_until_age: Option<f64>,
}

impl Draft {
    fn new(name: String) -> Self {
        let zero = Some(0.0);
        Self {
            name,
            retired: None,
            birth_year: None,
            retirement_age: Some(f64::from(DEFAULT_RETIREMENT_AGE)),
            monthly_net_salary: None,
            salary_payments_per_year: 12.0,
            emergency_fund: SavingsDraft { balance: zero, monthly_contribution: zero, expected_return: zero },
            has_pillar3a: None,
            pillar3a: SavingsDraft::default(),
            investments: Vec::new(),
            next_key: 1,
            withdrawal_rate: Some(DEFAULT_WITHDRAWAL_RATE),
            inflation: Some(DEFAULT_INFLATION),
            ahv_monthly: None,
            pension_fund_monthly: None,
            career_gaps: false,
            without_pension_fund: false,
            target_replacement_rate: Some(DEFAULT_TARGET_REPLACEMENT_RATE),
            monthly_need: None,
            plan_until_age: Some(f64::from(DEFAULT_PLAN_UNTIL_AGE)),
        }
    }

    /// The name if it is one word (a person's first name); a plan name like «Vorsorge Anna» is no greeting.
    fn first_name(&self) -> &str {
        let mut words = self.name.split_whitespace();
        match (words.next(), words.next()) {
            (Some(first), None) => first,
            _ => "",
        }
    }

    fn is_retired(&self) -> bool {
        self.retired == Some(true)
    }

    /// Birth year and retirement age as whole numbers, if both are entered.
    fn years(&self) -> Option<(i32, i32)> {
        let whole = |v: Option<f64>| v.filter(|v| v.is_finite() && v.fract() == 0.0).map(|v| v as i32);
        Some((whole(self.birth_year)?, whole(self.retirement_age)?))
    }
}

fn amount(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite() && *v >= 0.0)
}

/// An optional amount: empty is fine (Some(None)), an invalid entry is not (None).
fn optional_amount(value: Option<f64>) -> Option<Option<f64>> {
    match value {
        None => Some(None),
        some => amount(some).map(Some),
    }
}

fn rate(value: Option<f64>) -> Option<f64> {
    value.filter(|v| v.is_finite() && *v > -1.0 && *v <= 1.0)
}

/// In retirement nothing is saved any more, and the field is not shown.
fn savings(s: &SavingsDraft, retired: bool) -> Option<SavingsAnswer> {
    Some(SavingsAnswer {
        balance: amount(s.balance)?,
        monthly_contribution: if retired { 0.0 } else { amount(s.monthly_contribution)? },
        expected_return: rate(s.expected_return)?,
    })
}

fn investment(i: &InvestmentDraft, retired: bool) -> Option<InvestmentAnswer> {
    (!i.name.trim().is_empty()).then_some(())?;
    Some(InvestmentAnswer { name: i.name.clone(), savings: savings(&i.savings, retired)? })
}

fn pillar3a(d: &Draft) -> Option<Option<SavingsAnswer>> {
    match d.has_pillar3a? {
        true => savings(&d.pillar3a, d.is_retired()).map(Some),
        false => Some(None),
    }
}

fn investments(d: &Draft) -> Option<Vec<InvestmentAnswer>> {
    d.investments.iter().map(|i| investment(i, d.is_retired())).collect()
}

/// The age to plan to, if it is one the plan accepts for someone born in `birth_year`.
fn until_age(d: &Draft, current_year: i32) -> Option<i32> {
    let age = d.plan_until_age.filter(|a| a.fract() == 0.0 && (50.0..=120.0).contains(a))? as i32;
    (age > current_year - d.birth_year? as i32).then_some(age)
}

fn to_retired_answers(d: &Draft, current_year: i32) -> Option<RetiredAnswers> {
    Some(RetiredAnswers {
        birth_year: d.birth_year? as i32,
        monthly_need: amount(d.monthly_need)?,
        ahv_monthly: amount(d.ahv_monthly)?,
        pension_fund_monthly: amount(d.pension_fund_monthly)?,
        emergency_fund: savings(&d.emergency_fund, true)?,
        pillar3a: pillar3a(d)?,
        investments: investments(d)?,
        inflation: rate(d.inflation)?,
        plan_until_age: until_age(d, current_year)?,
    })
}

/// The plan from the answers; None while some are missing.
fn to_plan(d: &Draft, current_year: i32) -> Option<FinancialPlan> {
    if d.is_retired() {
        Some(retired_plan_from_wizard(&to_retired_answers(d, current_year)?, current_year))
    } else {
        Some(plan_from_wizard(&to_answers(d)?, current_year))
    }
}

fn to_answers(d: &Draft) -> Option<WizardAnswers> {
    let (birth_year, retirement_age) = d.years()?;
    Some(WizardAnswers {
        birth_year,
        retirement_age,
        monthly_net_salary: amount(d.monthly_net_salary)?,
        salary_payments_per_year: d.salary_payments_per_year,
        emergency_fund: savings(&d.emergency_fund, false)?,
        pillar3a: pillar3a(d)?,
        investments: investments(d)?,
        withdrawal_rate: rate(d.withdrawal_rate)?,
        inflation: rate(d.inflation)?,
        ahv_monthly: optional_amount(d.ahv_monthly)?,
        pension_fund_monthly: optional_amount(d.pension_fund_monthly)?,
        career_gaps: d.career_gaps,
        without_pension_fund: d.without_pension_fund,
        target_replacement_rate: amount(d.target_replacement_rate)?,
    })
}

const STEP_COUNT: usize = 6;

fn age_blocker(d: &Draft, current_year: i32) -> Option<&'static str> {
    if d.retirement_age.filter(|a| a.fract() == 0.0 && (40.0..=80.0).contains(a)).is_none() {
        return Some("Bitte gib ein Pensionsalter zwischen 40 und 80 ein.");
    }
    let (birth, age) = d.years()?;
    (retirement_year_of(birth, age) <= current_year).then_some("Die Pensionierung muss in der Zukunft liegen.")
}

/// Why the step cannot be finished yet, or None if it can.
fn blocker(step: usize, d: &Draft, current_year: i32) -> Option<&'static str> {
    match step {
        0 => {
            if d.retired.is_none() {
                return Some("Bitte wähle, ob du noch arbeitest oder schon pensioniert bist.");
            }
            let birth = d.birth_year.filter(|y| y.fract() == 0.0 && *y >= 1900.0 && *y <= f64::from(current_year));
            if birth.is_none() {
                return Some("Bitte gib dein Geburtsjahr ein.");
            }
            if d.is_retired() {
                return None;
            }
            age_blocker(d, current_year)
        }
        1 if d.is_retired() => match (d.monthly_need, d.ahv_monthly, d.pension_fund_monthly) {
            (None, _, _) => Some("Bitte gib ein, wie viel du pro Monat brauchst."),
            (_, None, _) | (_, _, None) => Some("Bitte gib beide Renten ein – 0 ist erlaubt."),
            (need, ahv, pension_fund) => [need, ahv, pension_fund]
                .into_iter()
                .any(|v| amount(v).is_none())
                .then_some("Bitte gib die Beträge als Zahl ein, z. B. 4500 oder 4'500."),
        },
        1 => match d.monthly_net_salary {
            None => Some("Bitte gib deinen Nettolohn pro Monat ein."),
            Some(v) if v.is_nan() => Some("Bitte gib den Nettolohn als Zahl ein, z. B. 6500 oder 6'500."),
            value => amount(value).is_none().then_some("Der Nettolohn darf nicht negativ sein."),
        },
        2 => savings(&d.emergency_fund, d.is_retired())
            .is_none()
            .then_some("Bitte fülle alle Felder aus – 0 ist erlaubt."),
        3 if d.has_pillar3a.is_none() => Some("Bitte wähle, ob du eine Säule 3a hast."),
        3 => pillar3a(d).is_none().then_some("Bitte fülle alle Felder aus."),
        4 => investments(d).is_none().then_some("Bitte fülle bei jeder Anlage alle Felder aus oder entferne sie."),
        5 if d.is_retired() => {
            if rate(d.inflation).is_none() {
                return Some("Bitte gib die Inflation ein.");
            }
            until_age(d, current_year)
                .is_none()
                .then_some("Bitte gib ein Alter bis 120 ein, das über deinem heutigen liegt.")
        }
        5 => {
            if let Some(problem) = age_blocker(d, current_year) {
                return Some(problem);
            }
            let ok = rate(d.withdrawal_rate).is_some()
                && rate(d.inflation).is_some()
                && optional_amount(d.ahv_monthly).is_some()
                && optional_amount(d.pension_fund_monthly).is_some()
                && amount(d.target_replacement_rate).is_some();
            (!ok).then_some("Bitte fülle alle Annahmen aus.")
        }
        _ => None,
    }
}

fn title(step: usize, d: &Draft) -> String {
    match step {
        0 if d.first_name().is_empty() => "Hallo!".to_owned(),
        0 => format!("Hallo {}!", d.first_name()),
        1 if d.is_retired() => "Wie viel brauchst du, und was bekommst du?".to_owned(),
        1 => "Wie viel verdienst du?".to_owned(),
        2 => "Hast du einen Notgroschen?".to_owned(),
        3 if d.is_retired() => "Hast du noch eine Säule 3a?".to_owned(),
        3 => "Zahlst du in die Säule 3a ein?".to_owned(),
        4 => "Was hast du sonst noch angelegt?".to_owned(),
        5 => "Noch ein paar Annahmen".to_owned(),
        _ => "Dein Plan auf einen Blick".to_owned(),
    }
}

fn intro(step: usize, retired: bool) -> &'static str {
    match step {
        0 => {
            "Ich frage dich jetzt Schritt für Schritt alles ab, was es für deinen Plan braucht – das dauert etwa fünf \
              Minuten. Am Schluss siehst du, ob dein Geld im Alter reicht. Zuerst: Arbeitest du noch, oder bist du schon \
              pensioniert?"
        }
        1 if retired => {
            "Aus deinem Bedarf und deinen Renten ergibt sich, wie viel du jeden Monat von deinem Vermögen brauchst."
        }
        3 if retired => {
            "Säule-3a-Guthaben, die du noch nicht bezogen hast. Was schon ausbezahlt ist, gehört zu deinen übrigen Anlagen."
        }
        4 if retired => {
            "Hier kommt dein übriges Vermögen hin, zum Beispiel ETFs, Aktien, Fonds oder das ausbezahlte Geld aus der \
              Pensionskasse. Für jede Anlage brauche ich den aktuellen Wert und welche Rendite du erwartest. Hast du nichts \
              weiter, geh einfach auf «Weiter»."
        }
        5 if retired => {
            "Fast geschafft! Noch zwei Annahmen für die Rechnung. Ich habe übliche Startwerte eingesetzt, du kannst sie \
              später jederzeit ändern."
        }
        1 => {
            "Dein Nettolohn ist die Grundlage für vieles: Daraus berechne ich deine Sparquote, schätze deine Renten aus AHV \
              und Pensionskasse und wie viel du im Alter zum Leben brauchst."
        }
        2 => {
            "Ein Notgroschen ist deine Reserve für Unvorhergesehenes, etwa eine Reparatur oder eine Lücke im Einkommen. Viele \
              halten dafür einige Monatsausgaben auf einem Sparkonto bereit. Er zählt nicht als investiertes Vermögen. Hast du \
              keinen, lass einfach überall 0 stehen."
        }
        3 => {
            "Die Säule 3a ist die private Vorsorge mit Steuervorteil: Einzahlungen kannst du vom steuerbaren Einkommen \
              abziehen, dafür ist das Geld bis kurz vor der Pensionierung gebunden."
        }
        4 => {
            "Hier kommen deine frei verfügbaren Anlagen hin, zum Beispiel ETFs, Aktien, Fonds oder Krypto. Für jede Anlage \
              brauche ich den aktuellen Wert, wie viel du monatlich dazukaufst und welche Rendite du erwartest. Hast du nichts \
              weiter, geh einfach auf «Weiter»."
        }
        5 => {
            "Fast geschafft! Für die Rechnung im Alter brauche ich noch ein paar Annahmen. Ich habe übliche Startwerte \
              eingesetzt – passe sie an, wenn du es genauer weisst. Du kannst sie später jederzeit ändern."
        }
        _ => {
            "Das ist das Ergebnis aus deinen Angaben. Mit «Plan erstellen» übernimmst du alles; danach kannst du jede Zahl \
              unter «Eingaben» anpassen und den Plan als Datei speichern."
        }
    }
}

const RETURN_HINT: &str = "Dein Base Case: was du im Durchschnitt realistisch erwartest. Höhere Renditen gehen meist mit stärkeren Schwankungen einher.";

#[derive(Clone, Default)]
struct SavingsHints {
    balance: Option<&'static str>,
    monthly_contribution: Option<Cow<'static, str>>,
    expected_return: Option<&'static str>,
}

/// Three fields for a savings answer; `select` picks it from the draft (None once it is gone).
fn savings_fields(
    draft: RwSignal<Draft>,
    select: impl Fn(&mut Draft) -> Option<&mut SavingsDraft> + Copy + Send + Sync + 'static,
    return_label: &'static str,
    hints: SavingsHints,
) -> impl IntoView {
    let saves = Memo::new(move |_| draft.with(|d| !d.is_retired()));
    let read = move |get: fn(&SavingsDraft) -> Option<f64>| {
        Signal::derive(move || draft.with(|d| select(&mut d.clone()).and_then(|s| get(s))))
    };
    let write = move |set: fn(&mut SavingsDraft, Option<f64>)| {
        Callback::new(move |v: Option<f64>| {
            draft.update(|d| {
                if let Some(s) = select(d) {
                    set(s, v)
                }
            })
        })
    };
    view! {
        <div class="wizard-fields">
            <NumberField label="Stand heute" unit="CHF" hint=hints.balance.unwrap_or_default()
                value=read(|s| s.balance) on_change=write(|s, v| s.balance = v) />
            {move || saves.get().then(|| view! {
                <NumberField label="Sparen pro Monat" unit="CHF" hint=hints.monthly_contribution.clone().unwrap_or_default()
                    value=read(|s| s.monthly_contribution) on_change=write(|s, v| s.monthly_contribution = v) />
            })}
            <NumberField label=return_label percent=true hint=hints.expected_return.unwrap_or_default()
                value=read(|s| s.expected_return) on_change=write(|s, v| s.expected_return = v) />
        </div>
    }
}

/// Two buttons of which one is chosen.
fn choice(
    question: &'static str,
    options: [(bool, &'static str); 2],
    chosen: impl Fn() -> Option<bool> + Copy + Send + Sync + 'static,
    choose: impl Fn(bool) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    view! {
        <div class="button-row" role="radiogroup" aria-label=question>
            {options.into_iter().map(|(value, label)| view! {
                <button type="button" role="radio"
                    aria-checked=move || (chosen() == Some(value)).to_string()
                    class="button" class:button--primary=move || chosen() == Some(value)
                    on:click=move |_| choose(value)>
                    {label}
                </button>
            }).collect_view()}
        </div>
    }
}

/// A field of the draft that is an amount in CHF or, without `unit`, a rate in percent.
fn draft_field(
    draft: RwSignal<Draft>,
    label: &'static str,
    unit: &'static str,
    hint: &'static str,
    select: fn(&mut Draft) -> &mut Option<f64>,
) -> impl IntoView {
    view! {
        <NumberField label unit percent=unit.is_empty() optional=!unit.is_empty() hint
            value=Signal::derive(move || draft.with(|d| *select(&mut d.clone())))
            on_change=move |v| draft.update(|d| *select(d) = v) />
    }
}

fn step_need(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <div class="wizard-fields">
            {draft_field(draft, "Bedarf pro Monat", "CHF",
                "Alles, was du zum Leben brauchst, mit Steuern und Krankenkasse. Was nur einmal im Jahr kommt, geteilt durch 12.",
                |d| &mut d.monthly_need)}
            {draft_field(draft, "AHV-Rente pro Monat", "CHF",
                "Der Betrag, den du jeden Monat bekommst. Die 13. AHV-Rente rechne ich dazu. Bekommst du keine, trag 0 ein.",
                |d| &mut d.ahv_monthly)}
            {draft_field(draft, "Rente der Pensionskasse pro Monat", "CHF",
                "Hast du dir das Geld auszahlen lassen, trag 0 ein und erfasse es später als Anlage.",
                |d| &mut d.pension_fund_monthly)}
        </div>
    }
}

fn step_retired_assumptions(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <div class="wizard-fields">
            {draft_field(draft, "Planen bis Alter", "Jahre",
                "So lange soll dein Geld reichen. Rechne eher zu lang als zu kurz.", |d| &mut d.plan_until_age)}
            {draft_field(draft, "Inflation", "",
                "Um so viel wird das Leben jedes Jahr teurer.", |d| &mut d.inflation)}
        </div>
    }
}

fn retirement_age_field(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <NumberField label="Pensionsalter" unit="Jahre" optional=true value=Signal::derive(move || draft.with(|d| d.retirement_age))
            on_change=move |v| draft.update(|d| d.retirement_age = v)
            hint="Das ordentliche Rentenalter in der Schweiz ist 65. Gehst du früher, bleibt weniger Zeit zum Sparen und du lebst länger von deinem Vermögen." />
    }
}

fn step_person(draft: RwSignal<Draft>, current_year: i32) -> impl IntoView {
    let retired = move || draft.with(|d| d.retired);
    let asks_age = Memo::new(move |_| {
        draft.with(|d| {
            d.retired == Some(false)
                && d.birth_year.is_some_and(|y| {
                    y >= 1900.0 && retirement_year_of(y as i32, DEFAULT_RETIREMENT_AGE) <= current_year
                })
        })
    });
    let note = move || {
        if retired() != Some(false) {
            return None;
        }
        let (birth, age) = draft.with(Draft::years)?;
        let retirement_year = retirement_year_of(birth, age);
        (retirement_year > current_year).then(|| view! {
            <p class="wizard-note">
                "Du gehst im Jahr " <strong>{retirement_year}</strong> " in Pension – bis dahin sind es noch "
                <strong>{retirement_year - current_year} " Jahre"</strong> ", in denen dein Vermögen wachsen kann. Das Pensionsalter kannst du später unter den Annahmen ändern."
            </p>
        })
    };
    view! {
        <label class="field">
            <span class="field__label">"Name"</span>
            <input prop:value=move || draft.with(|d| d.name.clone()) maxlength="100"
                on:input=move |ev| { let name = event_target_value(&ev); draft.update(|d| d.name = name); } />
            <span class="field__hint">"So heisst später auch die Datei mit deinem Plan."</span>
        </label>
        {choice("Arbeitest du noch?", [(false, "Ich arbeite"), (true, "Ich bin pensioniert")], retired,
            move |value| draft.update(|d| d.retired = Some(value)))}
        <div class="wizard-fields">
            <NumberField label="Geburtsjahr" optional=true value=Signal::derive(move || draft.with(|d| d.birth_year))
                on_change=move |v| draft.update(|d| d.birth_year = v) />
            // The usual age is assumed and can be changed later; here only for someone who has passed it.
            <Show when=move || asks_age.get()>{retirement_age_field(draft)}</Show>
        </div>
        {note}
    }
}

fn step_income(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <div class="wizard-fields">
            <NumberField label="Nettolohn pro Monat" unit="CHF" optional=true
                value=Signal::derive(move || draft.with(|d| d.monthly_net_salary))
                on_change=move |v| draft.update(|d| d.monthly_net_salary = v)
                hint="Der Betrag, der jeden Monat auf deinem Konto landet – nach Abzug von AHV, Pensionskasse usw." />
            <label class="field">
                <span class="field__label">"Monatslöhne pro Jahr"</span>
                <select on:change=move |ev| {
                    if let Ok(n) = event_target_value(&ev).parse::<f64>() { draft.update(|d| d.salary_payments_per_year = n); }
                }>
                    {[(12.0, "12"), (13.0, "13 (mit 13. Monatslohn)"), (14.0, "14")].into_iter().map(|(n, label)| view! {
                        <option value=n.to_string() prop:selected=move || draft.with(|d| d.salary_payments_per_year == n)>{label}</option>
                    }).collect_view()}
                </select>
                <span class="field__hint">"Bekommst du einen 13. Monatslohn, wähle 13."</span>
            </label>
        </div>
        <div class="setting">
            <label class="checkbox">
                <input type="checkbox" prop:checked=move || draft.with(|d| d.without_pension_fund)
                    on:change=move |ev| draft.update(|d| d.without_pension_fund = event_target_checked(&ev)) />
                {WITHOUT_PENSION_FUND_LABEL}
            </label>
            <span class="field__hint">{WITHOUT_PENSION_FUND_INFO}</span>
        </div>
    }
}

fn step_emergency_fund(draft: RwSignal<Draft>) -> impl IntoView {
    savings_fields(
        draft,
        |d| Some(&mut d.emergency_fund),
        "Zins pro Jahr",
        SavingsHints {
            monthly_contribution: Some("Falls du den Notgroschen noch aufbaust. Sonst 0.".into()),
            expected_return: Some("Den aktuellen Zins deines Sparkontos findest du im E-Banking."),
            ..SavingsHints::default()
        },
    )
}

fn step_pillar3a(draft: RwSignal<Draft>) -> impl IntoView {
    let has = move || draft.with(|d| d.has_pillar3a);
    let year = today().year;
    // The income was asked in an earlier step.
    let (without_fund, max) = draft.with_untracked(|d| {
        let income = amount(d.monthly_net_salary).unwrap_or(0.0) * d.salary_payments_per_year;
        (d.without_pension_fund, limits_of(year).pillar3a_max_for(d.without_pension_fund, income))
    });
    let who = if without_fund { "Ohne Pensionskasse" } else { "Mit Pensionskasse" };
    view! {
        {choice("Säule 3a vorhanden?", [(true, "Ja, habe ich"), (false, "Nein")], has,
            move |value| draft.update(|d| d.has_pillar3a = Some(value)))}
        <Show when=move || has() == Some(true)>
            {savings_fields(draft, |d| Some(&mut d.pillar3a), "Erwartete Rendite p.a.", SavingsHints {
                balance: Some("Zusammen über alle deine 3a-Konten und -Depots."),
                monthly_contribution: Some(format!("{who} höchstens {} pro Jahr ({year}), also rund {} pro Monat.",
                    format_amount(max), format_amount((max / 12.0).round())).into()),
                expected_return: Some("Ein 3a-Konto bringt meist nur einen tiefen Zins, eine Wertschriftenlösung je nach Aktienanteil mehr – mit Schwankungen."),
            })}
            {move || draft.with(|d| {
                if d.is_retired() {
                    return None;
                }
                let yearly = d.pillar3a.monthly_contribution.filter(|v| v.is_finite())? * 12.0;
                (yearly > max + 0.5).then(|| view! {
                    <p class="wizard-note wizard-note--warning" role="status">
                        "Das wären " {format_amount(yearly)} " pro Jahr. In die Säule 3a darfst du höchstens "
                        {format_amount(max)} " einzahlen; spar den Rest besser im nächsten Schritt als freie Anlage."
                    </p>
                })
            })}
        </Show>
        <Show when=move || has() == Some(false)>
            <p class="wizard-note">"Kein Problem – du kannst eine Säule 3a später jederzeit unter «Eingaben» ergänzen."</p>
        </Show>
    }
}

fn find_investment(d: &mut Draft, key: u32) -> Option<&mut InvestmentDraft> {
    d.investments.iter_mut().find(|i| i.key == key)
}

fn step_investments(draft: RwSignal<Draft>) -> impl IntoView {
    let add = move |_| {
        draft.update(|d| {
            d.investments.push(InvestmentDraft {
                key: d.next_key,
                name: String::new(),
                savings: SavingsDraft::default(),
            });
            d.next_key += 1;
        })
    };
    view! {
        <For
            each=move || draft.with(|d| d.investments.iter().map(|i| i.key).collect::<Vec<_>>())
            key=|key| *key
            children=move |key| {
                view! {
                    <fieldset class="wizard-investment">
                        <label class="field">
                            <span class="field__label">"Name"</span>
                            <input placeholder="z. B. ETF" maxlength="100"
                                prop:value=move || draft.with(|d| d.investments.iter().find(|i| i.key == key).map(|i| i.name.clone()).unwrap_or_default())
                                on:input=move |ev| {
                                    let name = event_target_value(&ev);
                                    draft.update(|d| if let Some(i) = find_investment(d, key) { i.name = name });
                                } />
                        </label>
                        {savings_fields(draft, move |d| find_investment(d, key).map(|i| &mut i.savings), "Erwartete Rendite p.a.",
                            SavingsHints { expected_return: Some(RETURN_HINT), ..SavingsHints::default() })}
                        <button type="button" class="button button--ghost"
                            on:click=move |_| draft.update(|d| d.investments.retain(|i| i.key != key))>
                            "Entfernen"
                        </button>
                    </fieldset>
                }
            }
        />
        <button type="button" class="button" on:click=add>
            {move || if draft.with(|d| d.investments.is_empty()) { "+ Anlage hinzufügen" } else { "+ Weitere Anlage hinzufügen" }}
        </button>
    }
}

fn step_assumptions(draft: RwSignal<Draft>) -> impl IntoView {
    type Field = fn(&mut Draft) -> &mut Option<f64>;
    type Estimate = fn(&Draft, f64) -> f64;
    let pension_field = move |label: &'static str, hint: &'static str, select: Field, estimate: Estimate| {
        let placeholder = Signal::derive(move || {
            draft.with(|d| {
                let salary = d.monthly_net_salary.filter(|v| v.is_finite()).unwrap_or(0.0);
                let estimate = estimate(d, salary) * career_share(d.career_gaps);
                format!("Schätzung {}", format_amount(estimate))
            })
        });
        view! {
            <NumberField label unit="CHF" optional=true hint placeholder
                value=Signal::derive(move || draft.with(|d| *select(&mut d.clone())))
                on_change=move |v| draft.update(|d| *select(d) = v) />
        }
    };
    let field = move |label: &'static str, hint: &'static str, select: Field| {
        view! {
            <NumberField label percent=true hint
                value=Signal::derive(move || draft.with(|d| *select(&mut d.clone())))
                on_change=move |v| draft.update(|d| *select(d) = v) />
        }
    };
    view! {
        <div class="wizard-fields">
            {retirement_age_field(draft)}
            {field("Entnahmerate im Alter", "So viel Prozent deines Vermögens entnimmst du im Alter pro Jahr. 4 % ist eine verbreitete Faustregel.", |d| &mut d.withdrawal_rate)}
            {field("Inflation", "Damit rechne ich alle Beträge in die Kaufkraft von heute um.", |d| &mut d.inflation)}
            {field("Nötige Rente (vom Lohn)", "Wie viel deines heutigen Lohns du im Alter zum Leben brauchst. Oft rechnet man mit 70–80 %.", |d| &mut d.target_replacement_rate)}
            {pension_field("AHV-Rente pro Monat",
                "Kennst du sie nicht, lass das Feld leer: Ich schätze sie aus deinem Lohn. Genau erfährst du sie mit einer Rentenvorausberechnung deiner Ausgleichskasse. Die 13. AHV-Rente rechne ich dazu.",
                |d| &mut d.ahv_monthly, |d, salary| ahv_pension_for_net_salary(salary, d.salary_payments_per_year, today().year))}
            {pension_field("Rente der Pensionskasse pro Monat",
                "Steht auf deinem PK-Ausweis als voraussichtliche Altersrente (pro Jahr, also durch 12 teilen). Leer lassen: Ich rechne mit 25 % deines heutigen Lohns. Beides gilt in Franken des Pensionierungsjahres; ich rechne es mit der Inflation in die Kaufkraft von heute um.",
                |d| &mut d.pension_fund_monthly,
                |d, salary| if d.without_pension_fund { 0.0 } else { pension_fund_for_net_salary(salary, d.salary_payments_per_year) })}
        </div>
        <Show when=move || draft.with(|d| d.ahv_monthly.is_none() || d.pension_fund_monthly.is_none())>
            <div class="setting">
                <label class="checkbox">
                    <input type="checkbox" prop:checked=move || draft.with(|d| d.career_gaps)
                        on:change=move |ev| draft.update(|d| d.career_gaps = event_target_checked(&ev)) />
                    {CAREER_GAPS_LABEL}
                </label>
                <span class="field__hint">{CAREER_GAPS_HINT}</span>
            </div>
        </Show>
    }
}

fn verdict(plan: &FinancialPlan) -> impl IntoView {
    let summary = evaluate_plan(plan, today()).summary;
    let pension = summary.pension;
    let wealth = summary.wealth;
    let a = &plan.assumptions;
    let difference = pension.surplus_monthly.abs();
    let closed = pension.gap_closed;
    view! {
        <div class=if closed { "verdict verdict--good" } else { "verdict verdict--gap" } role="status">
            <p class="verdict__headline">
                <StatusIcon passed=closed />
                {if closed { "Deine Vorsorgelücke ist geschlossen" } else { "Es bleibt eine Vorsorgelücke" }}
            </p>
            <p>
                "Ab " {a.retirement_year()} " hast du voraussichtlich " <strong>{format_chf(pension.total_monthly)} " pro Monat"</strong> ": "
                {format_chf(pension.own_monthly)} " aus deinem Vermögen und " {format_chf(pension.state_monthly)}
                " aus AHV und Pensionskasse" {pension.pensions.any_estimated().then_some(" (teils geschätzt)")}
                ". Du brauchst etwa " {format_chf(pension.required_monthly)} " ("
                {format_percent(a.target_replacement_rate)} " deines heutigen Lohns)."
            </p>
            {if closed {
                view! { <p>"Das sind rund " <strong>{format_chf(difference)} " pro Monat mehr"</strong> " als nötig."</p> }.into_any()
            } else {
                view! {
                    <p>
                        "Es fehlen dir rund " <strong>{format_chf(difference)} " pro Monat"</strong>
                        ". Um das zu decken, bräuchtest du bei der Pensionierung zusätzlich etwa "
                        <strong>{format_chf(pension.missing_capital_real)}</strong>
                        " Vermögen (in heutiger Kaufkraft) – zum Beispiel durch eine höhere Sparrate, eine spätere Pensionierung "
                        "oder eine andere Anlagestrategie."
                    </p>
                }.into_any()
            }}
            <p class="muted">
                "Vermögen bei Pensionierung: " {format_chf(wealth.at_retirement_real)} " in heutiger Kaufkraft ("
                {format_chf(wealth.at_retirement_nominal)} " nominal)."
            </p>
        </div>
    }
}

fn plan_summary(plan: &FinancialPlan) -> impl IntoView {
    let evaluation = evaluate_plan(plan, today());
    let summary = evaluation.summary;
    let a = &plan.assumptions;
    let retired = a.is_retired();
    let assets = if plan.assets.is_empty() {
        view! { <p class="muted">"Keine Anlagen erfasst."</p> }.into_any()
    } else {
        view! {
            <ul class="wizard-assets">
                {plan.assets.iter().map(|x| view! {
                    <li>
                        <strong>{x.name.clone()}</strong> ": " {format_chf(x.balance)} ", "
                        {(!retired).then(|| format!("{} / Monat, ", format_chf(x.monthly_contribution)))}
                        {format_percent(x.expected_return)} " p.a."
                    </li>
                }).collect_view()}
            </ul>
        }
        .into_any()
    };
    let result = match evaluation.drawdown {
        Some(drawdown) => view! { <DrawdownStatus drawdown wealth=summary.wealth.current /> }.into_any(),
        None => verdict(plan).into_any(),
    };
    let wealth = ("Vermögen heute", format_chf(summary.wealth.current));
    let facts = if retired {
        let chf = |value: Option<f64>| format_chf(value.unwrap_or(0.0));
        vec![
            ("Bedarf / Monat", chf(a.monthly_need)),
            ("AHV-Rente / Monat", chf(a.ahv_monthly)),
            ("PK-Rente / Monat", chf(a.pension_fund_monthly)),
            wealth,
        ]
    } else {
        let savings = &summary.savings;
        vec![
            ("Pensionierung", a.retirement_year().to_string()),
            ("Nettolohn / Monat", format_chf(a.monthly_net_salary)),
            wealth,
            ("Sparrate / Monat", format!("{} ({})", format_chf(savings.monthly), format_percent(savings.rate))),
        ]
    };
    view! {
        {result}
        <h3>"Deine Angaben"</h3>
        <dl class="facts">
            {facts.into_iter().map(|(label, value)| view! { <div><dt>{label}</dt><dd>{value}</dd></div> }).collect_view()}
        </dl>
        {assets}
        <p class="muted">
            "Alle Beträge in heutigen Franken. Das ist eine vereinfachte Modellrechnung auf Basis deiner Annahmen – keine "
            "Finanzberatung."
        </p>
    }
}

#[component]
pub fn NewClientWizard(
    initial_name: String,
    #[prop(into)] on_cancel: Callback<()>,
    #[prop(into)] on_finish: Callback<(String, FinancialPlan)>,
) -> impl IntoView {
    let current_year = today().year;
    let draft = RwSignal::new(Draft::new(initial_name));
    let step = RwSignal::new(0usize);
    let is_summary = move || step.get() == STEP_COUNT;
    let current_blocker = move || {
        draft.with(|d| {
            blocker(step.get(), d, current_year)
                .or_else(|| d.name.trim().is_empty().then_some("Bitte gib einen Namen ein."))
        })
    };
    let validation = Memo::new(move |_| {
        if !is_summary() {
            return None;
        }
        draft.with(|d| to_plan(d, current_year)).map(|plan| validate_plan(&plan))
    });
    let finish = move |_| {
        if let Some(Ok(plan)) = validation.get_untracked() {
            on_finish.run((draft.with_untracked(|d| d.name.trim().to_owned()), plan));
        }
    };

    // The body only changes with the step; fields inside react to the draft on their own.
    let retired = Memo::new(move |_| draft.with(Draft::is_retired));
    let body = move || {
        match step.get() {
        0 => step_person(draft, current_year).into_any(),
        1 if retired.get_untracked() => step_need(draft).into_any(),
        1 => step_income(draft).into_any(),
        2 => step_emergency_fund(draft).into_any(),
        3 => step_pillar3a(draft).into_any(),
        4 => step_investments(draft).into_any(),
        5 if retired.get_untracked() => step_retired_assumptions(draft).into_any(),
        5 => step_assumptions(draft).into_any(),
        _ => (move || match validation.get() {
            Some(Ok(plan)) => plan_summary(&plan).into_any(),
            Some(Err(issues)) => view! {
                <p class="banner banner--error">"Der Plan ist noch nicht gültig: " {issues.first().map(|i| i.message.clone())}</p>
            }
            .into_any(),
            None => ().into_any(),
        })
        .into_any(),
    }
    };

    view! {
        <main class="app wizard">
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| on_cancel.run(())>"← Abbrechen"</button>
                    <h1>"Neuer Finanzplan"</h1>
                </div>
            </header>
            <section class="card wizard-card">
                <p class="wizard-progress">"Schritt " {move || step.get() + 1} " von " {STEP_COUNT + 1}</p>
                <div class="wizard-progress-bar" aria-hidden="true">
                    <span style:width=move || format!("{}%", (step.get() + 1) as f64 / (STEP_COUNT + 1) as f64 * 100.0)></span>
                </div>
                <h2>{move || draft.with(|d| title(step.get(), d))}</h2>
                <p class="wizard-intro">{move || intro(step.get(), retired.get())}</p>
                {body}
                <div class="wizard-nav">
                    <button type="button" class="button button--ghost" disabled=move || step.get() == 0
                        on:click=move |_| step.update(|s| *s -= 1)>
                        "Zurück"
                    </button>
                    {move || (!is_summary()).then(current_blocker).flatten().map(|b| view! { <span class="muted wizard-hint">{b}</span> })}
                    {move || if is_summary() {
                        view! {
                            <button type="button" class="button button--primary"
                                disabled=move || !matches!(validation.get(), Some(Ok(_))) on:click=finish>
                                "Plan erstellen"
                            </button>
                        }.into_any()
                    } else {
                        view! {
                            <button type="button" class="button button--primary" disabled=move || current_blocker().is_some()
                                on:click=move |_| step.update(|s| *s += 1)>
                                "Weiter"
                            </button>
                        }.into_any()
                    }}
                </div>
            </section>
        </main>
    }
}
