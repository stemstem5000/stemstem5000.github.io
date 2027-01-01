//! Inputs: assumptions and assets, and the history of past years (shown under «Rendite»).
//!
//! Lists are keyed by asset id and year, so typing never re-creates an input
//! (and the cursor stays where it is).

use finanzapp_core::capital_tax::{CANTONS, PAYOUT_YEARS};
use finanzapp_core::drawdown::ahv_to_come;
use finanzapp_core::market::{FUNDS, Fund, FundKind, coin_of, funds_checked, value_units};
use finanzapp_core::pensions::{estimated_ahv_monthly, estimated_pension_fund_monthly};
use finanzapp_core::shown_name;
use finanzapp_core::wealth_tax::wealth_tax_today;
use finanzapp_core::{
    Asset, AssetCategory, AssumptionField, Assumptions, DEFAULT_INFLATION, DEFAULT_PLAN_UNTIL_AGE,
    DEFAULT_RETIREMENT_AGE, DEFAULT_TARGET_REPLACEMENT_RATE, DEFAULT_WITHDRAWAL_RATE, EMERGENCY_FUND_NAME,
    FinancialPlan, Risk, add_asset, add_past_year, asset_mut, emergency_fund_id, evaluate_plan, is_crypto_name,
    need_monthly, next_past_year, remove_asset, remove_snapshot, resume_work, set_birth_year, set_retirement_year,
    set_snapshot_balance, set_snapshot_contribution, withdrawal_monthly,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::lang::tr;
use spaces_core::trf;

use super::info::Info;
use super::number_field::NumberField;
use super::retirement::switch_to_retirement;
use super::risk_field::RiskField;
use crate::browser::{
    confirm, fetch_coin_price, format_amount, format_chf, format_costs, format_percent, format_price, today,
};
use crate::draft::PlanDraft;

fn error_at(editor: PlanDraft, path: String) -> Signal<Option<String>> {
    Signal::derive(move || {
        editor.issues.with(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
    })
}

struct AssumptionInput {
    field: AssumptionField,
    unit: Option<&'static str>,
    percent: bool,
}

const fn input(field: AssumptionField, unit: Option<&'static str>, percent: bool) -> AssumptionInput {
    AssumptionInput { field, unit, percent }
}

/// Most people keep the usual values.
const PENSION_INPUTS: [AssumptionInput; 3] = [
    input(AssumptionField::WithdrawalRate, None, true),
    input(AssumptionField::Inflation, None, true),
    input(AssumptionField::TargetReplacementRate, None, true),
];

/// A rate for the line of a folded section; «–» while the input is invalid.
fn rate_text(rate: f64) -> String {
    if rate.is_finite() { format_percent(rate) } else { "–".to_owned() }
}

/// The plan's year. «Jahr abschliessen» moves it on, so the input only shows when that
/// does not help: the year is ahead of the calendar, long over or invalid.
#[component]
fn CurrentYearInput(editor: PlanDraft) -> impl IntoView {
    let needed = Memo::new(move |_| {
        let now = today();
        let year = editor.draft.with(|p| p.assumptions.current_year);
        year.fract() != 0.0 || !(now.is_plan_year(year as i32) || year == f64::from(now.year - 1))
    });
    view! {
        <Show when=move || needed.get()>
            {assumption_field(editor, &input(AssumptionField::CurrentYear, None, false))}
        </Show>
    }
}

/// The birth year, from which the retirement year is assumed.
#[component]
fn BirthYearInput(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    let guessed =
        Memo::new(move |_| draft.with(|p| p.assumptions.retirement_year_assumed && p.assumptions.birth_year.is_none()));
    view! {
        <NumberField label=tr("Geburtsjahr", "Year of birth") optional=true path="assumptions.birthYear"
            info=tr("Daraus nimmt die App die Pensionierung mit 65 an. Ein anderes Jahr trägst du unter «Pensionierungsjahr» ein.", "From this the app assumes that you retire at 65. You enter another year under “Year of retirement”.")
            value=Signal::derive(move || draft.with(|p| p.assumptions.birth_year))
            error=error_at(editor, "assumptions.birthYear".to_owned())
            on_change=move |v| draft.update(|p| set_birth_year(&mut p.assumptions, v)) />
        <Show when=move || guessed.get()>
            <span class="field__hint">
                {tr("Ohne Geburtsjahr nimmt die App die Pensionierung im Jahr ", "Without a year of birth, the app assumes that you retire in ")}
                {move || draft.with(|p| p.assumptions.retirement_year)} {tr(" an.", ".")}
            </span>
        </Show>
    }
}

/// Empty while the year is assumed; the assumed one shows in the field.
#[component]
fn RetirementYearInput(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    let placeholder = Signal::derive(move || {
        draft.with(|p| {
            let a = &p.assumptions;
            if a.birth_year.is_some() {
                trf!("Mit {DEFAULT_RETIREMENT_AGE}: {}", "At {DEFAULT_RETIREMENT_AGE}: {}", a.retirement_year)
            } else {
                trf!("Annahme {}", "Assumed {}", a.retirement_year)
            }
        })
    });
    view! {
        <NumberField label=AssumptionField::RetirementYear.label() optional=true placeholder path="assumptions.retirementYear"
            info=tr("Leer lassen: Pensionierung mit 65. Gehst du früher oder später, trag das Jahr ein. Vor 65 fehlt die AHV noch, und die geschätzte PK-Rente ist pro Jahr 6 % tiefer; die Lücke bis dahin zahlt dein Vermögen.", "Leave empty: retirement at 65. If you retire earlier or later, enter the year. Before 65 there is no AHV yet, and the estimated pension from the pension fund is 6 % lower per year; your wealth pays for the gap until then.")
            value=Signal::derive(move || draft.with(|p| {
                (!p.assumptions.retirement_year_assumed).then_some(p.assumptions.retirement_year)
            }))
            error=error_at(editor, "assumptions.retirementYear".to_owned())
            on_change=move |v| draft.update(|p| set_retirement_year(&mut p.assumptions, v)) />
        // Without an age the years before the AHV are unknown.
        <Show when=move || draft.with(|p| p.assumptions.birth_year.is_none() && !p.assumptions.retirement_year_assumed)>
            <span class="field__hint">{tr("Trag auch dein Geburtsjahr ein. Sonst merkt die App nicht, wenn du vor 65 aufhörst und die AHV noch fehlt.", "Enter your year of birth, too. Otherwise the app does not notice if you stop before 65 and there is no AHV yet.")}</span>
        </Show>
    }
}

/// 12, 13 or 14 salaries a year; only these are valid.
#[component]
fn SalaryPaymentsSelect(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    let payments = move || draft.with(|p| p.assumptions.salary_payments_per_year);
    view! {
        <label class="field">
            <span class="field__label">{AssumptionField::SalaryPaymentsPerYear.label()}</span>
            <select data-path="assumptions.salaryPaymentsPerYear" on:change=move |ev| {
                if let Ok(n) = event_target_value(&ev).parse::<f64>() {
                    draft.update(|p| p.assumptions.salary_payments_per_year = n);
                }
            }>
                {[(12.0, "12"), (13.0, tr("13 (mit 13. Monatslohn)", "13 (with 13th salary)")), (14.0, "14")].into_iter().map(|(n, label)| view! {
                    <option value=n.to_string() prop:selected=move || payments() == n>{label}</option>
                }).collect_view()}
            </select>
        </label>
    }
}

fn career_gaps_label() -> &'static str {
    tr("Wahrscheinlich Lücken oder bis vor Kurzem weniger verdient", "Probably gaps, or earned less until recently")
}
fn career_gaps_info() -> &'static str {
    tr(
        "Zum Beispiel Jahre im Ausland, Studium ohne AHV-Beiträge, Teilzeit oder ein später Einstieg. Angehakt, wie es die meisten sind: Die geschätzten Renten sind 15 % tiefer als eine volle Rente. Nimm den Haken nur weg, wenn du sicher keine Lücken hast.",
        "For example years abroad, studies without AHV contributions, part-time work or a late start. Ticked, as it is for most people: the estimated pensions are 15 % lower than a full pension. Only untick it if you are sure that you have no gaps.",
    )
}

pub(super) fn without_pension_fund_label() -> &'static str {
    tr("Ich bin selbständig ohne Pensionskasse", "I am self-employed without a pension fund")
}
pub(super) fn without_pension_fund_info() -> &'static str {
    tr(
        "Dann darfst du mehr in die Säule 3a einzahlen: 20 % deines Erwerbseinkommens bis zu einem Höchstbetrag. Eine PK-Rente schätzt die App dann nicht. Trag als Nettolohn dein Einkommen nach Abzug der AHV-Beiträge ein. Bist du selbständig und in einer Pensionskasse, lass das Kästchen leer.",
        "Then you may pay more into the pillar 3a: 20 % of your earned income up to a maximum. The app then does not estimate a pension from a pension fund. As net salary, enter your income after AHV contributions. If you are self-employed and have a pension fund, leave the box empty.",
    )
}

/// The tax on wealth in working life, where taxes are paid, and over how many years a pillar 3a is drawn.
#[component]
fn TaxInputs(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    let has_pillar3a =
        Memo::new(move |_| draft.with(|p| p.assets.iter().any(|x| x.category == AssetCategory::Pillar3a)));
    let works = Memo::new(move |_| draft.with(|p| !p.assumptions.is_retired()));
    let needs_canton = Memo::new(move |_| has_pillar3a.get() || draft.with(|p| p.assumptions.pays_wealth_tax()));
    let wealth_tax = move || {
        draft.with(wealth_tax_today).filter(|tax| tax.is_finite()).map(|tax| {
            trf!("Vermögenssteuer heute: rund {} pro Jahr.", "Wealth tax today: about {} per year.", format_chf(tax))
        })
    };
    let years = move || draft.with(|p| p.assumptions.pillar3a_payout_years());
    let canton = move || draft.with(|p| p.assumptions.canton().map(|c| c.key));
    // What the chosen years save against drawing all at once, or what three years would.
    let saving = move || {
        let pension = evaluate_plan(&draft.get(), today());
        let tax = pension.drawdown.map_or(pension.summary.pension.payout_tax, |d| d.payout_tax)?;
        let a = draft.with(|p| p.assumptions.clone());
        let (saved, text) = if tax.years == 1 {
            (tax.saved_over(&a, 3), tr("Über 3 Jahre verteilt zahlst du", "Spread over 3 years, you pay"))
        } else {
            (
                -tax.saved_over(&a, 1),
                tr("Verglichen mit einem einzigen Jahr zahlst du", "Compared with a single year, you pay"),
            )
        };
        (saved >= 1.0).then(|| trf!("{text} rund {} weniger Steuern.", "{text} about {} less tax.", format_chf(saved)))
    };
    view! {
        <Show when=move || works.get() || has_pillar3a.get()>
            <fieldset class="form-group">
                <legend>{tr("Steuern", "Taxes")}</legend>
                <Show when=move || works.get()>
                    {setting(editor, tr("Vermögenssteuer aus dem Vermögen zahlen", "Pay the wealth tax out of your wealth"),
                        tr("Angehakt: Die App zieht die Vermögenssteuer jedes Jahr bis zur Pensionierung von deinen freien Anlagen ab. Die Säule 3a ist steuerfrei, bis du sie beziehst. Sonst nimmt die App an, dass du die Steuer aus dem Lohn zahlst.\n\nGerechnet wird mit den Steuern 2026 im Hauptort des Kantons, für Alleinstehende ohne Kirchensteuer. Schulden und Liegenschaften kennt die App nicht.\n\nNach der Pensionierung zieht sie nichts mehr ab: Dein Bedarf im Alter enthält die Steuern schon.", "Ticked: the app deducts the wealth tax from your free investments every year until you retire. The pillar 3a is tax-free until you draw it. Otherwise the app assumes that you pay the tax out of your salary.\n\nIt uses the taxes of 2026 in the capital of the canton, for single people without church tax. The app does not know about debts and property.\n\nAfter retirement it deducts nothing any more: what you need in retirement already includes taxes."),
                        |a| a.wealth_tax_from_wealth, |a, v| a.wealth_tax_from_wealth = v)}
                </Show>
                <Show when=move || needs_canton.get()>
                <label class="field">
                    <span class="field__label">{tr("Kanton", "Canton")}</span>
                    <select data-path="assumptions.canton" on:change=move |ev| {
                        let key = event_target_value(&ev);
                        draft.update(|p| p.assumptions.canton = (!key.is_empty()).then_some(key));
                    }>
                        <option value="" prop:selected=move || canton().is_none()>{tr("Durchschnitt aller Kantone", "Average of all cantons")}</option>
                        {CANTONS.iter().map(|c| view! {
                            <option value=c.key prop:selected=move || canton() == Some(c.key)>{c.name()}</option>
                        }).collect_view()}
                    </select>
                    {move || wealth_tax().map(|text| view! { <span class="field__hint">{text}</span> })}
                </label>
                </Show>
                <Show when=move || has_pillar3a.get()>
                <div class="field">
                    <span class="field__label">
                        {tr("Säule 3a beziehen über", "Draw the pillar 3a over")}
                        <Info about=tr("Säule 3a beziehen über", "Draw the pillar 3a over")>
                            {tr("Ein 3a-Konto kannst du nur als Ganzes beziehen. Für 3 Jahre brauchst du also 3 Konten. Beziehen kannst du ", "You can only draw a 3a account as a whole. So for 3 years you need 3 accounts. You can draw ")}
                            {tr("sie ab 60, arbeitest du weiter, bis höchstens 70. Die App rechnet mit gleich grossen Teilen.", "them from 60 and, if you keep working, until 70 at the latest. The app calculates with parts of the same size.")}
                        </Info>
                    </span>
                    <select aria-label=tr("Säule 3a beziehen über", "Draw the pillar 3a over") data-path="assumptions.pillar3aPayoutYears" on:change=move |ev| {
                        let years = event_target_value(&ev).parse::<f64>().ok().filter(|years| *years > 1.0);
                        draft.update(|p| p.assumptions.pillar3a_payout_years = years);
                    }>
                        {PAYOUT_YEARS.map(|n| view! {
                            <option value=n.to_string() prop:selected=move || years() == n>
                                {if n == 1 { tr("1 Jahr (alles auf einmal)", "1 year (all at once)").to_owned() } else { trf!("{n} Jahre", "{n} years") }}
                            </option>
                        }).collect_view()}
                    </select>
                    {move || saving().map(|text| view! { <span class="field__hint">{text}</span> })}
                </div>
                </Show>
            </fieldset>
        </Show>
    }
}

/// AHV and PK per month; an empty field uses the estimate shown in it.
#[component]
fn PensionInputs(editor: PlanDraft) -> impl IntoView {
    type Get = fn(&Assumptions) -> Option<f64>;
    type Set = fn(&mut Assumptions, Option<f64>);
    let draft = editor.draft;
    let field = move |label: &'static str,
                      key: &'static str,
                      info: &'static str,
                      get: Get,
                      set: Set,
                      estimate: fn(&Assumptions) -> f64| {
        let placeholder = Signal::derive(move || {
            draft.with(|p| trf!("Schätzung {}", "Estimate {}", format_amount(estimate(&p.assumptions))))
        });
        view! {
            <NumberField label unit="CHF" optional=true info placeholder
                path=format!("assumptions.{key}")
                value=Signal::derive(move || draft.with(|p| get(&p.assumptions)))
                error=error_at(editor, format!("assumptions.{key}"))
                on_change={move |v: Option<f64>| draft.update(|p| set(&mut p.assumptions, v))} />
        }
    };
    view! {
        <fieldset class="form-group">
            <legend>{tr("Renten pro Monat", "Pensions per month")}</legend>
            {field(tr("AHV-Rente", "AHV pension"), "ahvMonthly",
                tr("Leer lassen: Schätzung aus dem Lohn. Genau: Rentenvorausberechnung der Ausgleichskasse, für die Rente ab 65. Die 13. AHV-Rente rechnet die App dazu.", "The state pension. Leave empty: estimated from your salary. For the exact amount, ask your compensation office (Ausgleichskasse) for a pension forecast, for the pension from 65. The app adds the 13th AHV pension."),
                |a| a.ahv_monthly, |a, v| a.ahv_monthly = v, estimated_ahv_monthly)}
            {field(tr("Pensionskasse", "Pension fund (PK)"), "pensionFundMonthly",
                tr("Leer lassen: Schätzung (25 % des heutigen Lohns, mit Lücken 15 % weniger). Genau: «voraussichtliche Altersrente» auf dem PK-Ausweis, pro Jahr ÷ 12. Gehst du vor 65, nimm die Rente für dieses Alter. Beides gilt in Franken des Pensionierungsjahres; die App rechnet es mit der Inflation in heutige Kaufkraft um.", "Leave empty: estimated (25 % of today's salary, 15 % less with gaps). Exact: “voraussichtliche Altersrente” (expected retirement pension) on the certificate of your pension fund, per year ÷ 12. If you retire before 65, use the pension for that age. Both are in francs of the year of retirement; the app converts them to today's purchasing power using the inflation."),
                |a| a.pension_fund_monthly, |a, v| a.pension_fund_monthly = v, estimated_pension_fund_monthly)}
            // Without an estimate there is nothing it could lower.
            <Show when=move || draft.with(|p| p.assumptions.ahv_monthly.is_none() || p.assumptions.pension_fund_monthly.is_none())>
                {setting(editor, career_gaps_label(), career_gaps_info(), |a| !a.full_career, |a, v| a.full_career = !v)}
            </Show>
        </fieldset>
    }
}

fn assumption_info(field: AssumptionField) -> &'static str {
    match field {
        AssumptionField::WithdrawalRate => tr(
            "So viel Prozent deines Vermögens entnimmst du im Alter pro Jahr. 4 % ist eine verbreitete Faustregel.",
            "The percentage of your wealth you withdraw per year in old age. 4 % is a common rule of thumb.",
        ),
        AssumptionField::Inflation => tr(
            "Damit rechnet die App alle Beträge in die Kaufkraft von heute um.",
            "The app uses this to convert all amounts to today's purchasing power.",
        ),
        AssumptionField::TargetReplacementRate => tr(
            "Wie viel deines heutigen Lohns du im Alter zum Leben brauchst. Oft rechnet man mit 70–80 %.",
            "How much of today's salary you need to live on in old age. 70–80 % is a common assumption.",
        ),
        _ => "",
    }
}

/// The usual value of an assumption that may be left empty.
fn default_of(field: AssumptionField) -> Option<f64> {
    match field {
        AssumptionField::WithdrawalRate => Some(DEFAULT_WITHDRAWAL_RATE),
        AssumptionField::Inflation => Some(DEFAULT_INFLATION),
        AssumptionField::TargetReplacementRate => Some(DEFAULT_TARGET_REPLACEMENT_RATE),
        _ => None,
    }
}

/// One of the general assumptions; it must have a value. One with a usual value shows empty
/// while it has that value, and emptied takes it again.
fn assumption_field(editor: PlanDraft, f: &AssumptionInput) -> impl IntoView + use<> {
    let draft = editor.draft;
    let field = f.field;
    let default = default_of(field);
    let placeholder = default.map(|d| trf!("Standard {}", "Default {}", format_percent(d)));
    view! {
        <NumberField
            label=field.label()
            path=format!("assumptions.{}", field.key())
            unit=f.unit.unwrap_or_default()
            percent=f.percent
            optional=default.is_some()
            fallback=default
            placeholder
            info=assumption_info(f.field)
            value=Signal::derive(move || {
                let value = draft.with(|p| field.get(&p.assumptions));
                (Some(value) != default).then_some(value)
            })
            error=error_at(editor, format!("assumptions.{}", field.key()))
            on_change={move |v: Option<f64>| {
                draft.update(|p| field.set(&mut p.assumptions, v.or(default).unwrap_or(f64::NAN)))
            }}
        />
    }
}

/// Working or retired: decides which inputs and which figures the plan shows.
#[component]
fn PhaseChoice(editor: PlanDraft) -> impl IntoView {
    let retired = move || editor.draft.with(|p| p.assumptions.is_retired());
    view! {
        <fieldset class="form-group phase-choice">
            <legend>
                {tr("Lebensphase", "Stage of life")}
                <Info about=tr("Lebensphase", "Stage of life")>
                    {tr("Beim Umstellen bleibt alles gespeichert: Anlagen, Historie und die Angaben der anderen Lebensphase.", "Everything stays saved when you switch: investments, history and the details of the other stage of life.")}
                </Info>
            </legend>
            <div class="phase-choice__options">
                <label class="checkbox">
                    <input type="radio" name="phase" prop:checked=move || !retired()
                        on:change=move |_| editor.draft.update(resume_work) />
                    {tr("Ich arbeite", "I am working")}
                </label>
                <label class="checkbox">
                    <input type="radio" name="phase" prop:checked=retired on:change=move |_| switch_to_retirement(editor) />
                    {tr("Ich bin pensioniert", "I am retired")}
                </label>
            </div>
        </fieldset>
    }
}

/// The inputs in retirement: the pensions as they are paid and what is taken from the wealth.
#[component]
fn RetiredAssumptions(editor: PlanDraft) -> impl IntoView {
    type Get = fn(&Assumptions) -> Option<f64>;
    type Set = fn(&mut Assumptions, Option<f64>);
    let draft = editor.draft;
    let field = move |label: &'static str,
                      unit: &'static str,
                      key: &'static str,
                      info: &'static str,
                      placeholder: Option<String>,
                      get: Get,
                      set: Set| {
        view! {
            <NumberField label unit optional=true info placeholder=MaybeProp::from(placeholder)
                path=format!("assumptions.{key}")
                value=Signal::derive(move || draft.with(|p| get(&p.assumptions)))
                error=error_at(editor, format!("assumptions.{key}"))
                on_change={move |v: Option<f64>| draft.update(|p| set(&mut p.assumptions, v))} />
        }
    };
    let before_ahv = Memo::new(move |_| {
        draft.with(|p| p.assumptions.ahv_start_year().is_some_and(|start| start > p.assumptions.current_year()))
    });
    view! {
        <div class="form-groups">
            <fieldset class="form-group">
                <legend>{tr("Zeitraum", "Time span")}</legend>
                <CurrentYearInput editor />
                {field(tr("Geburtsjahr", "Year of birth"), "", "birthYear", "", None, |a| a.birth_year, set_birth_year)}
            </fieldset>
            <fieldset class="form-group">
                <legend>{tr("Wovon du pro Monat lebst", "What you live on per month")}</legend>
                {field(tr("AHV-Rente", "AHV pension"), "CHF", "ahvMonthly",
                    tr("Der Betrag, den du jeden Monat bekommst. Die 13. AHV-Rente rechnet die App dazu. Bekommst du keine, trag 0 ein.", "The amount you get every month. The app adds the 13th AHV pension. If you do not get one, enter 0."),
                    None, |a| a.ahv_monthly, |a, v| a.ahv_monthly = v)}
                <Show when=move || before_ahv.get()>
                    {setting(editor, tr("Die AHV kommt erst mit 65", "The AHV only starts at 65"),
                        tr("Angehakt: Du bekommst noch keine AHV. Trag oben die Rente ein, die du mit 65 erwartest. Bis dahin nimmst du mehr aus dem Vermögen. Beziehst du die AHV schon vorher, nimm den Haken weg.", "Ticked: you do not get any AHV yet. Above, enter the pension you expect at 65. Until then you take more from your wealth. If you already draw the AHV earlier, untick it."),
                        |a| a.ahv_starts_later, |a, v| a.ahv_starts_later = v)}
                </Show>
                {field(tr("Pensionskasse", "Pension fund (PK)"), "CHF", "pensionFundMonthly",
                    tr("Der Betrag, den du jeden Monat bekommst. Hast du dir das Geld auszahlen lassen, trag 0 ein und erfasse es als Anlage.", "The amount you get every month. If you had the money paid out, enter 0 and add it as an investment."),
                    None, |a| a.pension_fund_monthly, |a, v| a.pension_fund_monthly = v)}
                {field(tr("Entnahme aus dem Vermögen", "Withdrawal from wealth"), "CHF", "monthlyWithdrawal",
                    tr("Wie viel du jeden Monat aus deinen Anlagen nimmst, zusätzlich zu den Renten. Nimmst du nichts, trag 0 ein. Was nur einmal im Jahr kommt, geteilt durch 12.", "How much you take from your investments every month, in addition to the pensions. If you take nothing, enter 0. For what only comes once a year, divide by 12."),
                    None, withdrawal_monthly, |a, v| {
                        a.monthly_withdrawal = v;
                        // Replaces the need of an older plan.
                        a.monthly_need = None;
                    })}
                {setting(editor, tr("Entnahme steigt mit der Inflation", "Withdrawal rises with inflation"),
                    tr("Angehakt: Du kannst dir jedes Jahr gleich viel leisten. Die Entnahme steigt mit den Preisen und gleicht auch aus, dass die PK-Rente an Kaufkraft verliert. Sonst nimmst du jedes Jahr gleich viele Franken: Das Vermögen hält länger, aber du kannst dir mit der Zeit weniger leisten.", "Ticked: you can afford the same every year. The withdrawal rises with prices and also makes up for the pension from the pension fund losing purchasing power. Otherwise you take the same number of francs every year: your wealth lasts longer, but over time you can afford less."),
                    |a| !a.withdrawal_stays_same, |a, v| a.withdrawal_stays_same = !v)}
                {move || draft.with(|p| need_monthly(&p.assumptions)).filter(|need| need.is_finite()).map(|need| view! {
                    <p class="form-total" role="status">
                        {tr("Zusammen ", "Together ")} <strong>{format_chf(need)}</strong> {tr(" pro Monat", " per month")}
                        <Info about=tr("Zusammen", "Together")>
                            {tr("Dein Bedarf: davon lebst du, mit Steuern und Krankenkasse. Die 13. AHV-Rente ist auf die Monate verteilt.", "What you need: you live on this, including taxes and health insurance. The 13th AHV pension is spread over the months.")}
                        </Info>
                    </p>
                })}
            </fieldset>
                <fieldset class="form-group">
                    <legend>{tr("Rechnung", "Calculation")}</legend>
                    {assumption_field(editor, &input(AssumptionField::Inflation, None, true))}
                    {field(tr("Planen bis Alter", "Plan until age"), tr("Jahre", "years"), "planUntilAge",
                        tr("Bis zu diesem Alter gehen die Diagramme und Vergleiche. Schrumpft dein Vermögen, sollte es mindestens so lange reichen.", "The charts and comparisons go up to this age. If your wealth is shrinking, it should last at least this long."),
                        Some(DEFAULT_PLAN_UNTIL_AGE.to_string()), |a| a.plan_until_age, |a, v| a.plan_until_age = v)}
                </fieldset>
                <TaxInputs editor />
        </div>
    }
}

/// A pension per month as text: entered, estimated or none.
fn pension_text(entered: Option<f64>, estimate: f64, retired: bool) -> String {
    match entered {
        Some(amount) if amount.is_finite() => format_chf(amount),
        None if !retired && estimate.is_finite() => trf!("{} (geschätzt)", "{} (estimated)", format_chf(estimate)),
        _ => "–".to_owned(),
    }
}

/// The assumptions as text, label and value, for the phase the plan is in.
fn assumption_facts(a: &Assumptions, has_pillar3a: bool) -> Vec<(&'static str, String)> {
    let amount = |v: Option<f64>| v.filter(|v| v.is_finite()).map_or_else(|| "–".to_owned(), format_chf);
    let year = |v: f64| if v.is_finite() { v.to_string() } else { "–".to_owned() };
    let retired = a.is_retired();
    let mut facts = vec![
        (
            tr("Lebensphase", "Stage of life"),
            if retired { tr("Pensioniert", "Retired") } else { tr("Ich arbeite", "I am working") }.to_owned(),
        ),
        (
            tr("Geburtsjahr", "Year of birth"),
            a.birth_year.map_or_else(|| tr("nicht angegeben", "not entered").to_owned(), year),
        ),
    ];
    if !retired {
        let assumed = if a.retirement_year_assumed { tr(" (Annahme)", " (assumed)") } else { "" };
        facts.push((tr("Pensionierung", "Retirement"), format!("{}{assumed}", year(a.retirement_year))));
        facts.push((
            AssumptionField::MonthlyNetSalary.label(),
            format!("{} × {}", amount(Some(a.monthly_net_salary)), a.salary_payments_per_year),
        ));
    }
    facts.push((
        tr("AHV-Rente / Monat", "AHV pension / month"),
        pension_text(a.ahv_monthly, estimated_ahv_monthly(a), retired),
    ));
    facts.push((
        tr("Pensionskasse / Monat", "Pension fund / month"),
        if !retired && a.without_pension_fund && a.pension_fund_monthly.is_none() {
            tr("keine", "none").to_owned()
        } else {
            pension_text(a.pension_fund_monthly, estimated_pension_fund_monthly(a), retired)
        },
    ));
    if retired {
        if let Some(start) = ahv_to_come(a) {
            facts.push((tr("AHV ab", "AHV from"), start.to_string()));
        }
        facts.push((tr("Entnahme / Monat", "Withdrawal / month"), amount(withdrawal_monthly(a))));
        facts.push((tr("Zusammen / Monat", "Together / month"), amount(need_monthly(a))));
        facts.push((tr("Planen bis Alter", "Plan until age"), a.plan_until_age().to_string()));
    } else {
        facts.push((AssumptionField::TargetReplacementRate.label(), rate_text(a.target_replacement_rate)));
        facts.push((AssumptionField::WithdrawalRate.label(), rate_text(a.withdrawal_rate)));
    }
    facts.push((AssumptionField::Inflation.label(), rate_text(a.inflation)));
    if !retired {
        facts.push((
            tr("Vermögenssteuer", "Wealth tax"),
            if a.pays_wealth_tax() {
                tr("aus dem Vermögen", "out of the wealth")
            } else {
                tr("aus dem Lohn", "out of the salary")
            }
            .to_owned(),
        ));
    }
    if has_pillar3a || a.pays_wealth_tax() {
        let canton = a.canton().map_or(tr("Durchschnitt aller Kantone", "Average of all cantons"), |c| c.name());
        facts.push((tr("Kanton für die Steuern", "Canton for the taxes"), canton.to_owned()));
    }
    if has_pillar3a {
        let years = a.pillar3a_payout_years();
        facts.push((
            tr("Bezug der Säule 3a", "Drawing the pillar 3a"),
            if years == 1 {
                tr("auf einmal", "all at once").to_owned()
            } else {
                trf!("über {years} Jahre", "over {years} years")
            },
        ));
    }
    facts
}

/// The assumptions as text; the fields show after «Bearbeiten».
#[component]
fn AssumptionsSection(editor: PlanDraft) -> impl IntoView {
    let retired = Memo::new(move |_| editor.draft.with(|p| p.assumptions.is_retired()));
    // Without a salary there is nothing to sum up yet.
    let blank = editor.draft.with_untracked(|p| !p.assumptions.is_retired() && p.assumptions.monthly_net_salary == 0.0);
    let (editing, invalid) = editing_state(editor, blank, |path| path.starts_with("assumptions."));
    view! {
        <div class="card__head">
            <h2>{tr("Annahmen", "Assumptions")}</h2>
            <EditButton about=tr("Annahmen", "Assumptions") editing invalid />
        </div>
        <Show when=move || editing.get() fallback=move || view! {
            <dl class="facts">
                {move || editor.draft.with(|p| {
                    assumption_facts(&p.assumptions, p.assets.iter().any(|x| x.category == AssetCategory::Pillar3a))
                }).into_iter().map(|(label, value)| view! {
                    <div><dt>{label}</dt><dd>{value}</dd></div>
                }).collect_view()}
            </dl>
        }>
            <PhaseChoice editor />
            {move || if retired.get() {
                view! { <RetiredAssumptions editor /> }.into_any()
            } else {
                view! { <WorkingAssumptions editor /> }.into_any()
            }}
        </Show>
    }
}

#[component]
fn WorkingAssumptions(editor: PlanDraft) -> impl IntoView {
    view! {
        <div class="form-groups">
            <fieldset class="form-group">
                <legend>{tr("Zeitraum", "Time span")}</legend>
                <CurrentYearInput editor />
                <BirthYearInput editor />
            </fieldset>
            <fieldset class="form-group">
                <legend>{tr("Einkommen", "Income")}</legend>
                {assumption_field(editor, &input(AssumptionField::MonthlyNetSalary, Some("CHF"), false))}
                <SalaryPaymentsSelect editor />
                {setting(editor, without_pension_fund_label(), without_pension_fund_info(),
                    |a| a.without_pension_fund, |a, v| a.without_pension_fund = v)}
            </fieldset>
                <PensionInputs editor />
                <fieldset class="form-group">
                    <legend>{tr("Pension", "Pension")}</legend>
                    <RetirementYearInput editor />
                    {PENSION_INPUTS.iter().map(|f| assumption_field(editor, f)).collect_view()}
                </fieldset>
                <TaxInputs editor />
                <CalculationSettings editor />
        </div>
    }
}

/// A choice about how the figures are calculated.
fn setting(
    editor: PlanDraft,
    label: &'static str,
    info: &'static str,
    get: fn(&Assumptions) -> bool,
    set: fn(&mut Assumptions, bool),
) -> impl IntoView {
    let draft = editor.draft;
    view! {
        <div class="setting">
            <label class="checkbox">
                <input type="checkbox"
                    prop:checked=move || draft.with(|p| get(&p.assumptions))
                    on:change=move |ev| draft.update(|p| set(&mut p.assumptions, event_target_checked(&ev))) />
                {label}
            </label>
            <Info about=label>{info}</Info>
        </div>
    }
}

#[component]
fn CalculationSettings(editor: PlanDraft) -> impl IntoView {
    view! {
        <fieldset class="form-group">
            <legend>{tr("Rechnung", "Calculation")}</legend>
            {setting(editor, tr("Sparraten steigen mit der Inflation", "Savings rise with inflation"),
                tr("Angehakt: Du sparst jedes Jahr um die Inflation mehr, z. B. weil dein Lohn mitwächst. Sonst bleibt der Betrag gleich.", "Ticked: every year you save more, in line with inflation, e.g. because your salary rises, too. Otherwise the amount stays the same."),
                |a| a.contributions_grow_with_inflation, |a, v| a.contributions_grow_with_inflation = v)}
            {setting(editor, tr("Notgroschen wächst mit der Inflation", "Emergency fund grows with inflation"),
                tr("Angehakt: Du füllst den Notgroschen jedes Jahr auf, damit er gleich viel wert bleibt. Was der Zins nicht bringt, \
                 zählt als Sparen, zusätzlich zu deinen Sparraten. Auf die Rente hat das keinen Einfluss.", "Ticked: you top up the emergency fund every year so that it keeps its value. What the interest does not bring counts as saving, in addition to your savings. It does not affect the pension."),
                |a| a.emergency_fund_grows_with_inflation, |a, v| a.emergency_fund_grows_with_inflation = v)}
        </fieldset>
    }
}

/// One point per line: see `.info__text` in styles.css.
fn return_info() -> &'static str {
    tr(
        "Dein Base Case: was du pro Jahr über viele Jahre realistisch erwartest, mit Zinseszins (CAGR), weder vorsichtig noch optimistisch. Den Bear und den Bull Case rechnet die App selbst, je nach Einstufung der Anlage.\n\n\
        Bei einer Prognose, zum Beispiel einer Bank, achte darauf:\n\
        • Vor Inflation (nominal): Ist sie «real», zähl die Inflation dazu.\n\
        • In Franken: Prognosen in Dollar sind für dich oft zu hoch.\n\
        • Vor Kosten: Trag sie im Feld daneben ein. Sind sie schon abgezogen, lass es leer.\n\
        • «Annualisiert», «geometrisch» oder «CAGR» passt direkt. Der einfache Durchschnitt der Jahre («arithmetisch») ist zu hoch: bei Aktien um rund 1 Prozentpunkt, bei Krypto um viel mehr.",
        "Your base case: what you realistically expect per year over many years, with compound interest (CAGR), neither careful nor optimistic. The app calculates the bear and the bull case itself, depending on the type of investment.\n\n\
        With a forecast, for example from a bank, check this:\n\
        • Before inflation (nominal): if it is “real”, add the inflation.\n\
        • In francs: forecasts in dollars are often too high for you.\n\
        • Before costs: enter them in the field next to it. If they are deducted already, leave it empty.\n\
        • “Annualised”, “geometric” or “CAGR” fits directly. The simple average of the years (“arithmetic”) is too high: by about 1 percentage point for stocks, by much more for crypto.",
    )
}

fn costs_info() -> &'static str {
    tr(
        "Was Fonds, Depot und Verwaltung pro Jahr kosten, in Prozent deines Geldes. Die App zieht es jedes Jahr von der Rendite ab.\n\n\
        • Fonds oder ETF: die TER aus dem Factsheet.\n\
        • Depotgebühr, wenn sie in Prozent verrechnet wird: zähl sie dazu.\n\
        • Säule 3a: die Gesamtkosten des Anbieters.\n\
        • Leer: keine Kosten, oder sie sind bei der Rendite schon abgezogen.\n\n\
        Einmalige Kosten wie Kaufgebühren und Steuern gehören nicht dazu.",
        "What fund, securities account and management cost per year, in percent of your money. The app deducts it from the return every year.\n\n\
        • Fund or ETF: the TER from the factsheet.\n\
        • Custody fee, if it is charged in percent: add it.\n\
        • Pillar 3a: the total costs of the provider.\n\
        • Empty: no costs, or they are deducted from the return already.\n\n\
        One-off costs like buying fees and taxes do not belong here.",
    )
}

fn contribution_day_info() -> &'static str {
    tr(
        "Der Tag im Monat, an dem deine Einzahlung ankommt, 1 bis 31. Ab diesem Tag zählt sie \
    im laufenden Monat als einbezahlt und nicht als Gewinn; dein «Stand heute» sollte sie dann enthalten. Leer: Der laufende \
    Monat zählt erst, wenn er vorbei ist.",
        "The day of the month on which your payment arrives, 1 to 31. From this day on it counts as paid in for the current month and not as a gain; your “Balance today” should then include it. Empty: the current month only counts once it is over.",
    )
}

/// One asset of the plan, for the inputs that read and change it.
#[derive(Clone, Copy)]
struct AssetHandle {
    editor: PlanDraft,
    id: StoredValue<String>,
    index: Memo<Option<usize>>,
}

impl AssetHandle {
    fn new(editor: PlanDraft, id: String) -> Self {
        let id = StoredValue::new(id);
        let index =
            Memo::new(move |_| editor.draft.with(|p| id.with_value(|id| p.assets.iter().position(|a| a.id == *id))));
        AssetHandle { editor, id, index }
    }

    /// What `get` finds in the asset; None once the asset is gone.
    fn with<T>(self, get: impl FnOnce(&Asset) -> T) -> Option<T> {
        self.editor.draft.with(|p| self.id.with_value(|id| p.assets.iter().find(|a| a.id == *id)).map(get))
    }

    fn update(self, change: impl FnOnce(&mut Asset)) {
        self.editor.draft.update(|p| {
            if let Some(asset) = self.id.with_value(|id| asset_mut(p, id)) {
                change(asset);
            }
        });
    }

    fn path(self, field: &'static str) -> Signal<Option<String>> {
        Signal::derive(move || Some(format!("assets.{}.{field}", self.index.get()?)))
    }

    fn error(self, field: &'static str) -> Signal<Option<String>> {
        let path = self.path(field);
        Signal::derive(move || {
            let path = path.get()?;
            self.editor.issues.with(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
        })
    }

    fn read(self, get: fn(&Asset) -> Option<f64>) -> Signal<Option<f64>> {
        Signal::derive(move || self.with(get).flatten())
    }

    fn write(self, set: fn(&mut Asset, Option<f64>)) -> Callback<Option<f64>> {
        Callback::new(move |v| self.update(|a| set(a, v)))
    }

    /// Whether a validation path is one of the fields behind «Bearbeiten»; the balance is always there.
    fn is_detail(self, path: &str) -> bool {
        self.index
            .get()
            .is_some_and(|index| path.strip_prefix(&format!("assets.{index}.")).is_some_and(|field| field != "balance"))
    }
}

/// Whether the fields behind a «Bearbeiten» show, and whether one of them is invalid. They open
/// by themselves for a field that is invalid or that a notice leads to.
fn editing_state(
    editor: PlanDraft,
    open: bool,
    is_inside: impl Fn(&str) -> bool + Copy + Send + Sync + 'static,
) -> (RwSignal<bool>, Memo<bool>) {
    let editing = RwSignal::new(open);
    let invalid = Memo::new(move |_| editor.issues.with(|issues| issues.iter().any(|i| is_inside(&i.path))));
    Effect::new(move |_| {
        let asked_for = editor.show_field.with(|path| path.as_deref().is_some_and(is_inside));
        if invalid.get() || asked_for {
            editing.set(true);
        }
    });
    (editing, invalid)
}

/// «Bearbeiten», and «Fertig» while the fields show. An invalid field keeps them open, so it is never hidden.
#[component]
fn EditButton(#[prop(into)] about: Signal<String>, editing: RwSignal<bool>, invalid: Memo<bool>) -> impl IntoView {
    let label = move || if editing.get() { tr("Fertig", "Done") } else { tr("Bearbeiten", "Edit") };
    view! {
        <button type="button" class="button edit-button"
            aria-label=move || format!("{}: {}", about.get(), label())
            aria-expanded=move || editing.get().to_string()
            disabled=move || editing.get() && invalid.get()
            on:click=move |_| editing.update(|e| *e = !*e)>
            {label}
        </button>
    }
}

/// What is entered behind «Bearbeiten», in one line.
fn asset_line(asset: &Asset, fixed: bool, working: bool) -> String {
    let mut parts = Vec::new();
    if !fixed && asset.name.trim() != asset.category.label() {
        parts.push(asset.category.label().to_owned());
    }
    if working && asset.monthly_contribution.is_finite() && asset.monthly_contribution != 0.0 {
        let day = asset
            .contribution_day
            .filter(|d| d.is_finite())
            .map(|d| trf!(" am {d}.", " on day {d}"))
            .unwrap_or_default();
        parts.push(trf!("{} pro Monat{day}", "{} per month{day}", format_chf(asset.monthly_contribution)));
    }
    if let (Some(units), Some(coin)) = (asset.units.filter(|u| u.is_finite()), coin_of(&asset.name)) {
        parts.push(format!("{units} {coin}"));
    }
    parts.push(trf!("Rendite {}", "Return {}", rate_text(asset.expected_return)));
    if let Some(costs) = asset.costs.filter(|costs| *costs > 0.0) {
        parts.push(trf!("Kosten {}", "Costs {}", format_costs(costs)));
    }
    parts.join(" · ")
}

/// An asset: its balance is always there to update, everything else shows as text until «Bearbeiten».
#[component]
fn AssetRow(editor: PlanDraft, id: String) -> impl IntoView {
    // The emergency fund is a fixed part of the plan: no name, category, price or removing.
    let fixed = editor.draft.with_untracked(|p| emergency_fund_id(p) == Some(id.as_str()));
    let asset = AssetHandle::new(editor, id);
    let (editing, invalid) = editing_state(editor, false, move |path| asset.is_detail(path));
    let name = Signal::derive(move || {
        if fixed {
            return shown_name(EMERGENCY_FUND_NAME).to_owned();
        }
        let name = asset.with(|a| a.name.trim().to_owned()).unwrap_or_default();
        if name.is_empty() { tr("Anlage ohne Name", "Investment without a name").to_owned() } else { name }
    });
    let working = Memo::new(move |_| editor.draft.with(|p| !p.assumptions.is_retired()));
    view! {
        <div class="asset-row" role="group" aria-label=move || name.get()>
            <div class="asset-row__head">
                <div class="asset-row__title">
                    <h4>
                        {move || name.get()}
                        {fixed.then(|| view! {
                            <Info about=shown_name(EMERGENCY_FUND_NAME)>
                                {tr("Dein Polster für Unvorhergesehenes, zum Beispiel auf einem Sparkonto. Es bleibt auch im Alter stehen: Die ", "Your cushion for the unexpected, for example in a savings account. It stays untouched in old age, too: the ")}
                                {tr("Rente rechnet ohne den Notgroschen und andere Liquidität. Hast du keinen, lass den Stand auf 0. Weiteres Geld ", "pension is calculated without the emergency fund and other cash. If you have none, leave the balance at 0. You enter other money ")}
                                {tr("auf Konten erfasst du als eigene Anlage mit der Kategorie «Liquidität».", "in accounts as an investment of its own with the category “Cash”.")}
                            </Info>
                        })}
                    </h4>
                    <p>{move || asset.with(|a| asset_line(a, fixed, working.get()))}</p>
                </div>
                <NumberField label=tr("Stand heute", "Balance today") unit="CHF" value=asset.read(|a| Some(a.balance))
                    error=asset.error("balance") path=asset.path("balance")
                    on_change=asset.write(|a, v| a.balance = v.unwrap_or(f64::NAN)) />
                <EditButton about=name editing invalid />
            </div>
            {(!fixed).then(|| view! { <CoinPrice asset /> })}
            <Show when=move || editing.get()>
                <AssetDetails asset fixed working />
            </Show>
        </div>
    }
}

/// Asks for the price of a coin and sets the balance with it, for those with a number of units.
/// Only when asked: nothing leaves the app by itself, and the plan does not change unnoticed.
#[component]
fn CoinPrice(asset: AssetHandle) -> impl IntoView {
    let coin = Memo::new(move |_| asset.with(|a| coin_of(&a.name).filter(|_| a.units.is_some())).flatten());
    let asking = RwSignal::new(false);
    let message = RwSignal::new(String::new());
    let ask = move |_| {
        let Some(coin) = coin.get_untracked() else { return };
        asking.set(true);
        message.set(String::new());
        spawn_local(async move {
            let price = fetch_coin_price(coin).await;
            // The row may be gone or about another coin by now.
            if coin_now(asset) != Some(coin) {
                asking.try_set(false);
                return;
            }
            asking.set(false);
            message.set(match price {
                Ok(price) => {
                    asset.update(|a| {
                        a.unit_price = Some(price);
                        value_units(a);
                    });
                    trf!("1 {coin} = CHF {}, von Coinbase", "1 {coin} = CHF {}, from Coinbase", format_price(price))
                }
                Err(text) => text.to_owned(),
            });
        });
    };
    view! {
        <Show when=move || coin.get().is_some()>
            <div class="asset-row__price">
                <button type="button" class="button" disabled=move || asking.get() on:click=ask>
                    {move || if asking.get() { tr("Wird abgefragt …", "Asking …") } else { tr("Stand mit aktuellem Kurs", "Balance at current price") }}
                </button>
                <span role="status">{move || message.get()}</span>
            </div>
        </Show>
    }
}

/// The coin of an asset outside of the page's updates; None once the asset is gone.
fn coin_now(asset: AssetHandle) -> Option<&'static str> {
    let id = asset.id.try_get_value()?;
    asset.editor.draft.try_with_untracked(|p| p.assets.iter().find(|a| a.id == id).and_then(|a| coin_of(&a.name)))?
}

/// A common ETF from the list instead of typing its name and costs.
#[component]
fn FundSelect(asset: AssetHandle) -> impl IntoView {
    let chosen = Memo::new(move |_| asset.with(Fund::of).flatten().map(|f| f.isin));
    let offered = Memo::new(move |_| {
        asset.with(|a| a.category != AssetCategory::Cash && !is_crypto_name(&a.name)).unwrap_or_default()
    });
    view! {
        <Show when=move || offered.get()>
            <div class="field asset-row__fund">
                <span class="field__label">
                    {tr("ETF aus der Liste", "ETF from the list")}
                    <Info about=tr("ETF aus der Liste", "ETF from the list")>
                        {tr("Füllt Name, Kosten und Einstufung aus. Die Rendite trägst du selbst ein. Die Liste zeigt verbreitete ETFs und ist keine Empfehlung. Fehlt deiner, gib ihn von Hand ein.", "Fills in name, costs and classification. You enter the return yourself. The list shows common ETFs and is not a recommendation. If yours is missing, enter it by hand.")}
                    </Info>
                </span>
                <select aria-label=tr("ETF aus der Liste", "ETF from the list") on:change=move |ev| {
                    if let Some(fund) = Fund::from_isin(&event_target_value(&ev)) {
                        asset.update(|a| fund.apply(a));
                    }
                }>
                    <option value="" disabled=move || chosen.get().is_some() prop:selected=move || chosen.get().is_none()>
                        {tr("Auswählen …", "Choose …")}
                    </option>
                    {FundKind::ALL.map(|kind| view! {
                        <optgroup label=kind.label()>
                            {FUNDS.iter().filter(|f| f.kind == kind).map(|f| view! {
                                <option value=f.isin prop:selected=move || chosen.get() == Some(f.isin)>{f.name}</option>
                            }).collect_view()}
                        </optgroup>
                    }).collect_view()}
                </select>
                {move || chosen.get().and_then(Fund::from_isin).map(|f| view! {
                    <span class="field__hint">
                        {trf!("ISIN {} · TER {}% (Stand {})", "ISIN {} · TER {}% (as of {})", f.isin, f.ter, funds_checked())}
                    </span>
                })}
            </div>
        </Show>
    }
}

/// The fields of an asset that rarely change.
#[component]
fn AssetDetails(asset: AssetHandle, fixed: bool, working: Memo<bool>) -> impl IntoView {
    let draft = asset.editor.draft;
    // Saving and the price at retirement only matter in working life.
    let saving = move || {
        working.get().then(|| {
            view! {
                <NumberField label=tr("Sparen / Monat", "Savings / month") unit="CHF" value=asset.read(|a| Some(a.monthly_contribution))
                    error=asset.error("monthlyContribution") path=asset.path("monthlyContribution")
                    on_change=asset.write(|a, v| a.monthly_contribution = v.unwrap_or(f64::NAN)) />
            }
        })
    };
    // Stays while a day is entered, so an invalid one is never hidden.
    let has_savings = Memo::new(move |_| {
        asset.with(|a| a.monthly_contribution != 0.0 || a.contribution_day.is_some()).unwrap_or_default()
    });
    let contribution_day = move || {
        (working.get() && has_savings.get()).then(|| view! {
            <NumberField label=tr("Einzahlungstag", "Day of payment") optional=true placeholder=tr("z. B. 25", "e.g. 25") info=contribution_day_info()
                value=asset.read(|a| a.contribution_day) error=asset.error("contributionDay") path=asset.path("contributionDay")
                on_change=asset.write(|a, v| a.contribution_day = v) />
        })
    };
    let coin = Memo::new(move |_| asset.with(|a| coin_of(&a.name)).flatten());
    // Stays while a number is entered, so an invalid one is never hidden.
    let has_units = Memo::new(move |_| coin.get().is_some() || asset.with(|a| a.units.is_some()).unwrap_or_default());
    let units = move || {
        has_units.get().then(|| view! {
            <NumberField label=tr("Anzahl", "Number") unit=coin.get().unwrap_or_default() optional=true placeholder=tr("z. B. 0.25", "e.g. 0.25")
                info=tr("Wie viel du davon hast. Dann erscheint der Knopf «Stand mit aktuellem Kurs»: Er fragt den Kurs bei Coinbase ab und rechnet deinen Stand aus. Coinbase sieht dabei deine IP-Adresse und die Währung, aber nicht, wie viel du hast.", "How much of it you have. The button “Balance at current price” then appears: it asks Coinbase for the price and works out your balance. Coinbase sees your IP address and the currency, but not how much you have.")
                value=asset.read(|a| a.units) error=asset.error("units") path=asset.path("units")
                on_change=asset.write(|a, v| {
                    a.units = v;
                    value_units(a);
                }) />
        })
    };
    let price = move || {
        (working.get() || has_units.get()).then(|| view! {
            <NumberField label=tr("Kurs (optional)", "Price (optional)") unit="CHF" optional=true
                    info=tr("Preis pro Stück, z. B. für Bitcoin. Die Auswertung zeigt dann den Kurs bei der Pensionierung.", "Price per unit, e.g. for Bitcoin. The results then show the price at retirement.")
                    value=asset.read(|a| a.unit_price) error=asset.error("unitPrice") path=asset.path("unitPrice")
                    on_change=asset.write(|a, v| {
                        a.unit_price = v;
                        value_units(a);
                    }) />
        })
    };
    let identity = move || {
        view! {
            <label class="field" class:field--invalid=move || asset.error("name").get().is_some()>
                <span class="field__label">{tr("Name", "Name")}</span>
                <input
                    data-path=move || asset.path("name").get()
                    prop:value=move || asset.with(|a| a.name.clone()).unwrap_or_default()
                    on:input=move |ev| {
                        let value = event_target_value(&ev);
                        asset.update(|a| a.name = value);
                    }
                />
            </label>
            <label class="field">
                <span class="field__label">{tr("Kategorie", "Category")}</span>
                <select data-path=move || asset.path("category").get() on:change=move |ev| {
                    if let Some(c) = AssetCategory::from_key(&event_target_value(&ev)) {
                        asset.update(|a| a.category = c);
                    }
                }>
                    {AssetCategory::ALL.into_iter().map(|c| view! {
                        <option value=c.key() prop:selected=move || asset.with(|a| a.category) == Some(c)>{c.label()}</option>
                    }).collect_view()}
                </select>
            </label>
        }
    };
    let risk = Memo::new(move |_| asset.with(|a| (a.chosen_risk(), a.estimated_risk())));
    let remove = move |_| {
        let id = asset.id.get_value();
        if confirm(&remove_asset_question(&draft.get_untracked(), &id)) {
            draft.update(|p| remove_asset(p, &id));
        }
    };
    view! {
        <div class="asset-row__fields">
            {(!fixed).then(|| view! { <FundSelect asset /> })}
            {(!fixed).then(identity)}
            {saving}
            {contribution_day}
            <NumberField label=tr("Rendite p.a.", "Return per year") percent=true info=return_info() value=asset.read(|a| Some(a.expected_return))
                error=asset.error("expectedReturn") path=asset.path("expectedReturn")
                on_change=asset.write(|a, v| a.expected_return = v.unwrap_or(f64::NAN)) />
            {(!fixed).then(|| view! {
                <NumberField label=tr("Kosten p.a.", "Costs per year") percent=true optional=true placeholder=tr("z. B. 0.2", "e.g. 0.2") info=costs_info()
                    value=asset.read(|a| a.costs) error=asset.error("costs") path=asset.path("costs")
                    on_change=asset.write(|a, v| a.costs = v) />
                <RiskField path=asset.path("risk")
                    chosen=Signal::derive(move || risk.get().and_then(|(chosen, _)| chosen))
                    estimate=Signal::derive(move || risk.get().map_or(Risk::Account, |(_, estimate)| estimate))
                    on_change=move |chosen| asset.update(|a| a.risk = chosen) />
                {units}
                {price}
                <button type="button" class="button button--ghost button--danger asset-row__remove" on:click=remove>
                    {tr("Anlage entfernen", "Remove investment")}
                </button>
            })}
        </div>
    }
}

#[component]
fn AssetsSection(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    // A new asset opens with its name ready to be entered.
    let add = move |_| {
        draft.update(add_asset);
        let index = draft.with_untracked(|p| p.assets.len() - 1);
        editor.show_field.set(Some(format!("assets.{index}.name")));
    };
    view! {
        <div class="asset-list">
            <For
                each=move || draft.with(|p| {
                    // The emergency fund first, as in the wizard.
                    let mut ids: Vec<_> = p.assets.iter().map(|a| a.id.clone()).collect();
                    let fund = emergency_fund_id(p);
                    ids.sort_by_key(|id| Some(id.as_str()) != fund);
                    ids
                })
                key=|id| id.clone()
                children=move |id| view! { <AssetRow editor id /> }
            />
            {move || draft.with(|p| p.pillar3a_excess().filter(|_| !p.assumptions.is_retired()).map(|excess| view! {
                <p class="form-note" role="status">
                    {tr("In die Säule 3a sind ", "You plan to pay ")} {format_amount(p.pillar3a_yearly_contribution())} {tr(" pro Jahr geplant, ", " per year into the pillar 3a, ")}
                    {format_amount(excess)}
                    {if p.assumptions.without_pension_fund {
                        tr(" mehr als dein Maximum ohne Pensionskasse von ", "more than your maximum without a pension fund of ")
                    } else {
                        tr(" mehr als das Maximum mit Pensionskasse von ", "more than the maximum with a pension fund of ")
                    }}
                    {format_amount(p.pillar3a_max_yearly())}
                    {tr(". Mehr lässt sich nicht einzahlen: Senke die Sparrate oder spare den Rest frei an.", ". You cannot pay in more: lower the savings or invest the rest freely.")}
                </p>
            }))}
            <button type="button" class="button" on:click=add>{tr("+ Anlage hinzufügen", "+ Add investment")}</button>
        </div>
    }
}

/// The question before removing an asset, saying how many recorded years go with it.
fn remove_asset_question(plan: &FinancialPlan, id: &str) -> String {
    let name = plan.assets.iter().find(|a| a.id == id).map(|a| a.name.trim()).unwrap_or_default();
    let name = if name.is_empty() { tr("Diese Anlage", "This investment") } else { name };
    let years = plan
        .history
        .iter()
        .filter(|s| [&s.balances, &s.contributions].iter().any(|m| m.get(id).is_some_and(|v| *v != 0.0)))
        .count();
    match years {
        0 => trf!("«{name}» entfernen?", "Remove “{name}”?"),
        1 => trf!(
            "«{name}» entfernen? Auch die Werte in der Historie (1 Jahr) werden gelöscht.",
            "Remove “{name}”? The values in the history (1 year) will be deleted, too."
        ),
        n => trf!(
            "«{name}» entfernen? Auch die Werte in der Historie ({n} Jahre) werden gelöscht.",
            "Remove “{name}”? The values in the history ({n} years) will be deleted, too."
        ),
    }
}

fn asset_ids(plan: &FinancialPlan) -> Vec<(String, String)> {
    plan.assets.iter().map(|a| (a.id.clone(), shown_name(&a.name).to_owned())).collect()
}

/// What was paid in during a year; negative amounts were taken out.
fn contribution_text(amount: f64) -> String {
    if amount < 0.0 {
        trf!("{} entnommen", "{} withdrawn", format_chf(-amount))
    } else {
        trf!("{} eingezahlt", "{} paid in", format_chf(amount))
    }
}

/// An asset in a recorded year: text, and fields while the year is edited.
#[component]
fn HistoryCell(editor: PlanDraft, year: i32, asset_id: String, editing: RwSignal<bool>) -> impl IntoView {
    let draft = editor.draft;
    let index = Memo::new(move |_| draft.with(|p| p.history.iter().position(|s| s.year == year)));
    let label = {
        let asset_id = asset_id.clone();
        move || {
            draft.with(|p| {
                let name = p
                    .assets
                    .iter()
                    .find(|a| a.id == asset_id)
                    .map(|a| shown_name(a.name.trim()).to_owned())
                    .unwrap_or_default();
                if name.is_empty() { tr("Anlage ohne Name", "Investment without a name").to_owned() } else { name }
            })
        }
    };
    let field_path = {
        let asset_id = asset_id.clone();
        move |field: &'static str| {
            let asset_id = asset_id.clone();
            Signal::derive(move || Some(format!("history.{}.{field}.{asset_id}", index.get()?)))
        }
    };
    let field_error = {
        let field_path = field_path.clone();
        move |field: &'static str| {
            let path = field_path(field);
            Signal::derive(move || {
                let path = path.get()?;
                editor.issues.with(|issues| issues.iter().find(|i| i.path == path).map(|i| i.message.clone()))
            })
        }
    };
    let value_of = {
        let asset_id = asset_id.clone();
        move |balances: bool| {
            let asset_id = asset_id.clone();
            Signal::derive(move || {
                draft.with(|p| {
                    let snapshot = p.history.iter().find(|s| s.year == year)?;
                    let amounts = if balances { &snapshot.balances } else { &snapshot.contributions };
                    Some(amounts.get(&asset_id).copied().unwrap_or(0.0))
                })
            })
        }
    };
    let (balance, contribution) = (value_of(true), value_of(false));
    let text = move || {
        view! {
            {move || format_chf(balance.get().unwrap_or(0.0))}
            <span class="cell-detail">{move || contribution_text(contribution.get().unwrap_or(0.0))}</span>
        }
    };
    let fields = move || {
        let id_balance = asset_id.clone();
        let id_contribution = asset_id.clone();
        view! {
            <div class="history-cell">
                <NumberField label=tr("Stand Ende Jahr", "Balance at end of year") unit="CHF" value=balance error=field_error("balances") path=field_path("balances")
                    on_change={move |v: Option<f64>| draft.update(|p| set_snapshot_balance(p, year, &id_balance, v.unwrap_or(f64::NAN)))} />
                <NumberField label=tr("Eingezahlt", "Paid in") unit="CHF" value=contribution error=field_error("contributions") path=field_path("contributions")
                    on_change={move |v: Option<f64>| draft.update(|p| set_snapshot_contribution(p, year, &id_contribution, v.unwrap_or(f64::NAN)))} />
            </div>
        }
    };
    view! {
        <td data-label=label>
            {move || if editing.get() { fields().into_any() } else { text().into_any() }}
        </td>
    }
}

/// A recorded year: text until «Bearbeiten», as it rarely changes once entered.
#[component]
fn HistoryRow(editor: PlanDraft, year: i32) -> impl IntoView {
    let draft = editor.draft;
    let index = Memo::new(move |_| draft.with(|p| p.history.iter().position(|s| s.year == year)));
    let (editing, invalid) = editing_state(editor, false, move |path| {
        index.get().is_some_and(|index| path.starts_with(&format!("history.{index}.")))
    });
    let remove = move |_| {
        if confirm(&trf!(
            "Die Werte von {year} aus der Historie löschen?",
            "Delete the values of {year} from the history?"
        )) {
            draft.update(|p| remove_snapshot(p, year));
        }
    };
    view! {
        <tr>
            <td class="history-table__year">{year}</td>
            <For
                each=move || draft.with(|p| p.assets.iter().map(|a| a.id.clone()).collect::<Vec<_>>())
                key=|id| id.clone()
                children=move |asset_id| view! { <HistoryCell editor year asset_id editing /> }
            />
            <td class="history-table__actions">
                <div class="history-actions">
                    <Show when=move || editing.get()>
                        <button type="button" class="button button--ghost button--danger" on:click=remove>{tr("Entfernen", "Remove")}</button>
                    </Show>
                    <EditButton about=year.to_string() editing invalid />
                </div>
            </td>
        </tr>
    }
}

#[component]
fn HistorySection(editor: PlanDraft) -> impl IntoView {
    let draft = editor.draft;
    let current_year = move || draft.with(|p| p.assumptions.current_year());
    let past_year = move || draft.with(next_past_year);
    let assets = move || draft.with(asset_ids);
    // A new year opens with its first balance ready to be entered.
    let add = move |_| {
        let year = draft.with_untracked(next_past_year);
        draft.update(add_past_year);
        let first = draft.with_untracked(|p| {
            let index = p.history.iter().position(|s| s.year == year)?;
            Some(format!("history.{index}.balances.{}", p.assets.first()?.id))
        });
        editor.show_field.set(first);
    };

    view! {
        <div>
            // The years ascend: an earlier one appears right below its button, the closed one above the other.
            <div class="button-row history-add">
                <button type="button" class="button" on:click=add>
                    {tr("+ Jahr ", "+ Add year ")} {past_year} {tr(" hinzufügen", "")}
                </button>
            </div>
            <div class="table-scroll">
                <table class="table history-table">
                    <thead>
                        <tr>
                            <th>{tr("Jahr", "Year")}</th>
                            <For each=assets key=|a| a.clone() children=|(_, name)| view! { <th>{name}</th> } />
                            <th></th>
                        </tr>
                    </thead>
                    <tbody>
                        <For
                            each=move || draft.with(|p| p.history.iter().map(|s| s.year).collect::<Vec<_>>())
                            key=|year| *year
                            children=move |year| view! { <HistoryRow editor year /> }
                        />
                    </tbody>
                </table>
            </div>
            <div class="button-row history-close">
                <button type="button" class="button" on:click=move |_| editor.closing_year.set(true)>
                    {tr("Jahr ", "Close the year ")} {current_year} {tr(" abschliessen …", " …")}
                </button>
            </div>
        </div>
    }
}

/// The assets first: their balances are what changes often.
#[component]
pub fn PlanForm(editor: PlanDraft) -> impl IntoView {
    view! {
        <section class="card">
            <h2>{tr("Anlagen", "Investments")}</h2>
            <AssetsSection editor />
        </section>
        <section class="card">
            <AssumptionsSection editor />
        </section>
    }
}

/// The recorded years, below the returns computed from them.
#[component]
pub fn HistoryCard(editor: PlanDraft) -> impl IntoView {
    view! {
        <section class="card">
            <h2>
                {tr("Historie", "History")}
                <Info about=tr("Historie", "History")>
                    {tr("Tatsächliche Werte vergangener Jahre: Stand am Jahresende und im Jahr eingezahlter Betrag (Entnahmen ", "Actual values of past years: the balance at the end of the year and the amount paid in during the year (withdrawals ")}
                    {tr("negativ). Daraus ergibt sich die erzielte Rendite. «Jahr abschliessen» fragt die Stände am 31.12. und ", "as negative amounts). They give the actual return. “Close the year” asks for the balances on 31.12. and ")}
                    {tr("die Einzahlungen ab und wechselt ins Folgejahr.", "the payments in and moves on to the next year.")}
                </Info>
            </h2>
            <HistorySection editor />
        </section>
    }
}
