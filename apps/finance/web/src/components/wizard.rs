//! Guided setup of a new client: one topic per step, with sensible defaults.
//! Answers are kept as a draft (fields may still be empty) and turned into a
//! validated plan at the end.

use finanzapp_core::shown_name;
use spaces_core::lang::tr;
use spaces_core::trf;
use std::borrow::Cow;

use finanzapp_core::yearly_limits::limits_of;
use finanzapp_core::{
    AssetCategory, DEFAULT_INFLATION, DEFAULT_RETIREMENT_AGE, DEFAULT_TARGET_REPLACEMENT_RATE, DEFAULT_WITHDRAWAL_RATE,
    FinancialPlan, InvestmentAnswer, RetiredAnswers, Risk, SavingsAnswer, WizardAnswers, estimate_risk, evaluate_plan,
    need_monthly, plan_from_wizard, retired_plan_from_wizard, retirement_year_of, validate_plan,
};
use leptos::prelude::*;

use super::asset_picker::{AssetPicker, PickerTab};
use super::number_field::NumberField;
use super::overview::StatusIcon;
use super::plan_form::{without_pension_fund_info, without_pension_fund_label};
use super::retirement::DrawdownStatus;
use super::risk_field::RiskField;
use crate::browser::{format_amount, format_chf, format_percent, today};
use finanzapp_core::market::Pick;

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
    /// None: estimated.
    risk: Option<Risk>,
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
    /// The chosen plan of a provider, if any.
    pillar3a_plan: Option<Pick>,
    investments: Vec<InvestmentDraft>,
    next_key: u32,
    withdrawal_rate: Option<f64>,
    inflation: Option<f64>,
    /// None: estimated from the salary.
    ahv_monthly: Option<f64>,
    /// Only in retirement before 65.
    ahv_starts_later: bool,
    pension_fund_monthly: Option<f64>,
    without_pension_fund: bool,
    target_replacement_rate: Option<f64>,
    /// Only in retirement.
    monthly_withdrawal: Option<f64>,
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
            pillar3a_plan: None,
            investments: Vec::new(),
            next_key: 1,
            withdrawal_rate: Some(DEFAULT_WITHDRAWAL_RATE),
            inflation: Some(DEFAULT_INFLATION),
            ahv_monthly: None,
            ahv_starts_later: false,
            pension_fund_monthly: None,
            without_pension_fund: false,
            target_replacement_rate: Some(DEFAULT_TARGET_REPLACEMENT_RATE),
            monthly_withdrawal: None,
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
    Some(InvestmentAnswer { name: i.name.clone(), savings: savings(&i.savings, retired)?, risk: i.risk })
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

fn to_retired_answers(d: &Draft) -> Option<RetiredAnswers> {
    Some(RetiredAnswers {
        birth_year: d.birth_year? as i32,
        monthly_withdrawal: amount(d.monthly_withdrawal)?,
        ahv_monthly: amount(d.ahv_monthly)?,
        ahv_starts_later: d.ahv_starts_later,
        pension_fund_monthly: amount(d.pension_fund_monthly)?,
        emergency_fund: savings(&d.emergency_fund, true)?,
        pillar3a: pillar3a(d)?,
        investments: investments(d)?,
        inflation: rate(d.inflation)?,
    })
}

/// The plan from the answers; None while some are missing.
fn to_plan(d: &Draft, current_year: i32) -> Option<FinancialPlan> {
    let mut plan = if d.is_retired() {
        retired_plan_from_wizard(&to_retired_answers(d)?, current_year)
    } else {
        plan_from_wizard(&to_answers(d)?, current_year)
    };
    if let Some(pick) = &d.pillar3a_plan {
        plan.assets.iter_mut().filter(|a| a.category == AssetCategory::Pillar3a).for_each(|a| pick.apply(a));
    }
    Some(plan)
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
        without_pension_fund: d.without_pension_fund,
        target_replacement_rate: amount(d.target_replacement_rate)?,
    })
}

/// The steps with questions; the summary follows. The general assumptions start with the
/// usual values and are changed later under «Annahmen».
const STEP_COUNT: usize = 5;

fn age_blocker(d: &Draft, current_year: i32) -> Option<&'static str> {
    if d.retirement_age.filter(|a| a.fract() == 0.0 && (40.0..=80.0).contains(a)).is_none() {
        return Some(tr(
            "Bitte gib ein Pensionsalter zwischen 40 und 80 ein.",
            "Please enter a retirement age between 40 and 80.",
        ));
    }
    let (birth, age) = d.years()?;
    (retirement_year_of(birth, age) <= current_year)
        .then_some(tr("Die Pensionierung muss in der Zukunft liegen.", "Retirement must be in the future."))
}

/// Why the step cannot be finished yet, or None if it can.
fn blocker(step: usize, d: &Draft, current_year: i32) -> Option<&'static str> {
    match step {
        0 => {
            if d.retired.is_none() {
                return Some(tr(
                    "Bitte wähle, ob du noch arbeitest oder schon pensioniert bist.",
                    "Please choose whether you are still working or already retired.",
                ));
            }
            let birth = d.birth_year.filter(|y| y.fract() == 0.0 && *y >= 1900.0 && *y <= f64::from(current_year));
            if birth.is_none() {
                return Some(tr("Bitte gib dein Geburtsjahr ein.", "Please enter your year of birth."));
            }
            if d.is_retired() {
                return None;
            }
            age_blocker(d, current_year)
        }
        1 if d.is_retired() => match (d.ahv_monthly, d.pension_fund_monthly, d.monthly_withdrawal) {
            (None, _, _) | (_, None, _) => {
                Some(tr("Bitte gib beide Renten ein – 0 ist erlaubt.", "Please enter both pensions – 0 is allowed."))
            }
            (_, _, None) => Some(tr(
                "Bitte gib ein, wie viel du aus dem Vermögen nimmst – 0 ist erlaubt.",
                "Please enter how much you take from your wealth – 0 is allowed.",
            )),
            (ahv, pension_fund, withdrawal) => {
                [ahv, pension_fund, withdrawal].into_iter().any(|v| amount(v).is_none()).then_some(tr(
                    "Bitte gib die Beträge als Zahl ein, z. B. 4500 oder 4'500.",
                    "Please enter the amounts as a number, e.g. 4500 or 4'500.",
                ))
            }
        },
        1 => match d.monthly_net_salary {
            None => Some(tr("Bitte gib deinen Nettolohn pro Monat ein.", "Please enter your net salary per month.")),
            Some(v) if v.is_nan() => Some(tr(
                "Bitte gib den Nettolohn als Zahl ein, z. B. 6500 oder 6'500.",
                "Please enter the net salary as a number, e.g. 6500 or 6'500.",
            )),
            value => amount(value)
                .is_none()
                .then_some(tr("Der Nettolohn darf nicht negativ sein.", "The net salary must not be negative.")),
        },
        2 => savings(&d.emergency_fund, d.is_retired())
            .is_none()
            .then_some(tr("Bitte fülle alle Felder aus – 0 ist erlaubt.", "Please fill in all fields – 0 is allowed.")),
        3 if d.has_pillar3a.is_none() => {
            Some(tr("Bitte wähle, ob du eine Säule 3a hast.", "Please choose whether you have a pillar 3a."))
        }
        3 => pillar3a(d).is_none().then_some(tr("Bitte fülle alle Felder aus.", "Please fill in all fields.")),
        4 => investments(d).is_none().then_some(tr(
            "Bitte fülle bei jeder Anlage alle Felder aus oder entferne sie.",
            "Please fill in all fields of every investment, or remove it.",
        )),
        _ => None,
    }
}

fn title(step: usize, d: &Draft) -> String {
    match step {
        0 if d.first_name().is_empty() => tr("Hallo!", "Hello!").to_owned(),
        0 => trf!("Hallo {}!", "Hello {}!", d.first_name()),
        1 if d.is_retired() => tr("Wovon lebst du?", "What do you live on?").to_owned(),
        1 => tr("Wie viel verdienst du?", "How much do you earn?").to_owned(),
        2 => tr("Hast du einen Notgroschen?", "Do you have an emergency fund?").to_owned(),
        3 if d.is_retired() => tr("Hast du noch eine Säule 3a?", "Do you still have a pillar 3a?").to_owned(),
        3 => tr("Zahlst du in die Säule 3a ein?", "Do you pay into the pillar 3a?").to_owned(),
        4 => tr("Was hast du sonst noch angelegt?", "What else have you invested?").to_owned(),
        _ => tr("Dein Plan auf einen Blick", "Your plan at a glance").to_owned(),
    }
}

fn intro(step: usize, retired: bool) -> &'static str {
    match step {
        0 => tr(
            "Ich frage dich jetzt Schritt für Schritt alles ab, was es für deinen Plan braucht – das dauert etwa fünf \
              Minuten. Am Schluss siehst du, ob dein Geld im Alter reicht. Zuerst: Arbeitest du noch, oder bist du schon \
              pensioniert?",
            "I will now ask you step by step for everything your plan needs – it takes about five minutes. At the end you see whether your money is enough for old age. First: are you still working, or already retired?",
        ),
        1 if retired => tr(
            "AHV und Pensionskasse, dazu das, was du aus deinem Vermögen nimmst: Zusammen ist das dein Geld für den Monat. Am \
              Schluss siehst du, ob dein Vermögen dabei wächst, gleich bleibt oder schrumpft.",
            "AHV (state pension) and pension fund, plus what you take from your wealth: together this is your money for the month. At the end you see whether your wealth grows, stays the same or shrinks.",
        ),
        3 if retired => tr(
            "Säule-3a-Guthaben, die du noch nicht bezogen hast. Was schon ausbezahlt ist, gehört zu deinen übrigen Anlagen.",
            "Pillar 3a money you have not drawn yet. What has already been paid out belongs to your other investments.",
        ),
        4 if retired => tr(
            "Hier kommt dein übriges Vermögen hin, zum Beispiel ETFs, Aktien, Fonds oder das ausbezahlte Geld aus der \
              Pensionskasse. Für jede Anlage brauche ich den aktuellen Wert und welche Rendite du erwartest. Hast du nichts \
              weiter, geh einfach auf «Weiter».",
            "This is the place for the rest of your wealth, for example ETFs, stocks, funds or the money paid out by the pension fund. For each investment I need the current value and the return you expect. If you have nothing else, just tap “Next”.",
        ),
        1 => tr(
            "Dein Nettolohn ist die Grundlage für vieles: Daraus berechne ich deine Sparquote, schätze deine Renten aus AHV \
              und Pensionskasse und wie viel du im Alter zum Leben brauchst.",
            "Your net salary is the basis for many things: from it I calculate your savings rate and estimate your pensions from AHV (state pension) and pension fund and how much you need to live on in old age.",
        ),
        2 => tr(
            "Ein Notgroschen ist deine Reserve für Unvorhergesehenes, etwa eine Reparatur oder eine Lücke im Einkommen. Viele \
              halten dafür einige Monatsausgaben auf einem Sparkonto bereit. Er zählt nicht als investiertes Vermögen. Hast du \
              keinen, lass einfach überall 0 stehen.",
            "An emergency fund is your reserve for the unexpected, such as a repair or a gap in your income. Many people keep a few months of expenses in a savings account for it. It does not count as invested wealth. If you have none, just leave 0 everywhere.",
        ),
        3 => tr(
            "Die Säule 3a ist die private Vorsorge mit Steuervorteil: Einzahlungen kannst du vom steuerbaren Einkommen \
              abziehen, dafür ist das Geld bis kurz vor der Pensionierung gebunden.",
            "The pillar 3a is the private pension with a tax advantage: you can deduct what you pay in from your taxable income; in return the money is locked in until shortly before retirement.",
        ),
        4 => tr(
            "Hier kommen deine frei verfügbaren Anlagen hin, zum Beispiel ETFs, Aktien, Fonds oder Krypto. Für jede Anlage \
              brauche ich den aktuellen Wert, wie viel du monatlich dazukaufst und welche Rendite du erwartest. Hast du nichts \
              weiter, geh einfach auf «Weiter».",
            "This is the place for investments you can use freely, for example ETFs, stocks, funds or crypto. For each investment I need the current value, how much you add per month and the return you expect. If you have nothing else, just tap “Next”.",
        ),
        _ => tr(
            "Das ist das Ergebnis aus deinen Angaben. Mit «Plan erstellen» übernimmst du alles; danach kannst du jede Zahl \
              unter «Plan» anpassen und den Plan als Datei speichern.",
            "This is the result of what you entered. “Create plan” takes everything over; afterwards you can change every number under “Plan” and save the plan as a file.",
        ),
    }
}

fn return_hint() -> &'static str {
    tr(
        "Dein Base Case: was du im Durchschnitt realistisch erwartest. Höhere Renditen gehen meist mit stärkeren Schwankungen einher. Kosten kannst du später unter «Plan» eintragen.",
        "Your base case: what you realistically expect on average. Higher returns usually come with stronger ups and downs. You can enter costs later under “Plan”.",
    )
}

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
            <NumberField label=tr("Stand heute", "Balance today") unit="CHF" hint=hints.balance.unwrap_or_default()
                value=read(|s| s.balance) on_change=write(|s, v| s.balance = v) />
            {move || saves.get().then(|| view! {
                <NumberField label=tr("Sparen pro Monat", "Savings per month") unit="CHF" hint=hints.monthly_contribution.clone().unwrap_or_default()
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

fn step_living(draft: RwSignal<Draft>) -> impl IntoView {
    let before_ahv = Memo::new(move |_| {
        draft.with(|d| d.birth_year.is_some_and(|y| y as i32 + DEFAULT_RETIREMENT_AGE > today().year))
    });
    view! {
        <div class="wizard-fields">
            {draft_field(draft, tr("AHV-Rente pro Monat", "AHV pension per month"), "CHF",
                tr("Der Betrag, den du jeden Monat bekommst. Die 13. AHV-Rente rechne ich dazu. Bekommst du keine, trag 0 ein.", "The amount you get every month. I add the 13th AHV pension. If you do not get one, enter 0."),
                |d| &mut d.ahv_monthly)}
            <Show when=move || before_ahv.get()>
                <div class="setting">
                    <label class="checkbox">
                        <input type="checkbox" prop:checked=move || draft.with(|d| d.ahv_starts_later)
                            on:change=move |ev| draft.update(|d| d.ahv_starts_later = event_target_checked(&ev)) />
                        {tr("Die AHV kommt erst mit 65", "The AHV only starts at 65")}
                    </label>
                    <span class="field__hint">{tr("Dann trag oben die Rente ein, die du mit 65 erwartest.", "Then enter above the pension you expect at 65.")}</span>
                </div>
            </Show>
            {draft_field(draft, tr("Rente der Pensionskasse pro Monat", "Pension from the pension fund per month"), "CHF",
                tr("Hast du dir das Geld auszahlen lassen, trag 0 ein und erfasse es später als Anlage.", "If you had the money paid out, enter 0 and add it later as an investment."),
                |d| &mut d.pension_fund_monthly)}
            {draft_field(draft, tr("Entnahme aus dem Vermögen pro Monat", "Withdrawal from wealth per month"), "CHF",
                tr("Was du zusätzlich zu den Renten zum Leben brauchst, mit Steuern und Krankenkasse. Nimmst du nichts, trag 0 ein.", "What you need to live on in addition to the pensions, including taxes and health insurance. If you take nothing, enter 0."),
                |d| &mut d.monthly_withdrawal)}
        </div>
    }
}

fn retirement_age_field(draft: RwSignal<Draft>) -> impl IntoView {
    view! {
        <NumberField label=tr("Pensionsalter", "Retirement age") unit=tr("Jahre", "years") optional=true value=Signal::derive(move || draft.with(|d| d.retirement_age))
            on_change=move |v| draft.update(|d| d.retirement_age = v)
            hint=tr("Das ordentliche Rentenalter in der Schweiz ist 65. Gehst du früher, bleibt weniger Zeit zum Sparen und du lebst länger von deinem Vermögen.", "The normal retirement age in Switzerland is 65. If you retire earlier, you have less time to save and live on your wealth for longer.") />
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
                {tr("Du gehst im Jahr ", "You retire in ")} <strong>{retirement_year}</strong> {tr(" in Pension – bis dahin sind es noch ", " – that leaves ")}
                <strong>{retirement_year - current_year} {tr(" Jahre", " years")}</strong> {tr(", in denen dein Vermögen wachsen kann. Das Pensionsalter kannst du später unter den Annahmen ändern.", " for your wealth to grow. You can change the retirement age later under the assumptions.")}
            </p>
        })
    };
    view! {
        <label class="field">
            <span class="field__label">{tr("Name", "Name")}</span>
            <input prop:value=move || draft.with(|d| d.name.clone()) maxlength="100"
                on:input=move |ev| { let name = event_target_value(&ev); draft.update(|d| d.name = name); } />
            <span class="field__hint">{tr("So heisst später auch die Datei mit deinem Plan.", "The file with your plan will have this name, too.")}</span>
        </label>
        {choice(tr("Arbeitest du noch?", "Are you still working?"), [(false, tr("Ich arbeite", "I am working")), (true, tr("Ich bin pensioniert", "I am retired"))], retired,
            move |value| draft.update(|d| d.retired = Some(value)))}
        <div class="wizard-fields">
            <NumberField label=tr("Geburtsjahr", "Year of birth") optional=true value=Signal::derive(move || draft.with(|d| d.birth_year))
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
            <NumberField label=tr("Nettolohn pro Monat", "Net salary per month") unit="CHF" optional=true
                value=Signal::derive(move || draft.with(|d| d.monthly_net_salary))
                on_change=move |v| draft.update(|d| d.monthly_net_salary = v)
                hint=tr("Der Betrag, der jeden Monat auf deinem Konto landet – nach Abzug von AHV, Pensionskasse usw.", "The amount that arrives in your account every month – after AHV, pension fund and so on.") />
            <label class="field">
                <span class="field__label">{tr("Monatslöhne pro Jahr", "Monthly salaries per year")}</span>
                <select on:change=move |ev| {
                    if let Ok(n) = event_target_value(&ev).parse::<f64>() { draft.update(|d| d.salary_payments_per_year = n); }
                }>
                    {[(12.0, "12"), (13.0, tr("13 (mit 13. Monatslohn)", "13 (with 13th salary)")), (14.0, "14")].into_iter().map(|(n, label)| view! {
                        <option value=n.to_string() prop:selected=move || draft.with(|d| d.salary_payments_per_year == n)>{label}</option>
                    }).collect_view()}
                </select>
                <span class="field__hint">{tr("Bekommst du einen 13. Monatslohn, wähle 13.", "If you get a 13th monthly salary, choose 13.")}</span>
            </label>
        </div>
        <div class="setting">
            <label class="checkbox">
                <input type="checkbox" prop:checked=move || draft.with(|d| d.without_pension_fund)
                    on:change=move |ev| draft.update(|d| d.without_pension_fund = event_target_checked(&ev)) />
                {without_pension_fund_label()}
            </label>
            <span class="field__hint">{without_pension_fund_info()}</span>
        </div>
    }
}

fn step_emergency_fund(draft: RwSignal<Draft>) -> impl IntoView {
    savings_fields(
        draft,
        |d| Some(&mut d.emergency_fund),
        tr("Zins pro Jahr", "Interest per year"),
        SavingsHints {
            monthly_contribution: Some(
                tr(
                    "Falls du den Notgroschen noch aufbaust. Sonst 0.",
                    "If you are still building up the emergency fund. Otherwise 0.",
                )
                .into(),
            ),
            expected_return: Some(tr(
                "Den aktuellen Zins deines Sparkontos findest du im E-Banking.",
                "You find the current interest of your savings account in your e-banking.",
            )),
            ..SavingsHints::default()
        },
    )
}

fn step_pillar3a(draft: RwSignal<Draft>) -> impl IntoView {
    let has = move || draft.with(|d| d.has_pillar3a);
    let choosing = RwSignal::new(false);
    let year = today().year;
    // The income was asked in an earlier step.
    let (without_fund, max) = draft.with_untracked(|d| {
        let income = amount(d.monthly_net_salary).unwrap_or(0.0) * d.salary_payments_per_year;
        (d.without_pension_fund, limits_of(year).pillar3a_max_for(d.without_pension_fund, income))
    });
    let who = if without_fund {
        tr("Ohne Pensionskasse", "Without a pension fund")
    } else {
        tr("Mit Pensionskasse", "With a pension fund")
    };
    view! {
        {choice(tr("Säule 3a vorhanden?", "Do you have a pillar 3a?"), [(true, tr("Ja, habe ich", "Yes, I do")), (false, tr("Nein", "No"))], has,
            move |value| draft.update(|d| d.has_pillar3a = Some(value)))}
        <Show when=move || has() == Some(true)>
            <div class="asset-row__list">
                <button type="button" class="button" on:click=move |_| choosing.set(true)>
                    {move || draft.with(|d| d.pillar3a_plan.as_ref().map(|p| p.name.clone()))
                        .unwrap_or_else(|| tr("Anbieter und Plan wählen …", "Choose provider and plan …").to_owned())}
                </button>
                <span class="field__hint">{tr("Freiwillig. Die Kosten sind dann schon eingetragen. Mehrere Pläne ergänzt du später unter «Plan».", "Optional. The costs are then filled in already. You add further plans later under “Plan”.")}</span>
            </div>
            <Show when=move || choosing.get()>
                <AssetPicker tabs=&[PickerTab::Pillar3a] on_close=move |()| choosing.set(false)
                    on_pick=move |pick: Pick| draft.update(|d| {
                        d.pillar3a.expected_return = d.pillar3a.expected_return.or(Some(pick.suggested_return));
                        d.pillar3a_plan = Some(pick);
                    }) />
            </Show>
            {savings_fields(draft, |d| Some(&mut d.pillar3a), tr("Erwartete Rendite p.a.", "Expected return per year"), SavingsHints {
                balance: Some(tr("Zusammen über alle deine 3a-Konten und -Depots.", "All your 3a accounts and securities accounts together.")),
                monthly_contribution: Some(trf!("{who} höchstens {} pro Jahr ({year}), also rund {} pro Monat.", "{who} at most {} per year ({year}), so about {} per month.",
                    format_amount(max), format_amount((max / 12.0).round())).into()),
                expected_return: Some(tr("Ein 3a-Konto bringt meist nur einen tiefen Zins, eine Wertschriftenlösung je nach Aktienanteil mehr – mit Schwankungen.", "A 3a account usually only brings low interest, a solution with securities more, depending on the share of stocks – with ups and downs.")),
            })}
            {move || draft.with(|d| {
                if d.is_retired() {
                    return None;
                }
                let yearly = d.pillar3a.monthly_contribution.filter(|v| v.is_finite())? * 12.0;
                (yearly > max + 0.5).then(|| view! {
                    <p class="wizard-note wizard-note--warning" role="status">
                        {tr("Das wären ", "That would be ")} {format_amount(yearly)} {tr(" pro Jahr. In die Säule 3a darfst du höchstens ", " per year. You may pay at most ")}
                        {format_amount(max)} {tr(" einzahlen; spar den Rest besser im nächsten Schritt als freie Anlage.", " into the pillar 3a; it is better to save the rest as a free investment in the next step.")}
                    </p>
                })
            })}
        </Show>
        <Show when=move || has() == Some(false)>
            <p class="wizard-note">{tr("Kein Problem – du kannst eine Säule 3a später jederzeit unter «Plan» ergänzen.", "No problem – you can add a pillar 3a under “Plan” at any time later.")}</p>
        </Show>
    }
}

fn find_investment(d: &mut Draft, key: u32) -> Option<&mut InvestmentDraft> {
    d.investments.iter_mut().find(|i| i.key == key)
}

fn step_investments(draft: RwSignal<Draft>) -> impl IntoView {
    let choosing = RwSignal::new(false);
    let add = move |pick: Pick| {
        draft.update(|d| {
            d.investments.push(InvestmentDraft {
                key: d.next_key,
                name: pick.name,
                savings: SavingsDraft { expected_return: Some(pick.suggested_return), ..SavingsDraft::default() },
                risk: pick.risk,
            });
            d.next_key += 1;
        })
    };
    view! {
        <For
            each=move || draft.with(|d| d.investments.iter().map(|i| i.key).collect::<Vec<_>>())
            key=|key| *key
            children=move |key| {
                let read = move |d: &Draft| d.investments.iter().find(|i| i.key == key).cloned();
                let chosen = Signal::derive(move || draft.with(read).and_then(|i| i.risk));
                let estimate = Signal::derive(move || {
                    // Like a new asset under «Plan» as long as no return is entered.
                    draft.with(read).map_or(Risk::Stocks, |i| {
                        estimate_risk(&i.name, AssetCategory::Free, i.savings.expected_return.unwrap_or(0.05))
                    })
                });
                view! {
                    <fieldset class="wizard-investment">
                        <label class="field">
                            <span class="field__label">{tr("Name", "Name")}</span>
                            <input placeholder=tr("z. B. ETF", "e.g. ETF") maxlength="100"
                                prop:value=move || draft.with(|d| d.investments.iter().find(|i| i.key == key).map(|i| i.name.clone()).unwrap_or_default())
                                on:input=move |ev| {
                                    let name = event_target_value(&ev);
                                    draft.update(|d| if let Some(i) = find_investment(d, key) { i.name = name });
                                } />
                        </label>
                        {savings_fields(draft, move |d| find_investment(d, key).map(|i| &mut i.savings), tr("Erwartete Rendite p.a.", "Expected return per year"),
                            SavingsHints { expected_return: Some(return_hint()), ..SavingsHints::default() })}
                        <RiskField chosen estimate
                            on_change=move |risk| draft.update(|d| if let Some(i) = find_investment(d, key) { i.risk = risk }) />
                        <button type="button" class="button button--ghost"
                            on:click=move |_| draft.update(|d| d.investments.retain(|i| i.key != key))>
                            {tr("Entfernen", "Remove")}
                        </button>
                    </fieldset>
                }
            }
        />
        <Show when=move || choosing.get()>
            <AssetPicker tabs=&[PickerTab::Etfs, PickerTab::Coins, PickerTab::Own] own_category=AssetCategory::Free
                on_pick=add on_close=move |()| choosing.set(false) />
        </Show>
        <button type="button" class="button" on:click=move |_| choosing.set(true)>
            {move || if draft.with(|d| d.investments.is_empty()) { tr("+ Anlage hinzufügen", "+ Add investment") } else { tr("+ Weitere Anlage hinzufügen", "+ Add another investment") }}
        </button>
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
                {if closed { tr("Deine Vorsorgelücke ist geschlossen", "Your pension gap is closed") } else { tr("Es bleibt eine Vorsorgelücke", "There is still a pension gap") }}
            </p>
            <p>
                {tr("Ab ", "From ")} {a.retirement_year()} {tr(" hast du voraussichtlich ", ", you will probably have ")} <strong>{format_chf(pension.total_monthly)} {tr(" pro Monat", " per month")}</strong> ": "
                {format_chf(pension.own_monthly)} {tr(" aus deinem Vermögen und ", " from your wealth and ")} {format_chf(pension.state_monthly)}
                {tr(" aus AHV und Pensionskasse", " from AHV and pension fund")} {pension.pensions.any_estimated().then_some(tr(" (teils geschätzt)", " (partly estimated)"))}
                {tr(". Du brauchst etwa ", ". You need about ")} {format_chf(pension.required_monthly)} " ("
                {format_percent(a.target_replacement_rate)} {tr(" deines heutigen Lohns).", " of today's salary).")}
            </p>
            {if closed {
                view! { <p>{tr("Das sind rund ", "That is about ")} <strong>{format_chf(difference)} {tr(" pro Monat mehr", " per month more")}</strong> {tr(" als nötig.", " than needed.")}</p> }.into_any()
            } else {
                view! {
                    <p>
                        {tr("Es fehlen dir rund ", "You are missing about ")} <strong>{format_chf(difference)} {tr(" pro Monat", " per month")}</strong>
                        {tr(". Um das zu decken, bräuchtest du bei der Pensionierung zusätzlich etwa ", ". To cover this, you would need about ")}
                        <strong>{format_chf(pension.missing_capital_real)}</strong>
                        {tr(" Vermögen (in heutiger Kaufkraft) – zum Beispiel durch eine höhere Sparrate, eine spätere Pensionierung ", " more wealth at retirement (in today's purchasing power) – for example by saving more, retiring later ")}
                        {tr("oder eine andere Anlagestrategie.", "or investing differently.")}
                    </p>
                }.into_any()
            }}
            <p class="muted">
                {tr("Vermögen bei Pensionierung: ", "Wealth at retirement: ")} {format_chf(wealth.at_retirement_real)} {tr(" in heutiger Kaufkraft (", " in today's purchasing power (")}
                {format_chf(wealth.at_retirement_nominal)} {tr(" nominal).", " nominal).")}
            </p>
        </div>
    }
}

fn plan_summary(plan: &FinancialPlan) -> impl IntoView {
    let evaluation = evaluate_plan(plan, today());
    let summary = evaluation.summary;
    let a = &plan.assumptions;
    let retired = a.is_retired();
    let assets = view! {
        <ul class="wizard-assets">
            {plan.assets.iter().map(|x| view! {
                <li>
                    <strong>{shown_name(&x.name).to_owned()}</strong> ": " {format_chf(x.balance)} ", "
                    {(!retired).then(|| trf!("{} / Monat, ", "{} / month, ", format_chf(x.monthly_contribution)))}
                    {format_percent(x.expected_return)} " p.a."
                </li>
            }).collect_view()}
        </ul>
    };
    let result = match evaluation.drawdown {
        Some(drawdown) => view! { <DrawdownStatus drawdown wealth=summary.wealth.current /> }.into_any(),
        None => verdict(plan).into_any(),
    };
    let wealth = (tr("Vermögen heute", "Wealth today"), format_chf(summary.wealth.current));
    let facts = if retired {
        let chf = |value: Option<f64>| format_chf(value.unwrap_or(0.0));
        vec![
            (tr("Zum Leben / Monat", "To live on / month"), chf(need_monthly(a))),
            (tr("AHV-Rente / Monat", "AHV pension / month"), chf(a.ahv_monthly)),
            (tr("PK-Rente / Monat", "Pension fund / month"), chf(a.pension_fund_monthly)),
            (tr("Entnahme / Monat", "Withdrawal / month"), chf(a.monthly_withdrawal)),
            wealth,
        ]
    } else {
        let savings = &summary.savings;
        vec![
            (tr("Pensionierung", "Retirement"), a.retirement_year().to_string()),
            (tr("Nettolohn / Monat", "Net salary / month"), format_chf(a.monthly_net_salary)),
            wealth,
            (
                tr("Sparrate / Monat", "Savings / month"),
                format!("{} ({})", format_chf(savings.monthly), format_percent(savings.rate)),
            ),
        ]
    };
    view! {
        {result}
        <h3>{tr("Deine Angaben", "What you entered")}</h3>
        <dl class="facts">
            {facts.into_iter().map(|(label, value)| view! { <div><dt>{label}</dt><dd>{value}</dd></div> }).collect_view()}
        </dl>
        {assets}
        <p class="muted">
            {tr("Alle Beträge in heutigen Franken. Das ist eine vereinfachte Modellrechnung auf Basis deiner Annahmen – keine ", "All amounts in today's francs. This is a simplified calculation based on your assumptions – not ")}
            {tr("Finanzberatung.", "financial advice.")}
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
    let shown_last = StoredValue::new(0usize);
    let is_summary = move || step.get() == STEP_COUNT;
    let current_blocker = move || {
        draft.with(|d| {
            blocker(step.get(), d, current_year).or_else(|| {
                d.name.trim().is_empty().then_some(tr("Bitte gib einen Namen ein.", "Please enter a name."))
            })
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
    // Counted from 1, the summary included.
    let shown_step = move || (step.get() + 1, STEP_COUNT + 1);
    let body = move || {
        match step.get() {
        0 => step_person(draft, current_year).into_any(),
        1 if retired.get_untracked() => step_living(draft).into_any(),
        1 => step_income(draft).into_any(),
        2 => step_emergency_fund(draft).into_any(),
        3 => step_pillar3a(draft).into_any(),
        4 => step_investments(draft).into_any(),
        _ => (move || match validation.get() {
            Some(Ok(plan)) => plan_summary(&plan).into_any(),
            Some(Err(issues)) => view! {
                <p class="banner banner--error">{tr("Der Plan ist noch nicht gültig: ", "The plan is not valid yet: ")} {issues.first().map(|i| i.message.clone())}</p>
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
                        <button type="button" class="button button--ghost" on:click=move |_| on_cancel.run(())>{tr("← Abbrechen", "← Cancel")}</button>
                        <h1>{tr("Neuer Finanzplan", "New financial plan")}</h1>
                    </div>
                </header>
                <section class="card wizard-card">
                    <p class="wizard-progress">{tr("Schritt ", "Step ")} {move || shown_step().0} {tr(" von ", " of ")} {move || shown_step().1}</p>
                    <div class="wizard-progress-bar" aria-hidden="true">
                        <span style:width=move || { let (at, of) = shown_step(); format!("{}%", at as f64 / of as f64 * 100.0) }></span>
                    </div>
                    <h2>{move || draft.with(|d| title(step.get(), d))}</h2>
                    <p class="wizard-intro">{move || intro(step.get(), retired.get())}</p>
    {move || {
                        // The new step comes in from the side it lies on.
                        let now = step.get();
                        let back = now < shown_last.get_value();
                        shown_last.set_value(now);
                        view! { <div class="wizard-step" class:wizard-step--back=back>{body()}</div> }
                    }}
                    <div class="wizard-nav">
                        <button type="button" class="button button--ghost" disabled=move || step.get() == 0
                            on:click=move |_| step.update(|s| *s -= 1)>
                            {tr("Zurück", "Back")}
                        </button>
                        {move || (!is_summary()).then(current_blocker).flatten().map(|b| view! { <span class="muted wizard-hint">{b}</span> })}
                        {move || if is_summary() {
                            view! {
                                <button type="button" class="button button--primary"
                                    disabled=move || !matches!(validation.get(), Some(Ok(_))) on:click=finish>
                                    {tr("Plan erstellen", "Create plan")}
                                </button>
                            }.into_any()
                        } else {
                            view! {
                                <button type="button" class="button button--primary" disabled=move || current_blocker().is_some()
                                    on:click=move |_| step.update(|s| *s += 1)>
                                    {tr("Weiter", "Next")}
                                </button>
                            }.into_any()
                        }}
                    </div>
                </section>
            </main>
        }
}
