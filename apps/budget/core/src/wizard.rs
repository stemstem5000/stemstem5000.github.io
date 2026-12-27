//! Guided setup of a new budget: answers, suggested splits and the budget
//! built from them. All amounts are CHF per month.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::collections::BTreeMap;

use crate::budget::{Budget, Category, ExpenseItem, Income, ReservedIncome};
use crate::math::{round, round_cents, sum};

// Split models

/// The three pots every franc of income goes into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pot {
    Needs,
    Wants,
    Savings,
}

pub const POTS: [Pot; 3] = [Pot::Needs, Pot::Wants, Pot::Savings];

impl Pot {
    /// CSS modifier, e.g. `pot--needs`.
    pub fn key(self) -> &'static str {
        match self {
            Pot::Needs => "needs",
            Pot::Wants => "wants",
            Pot::Savings => "savings",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Pot::Needs => tr("Fixkosten & Grundbedarf", "Fixed costs & basic needs"),
            Pot::Wants => tr("Lebensstil & Rückstellungen", "Lifestyle & reserves"),
            Pot::Savings => tr("Sparen & Vorsorge", "Savings & pension"),
        }
    }

    pub fn explanation(self) -> &'static str {
        match self {
            Pot::Needs => tr(
                "Alles, was du zum Leben brauchst und kaum kurzfristig ändern kannst: Wohnen, Krankenkasse, Steuern, Lebensmittel, Arbeitsweg.",
                "Everything you need to live and can hardly change at short notice: housing, health insurance, taxes, groceries, commuting.",
            ),
            Pot::Wants => tr(
                "Was dein Leben schön macht – Freizeit, Auswärts essen, Ferien, Kleider – und Geld, das du für unregelmässige Ausgaben zurücklegst.",
                "What makes your life enjoyable – leisure, eating out, holidays, clothes – and money you set aside for irregular expenses.",
            ),
            Pot::Savings => tr(
                "Geld für deine Zukunft: Notgroschen für Unvorhergesehenes, Säule 3a für das Alter und Anlagen für langfristigen Vermögensaufbau.",
                "Money for your future: an emergency fund for the unexpected, pillar 3a for old age and investments for long-term wealth.",
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelId {
    Classic,
    HighFixed,
    Saver,
}

/// Shares of income per pot; they add up to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shares {
    pub needs: f64,
    pub wants: f64,
    pub savings: f64,
}

impl Shares {
    pub fn of(&self, pot: Pot) -> f64 {
        match pot {
            Pot::Needs => self.needs,
            Pot::Wants => self.wants,
            Pot::Savings => self.savings,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitModel {
    pub id: ModelId,
    pub name: &'static str,
    pub shares: Shares,
    pub summary: &'static str,
    pub suited_for: &'static str,
}

pub fn split_models() -> [SplitModel; 3] {
    [
        SplitModel {
            id: ModelId::Classic,
            name: tr("50 / 30 / 20 – der Klassiker", "50 / 30 / 20 – the classic"),
            shares: Shares { needs: 0.5, wants: 0.3, savings: 0.2 },
            summary: tr(
                "Die Hälfte für das Nötige, knapp ein Drittel für das, was dir Freude macht, und ein Fünftel für deine Zukunft.",
                "Half for what you need, just under a third for what you enjoy, and a fifth for your future.",
            ),
            suited_for: tr(
                "Ein guter Startpunkt, wenn deine Fixkosten etwa die Hälfte deines Einkommens ausmachen.",
                "A good starting point if your fixed costs are about half of your income.",
            ),
        },
        SplitModel {
            id: ModelId::HighFixed,
            name: tr("60 / 20 / 20 – hohe Fixkosten", "60 / 20 / 20 – high fixed costs"),
            shares: Shares { needs: 0.6, wants: 0.2, savings: 0.2 },
            summary: tr(
                "Die Fixkosten dürfen mehr Platz einnehmen; gespart wird gleich viel, dafür bleibt weniger für Freizeit.",
                "Fixed costs may take up more room; you save the same amount and have less left for leisure.",
            ),
            suited_for: tr(
                "Passt bei hoher Miete, etwa in einer Stadt, oder wenn du für mehrere Personen aufkommst.",
                "Fits a high rent, for example in a city, or if you support several people.",
            ),
        },
        SplitModel {
            id: ModelId::Saver,
            name: tr("50 / 20 / 30 – Sparfokus", "50 / 20 / 30 – focus on saving"),
            shares: Shares { needs: 0.5, wants: 0.2, savings: 0.3 },
            summary: tr(
                "Ein knappes Drittel geht in die Zukunft; dafür gibst du für Freizeit und Lebensstil bewusst weniger aus.",
                "Just under a third goes into the future; in return you deliberately spend less on leisure and lifestyle.",
            ),
            suited_for: tr(
                "Für ein konkretes Ziel: Vermögen aufbauen, früher in Pension gehen oder ein Eigenheim finanzieren.",
                "For a specific goal: building wealth, retiring earlier or financing a home.",
            ),
        },
    ]
}

/// Recommends a model from the share of income the fixed costs take.
pub fn recommend_model(fixed_share: f64) -> ModelId {
    if fixed_share > 0.55 { ModelId::HighFixed } else { ModelId::Classic }
}

pub fn model_by_id(id: ModelId) -> SplitModel {
    split_models().into_iter().find(|m| m.id == id).expect("every id has a model")
}

// Questions

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WizardField {
    /// Also part of the item id, e.g. `fixed-housing`.
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    /// Longer explanation, shown on request; empty for none.
    pub info: &'static str,
}

fn field(key: &'static str, label: &'static str, hint: &'static str) -> WizardField {
    WizardField { key, label, hint, info: "" }
}

fn explained(key: &'static str, label: &'static str, hint: &'static str, info: &'static str) -> WizardField {
    WizardField { key, label, hint, info }
}

pub fn fixed_fields() -> [WizardField; 7] {
    [
        field(
            "housing",
            tr("Wohnen", "Housing"),
            tr(
                "Miete inkl. Nebenkosten. Faustregel: höchstens rund ein Drittel deines Einkommens.",
                "Rent including utilities. Rule of thumb: at most about a third of your income.",
            ),
        ),
        field(
            "healthInsurance",
            tr("Krankenkasse", "Health insurance"),
            tr(
                "Monatliche Prämien für Grund- und Zusatzversicherung.",
                "Monthly premiums for basic and supplementary insurance.",
            ),
        ),
        explained(
            "taxes",
            tr("Steuern", "Taxes"),
            tr("Am besten monatlich zurücklegen.", "Best set aside every month."),
            tr(
                "Wird dir keine Quellensteuer abgezogen, legst du die Steuern am besten monatlich zurück. Eine Schätzung liefert der Steuerrechner deines Kantons.",
                "If no tax at source is deducted from your salary, it is best to set the taxes aside every month. Your canton's tax calculator gives you an estimate.",
            ),
        ),
        field(
            "groceries",
            tr("Lebensmittel & Haushalt", "Groceries & household"),
            tr("Einkäufe für Essen zuhause, Drogerie und Haushalt.", "Food for home, toiletries and household goods."),
        ),
        field(
            "mobility",
            tr("Mobilität", "Transport"),
            tr(
                "ÖV-Abo oder Auto inkl. Versicherung, Benzin und Parkplatz.",
                "Public transport pass, or car including insurance, fuel and parking.",
            ),
        ),
        field(
            "communication",
            tr("Handy, Internet & TV", "Phone, internet & TV"),
            tr("Abos, die du für den Alltag brauchst.", "Subscriptions you need in everyday life."),
        ),
        field(
            "insurance",
            tr("Weitere Versicherungen", "Other insurance"),
            tr("Hausrat- und Privathaftpflicht und ähnliche.", "Household contents, personal liability and the like."),
        ),
    ]
}

pub fn savings_fields() -> [WizardField; 3] {
    [
        explained(
            "emergencyFund",
            tr("Notgroschen", "Emergency fund"),
            tr("Üblich sind 3–6 Monatsausgaben.", "3–6 months of expenses are common."),
            tr(
                "Reserve für Unvorhergesehenes wie Jobverlust oder eine grosse Reparatur, auf einem separaten Sparkonto. Ist er voll, fliesst dieser Betrag ins Anlegen.",
                "A reserve for the unexpected, such as losing your job or a major repair, in a separate savings account. Once it is full, this amount goes into investing.",
            ),
        ),
        explained(
            "pillar3a",
            tr("Säule 3a", "Pillar 3a"),
            tr("Mit Pensionskasse höchstens rund 600 pro Monat.", "With a pension fund at most about 600 per month."),
            tr(
                "Private Vorsorge mit Steuervorteil: Einzahlungen kannst du vom steuerbaren Einkommen abziehen, das Geld ist bis kurz vor der Pensionierung gebunden. Mit Pensionskasse sind höchstens 7'258 Franken im Jahr 2026 und 7'373 im Jahr 2027 erlaubt. Selbständige ohne Pensionskasse dürfen 20 % ihres Einkommens einzahlen, höchstens 36'288 bzw. 36'864.",
                "Private retirement savings with a tax advantage: you can deduct payments from your taxable income, and the money is locked in until shortly before retirement. With a pension fund, at most 7'258 francs are allowed in 2026 and 7'373 in 2027. Self-employed people without a pension fund can pay in 20 % of their income, at most 36'288 and 36'864 respectively.",
            ),
        ),
        explained(
            "investing",
            tr("Anlegen", "Investing"),
            tr("Z. B. mit einem breit gestreuten ETF.", "E.g. in a broadly diversified ETF."),
            tr(
                "Langfristiger Vermögensaufbau. Nur Geld, das du mehrere Jahre nicht brauchst.",
                "Building wealth in the long term. Only money you will not need for several years.",
            ),
        ),
    ]
}

pub fn reserve_fields() -> [WizardField; 4] {
    [
        field(
            "holidays",
            tr("Ferien", "Holidays"),
            tr("Jahresbudget für Ferien geteilt durch 12.", "Yearly holiday budget divided by 12."),
        ),
        field(
            "clothes",
            tr("Kleider", "Clothes"),
            tr("Kleider und Schuhe übers Jahr verteilt.", "Clothes and shoes, spread over the year."),
        ),
        field(
            "gifts",
            tr("Geschenke", "Gifts"),
            tr("Geburtstage, Weihnachten, Hochzeiten.", "Birthdays, Christmas, weddings."),
        ),
        field(
            "unexpected",
            tr("Gesundheit & Unvorhergesehenes", "Health & the unexpected"),
            tr(
                "Franchise und Selbstbehalt, Zahnarzt, Brille, kleinere Reparaturen.",
                "Health insurance deductible and co-payment, dentist, glasses, small repairs.",
            ),
        ),
    ]
}

pub fn lifestyle_fields() -> [WizardField; 2] {
    [
        field(
            "leisure",
            tr("Freizeit & Hobbys", "Leisure & hobbies"),
            tr("Sport, Kultur, Ausgang, Hobbys.", "Sport, culture, going out, hobbies."),
        ),
        field(
            "eatingOut",
            tr("Auswärts essen", "Eating out"),
            tr("Restaurant, Take-away, Kaffee unterwegs.", "Restaurants, takeaway, coffee on the go."),
        ),
    ]
}

/// How a suggested lifestyle amount is split (weights add up to 1).
const LIFESTYLE_WEIGHTS: [(&str, f64); 6] = [
    ("holidays", 0.25),
    ("clothes", 0.1),
    ("gifts", 0.05),
    ("unexpected", 0.15),
    ("leisure", 0.25),
    ("eatingOut", 0.2),
];

/// Amounts by field key.
pub type Amounts = BTreeMap<&'static str, f64>;

/// What happens with an extra salary (13th or 14th).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExtraSalary {
    /// Spread over 12 months, so it counts as income.
    #[default]
    Spread,
    /// Already set aside for the tax bill, so it is no income to plan with.
    Taxes,
    /// Already set aside for something else.
    Other,
}

impl ExtraSalary {
    pub const ALL: [Self; 3] = [Self::Spread, Self::Taxes, Self::Other];
}

/// The answers for the 13th and the 14th salary.
pub type ExtraSalaries = [ExtraSalary; 2];

/// The extra salaries there are, by number (13, 14), with what happens to them.
pub fn extra_salaries(payments_per_year: f64, extra: ExtraSalaries) -> impl Iterator<Item = (u32, ExtraSalary)> {
    (13..).zip(extra).filter(move |(number, _)| f64::from(*number) <= payments_per_year)
}

#[derive(Clone, Debug, PartialEq)]
pub struct WizardAnswers {
    pub monthly_salary: f64,
    pub salary_payments_per_year: f64,
    pub extra_salaries: ExtraSalaries,
    pub other_income: f64,
    pub fixed: Amounts,
    pub model_id: ModelId,
    pub savings: Amounts,
    /// Reserves and lifestyle together.
    pub lifestyle: Amounts,
}

// Calculations

fn round10(value: f64) -> f64 {
    round(value / 10.0) * 10.0
}

fn floor10(value: f64) -> f64 {
    (value / 10.0).floor() * 10.0
}

/// The monthly salary with the extra salaries (13th, 14th) that are spread
/// over 12 months; those set aside are left out.
pub fn monthly_salary(monthly_salary: f64, payments_per_year: f64, extra: ExtraSalaries) -> f64 {
    let spread = extra_salaries(payments_per_year, extra).filter(|(_, e)| *e == ExtraSalary::Spread).count();
    round(monthly_salary * (12.0 + spread as f64) / 12.0)
}

/// Monthly income: the salary (see [`monthly_salary`]) and what else comes in.
pub fn monthly_income(salary: f64, payments_per_year: f64, extra: ExtraSalaries, other_income: f64) -> f64 {
    monthly_salary(salary, payments_per_year, extra) + other_income
}

/// The extra salaries that are set aside, as they are kept in the budget.
pub fn reserved_salaries(salary: f64, payments_per_year: f64, extra: ExtraSalaries) -> Vec<ReservedIncome> {
    extra_salaries(payments_per_year, extra)
        .filter_map(|(number, extra)| {
            let purpose = match extra {
                ExtraSalary::Spread => return None,
                ExtraSalary::Taxes => tr("Steuern", "Taxes"),
                ExtraSalary::Other => "",
            };
            Some(ReservedIncome {
                id: format!("reserved-{number}"),
                name: trf!("{number}. Monatslohn", "{number}th monthly salary"),
                amount: salary,
                purpose: purpose.to_owned(),
            })
        })
        .collect()
}

pub fn total(amounts: &Amounts) -> f64 {
    sum(amounts.values().copied())
}

/// Roughly the yearly pillar 3a maximum spread over 12 months.
pub const PILLAR_3A_MONTHLY_GUIDE: f64 = 600.0;

/// Suggested savings for the model's savings share. Without a full emergency
/// fund, half goes there first; pillar 3a gets most of the rest, up to roughly
/// the yearly maximum spread over 12 months.
pub fn suggest_savings(model: &SplitModel, income: f64, has_emergency_fund: bool) -> Amounts {
    let target = round(income * model.shares.savings);
    let emergency_fund = if has_emergency_fund { 0.0 } else { round10(target / 2.0) };
    let rest = target - emergency_fund;
    let pillar3a = round10(rest * 0.6).min(PILLAR_3A_MONTHLY_GUIDE);
    Amounts::from([("emergencyFund", emergency_fund), ("pillar3a", pillar3a), ("investing", rest - pillar3a)])
}

/// Splits what is left into reserves and lifestyle; the rounding rest goes to «Unvorhergesehenes».
pub fn suggest_lifestyle(available: f64) -> Amounts {
    let amount = available.max(0.0);
    let mut result: Amounts = LIFESTYLE_WEIGHTS.iter().map(|(key, weight)| (*key, floor10(amount * weight))).collect();
    // To the centime: rounded up to francs, the suggestion would be more than there is.
    let rest = round_cents(amount - total(&result));
    *result.get_mut("unexpected").expect("weighted key") += rest;
    result
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PotComparison {
    pub pot: Pot,
    pub actual: f64,
    pub actual_share: f64,
    pub target_share: f64,
    pub target: f64,
}

pub fn compare_pots(a: &WizardAnswers) -> Vec<PotComparison> {
    let income = monthly_income(a.monthly_salary, a.salary_payments_per_year, a.extra_salaries, a.other_income);
    let shares = model_by_id(a.model_id).shares;
    POTS.iter()
        .map(|&pot| {
            let actual = match pot {
                Pot::Needs => total(&a.fixed),
                Pot::Wants => total(&a.lifestyle),
                Pot::Savings => total(&a.savings),
            };
            PotComparison {
                pot,
                actual,
                actual_share: if income > 0.0 { actual / income } else { 0.0 },
                target_share: shares.of(pot),
                target: round(income * shares.of(pot)),
            }
        })
        .collect()
}

// Building the budget

fn category(id: &str, name: &str, fields: &[WizardField], amounts: &Amounts) -> Option<Category> {
    let items: Vec<ExpenseItem> = fields
        .iter()
        .filter_map(|f| {
            let amount = amounts.get(f.key).copied().unwrap_or(0.0);
            (amount > 0.0).then(|| ExpenseItem { id: format!("{id}-{}", f.key), name: f.label.to_owned(), amount })
        })
        .collect();
    (!items.is_empty()).then(|| Category { id: id.to_owned(), name: name.to_owned(), amount: 0.0, items })
}

pub fn budget_from_wizard(a: &WizardAnswers) -> Budget {
    let mut incomes = vec![Income {
        id: "income-salary".to_owned(),
        name: tr("Lohn", "Salary").to_owned(),
        amount: monthly_salary(a.monthly_salary, a.salary_payments_per_year, a.extra_salaries),
    }];
    if a.other_income > 0.0 {
        incomes.push(Income {
            id: "income-other".to_owned(),
            name: tr("Weitere Einnahmen", "Other income").to_owned(),
            amount: a.other_income,
        });
    }
    let categories = [
        category("fixed", tr("Fixkosten", "Fixed costs"), &fixed_fields(), &a.fixed),
        category("savings", tr("Sparen & Vorsorge", "Savings & pension"), &savings_fields(), &a.savings),
        category("reserves", tr("Rückstellungen", "Reserves"), &reserve_fields(), &a.lifestyle),
        category("lifestyle", tr("Freizeit & Lebensstil", "Leisure & lifestyle"), &lifestyle_fields(), &a.lifestyle),
    ]
    .into_iter()
    .flatten()
    .collect();
    let reserved = reserved_salaries(a.monthly_salary, a.salary_payments_per_year, a.extra_salaries);
    Budget { incomes, categories, reserved }
}
