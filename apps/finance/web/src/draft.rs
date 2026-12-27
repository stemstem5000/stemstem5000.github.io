//! The plan being edited, as the inputs and the figures see it, whether it
//! lives in a file on this device or online in an encrypted space.

use finanzapp_core::{FinancialPlan, ValidationIssue, ValidationResult, evaluate_plan, validate_plan};
use leptos::prelude::*;

use crate::browser::today;
use crate::editor::Evaluated;

#[derive(Clone, Copy)]
pub struct PlanDraft {
    pub draft: RwSignal<FinancialPlan>,
    pub validation: Memo<ValidationResult>,
    pub issues: Memo<Vec<ValidationIssue>>,
    /// While the draft is invalid, the figures of the last valid state.
    pub evaluated: Memo<Evaluated>,
    /// Whether the year-end closing dialog is open.
    pub closing_year: RwSignal<bool>,
    /// A field to lead to, by its validation path.
    pub show_field: RwSignal<Option<String>>,
    /// Leads to «Risiko», from the overview.
    pub show_risk: RwSignal<bool>,
}

impl PlanDraft {
    /// `fallback` is shown until the draft is valid for the first time.
    pub fn new(draft: RwSignal<FinancialPlan>, fallback: FinancialPlan) -> Self {
        let validation: Memo<ValidationResult> = Memo::new(move |_| draft.with(validate_plan));
        let issues = Memo::new(move |_| validation.with(|r| r.as_ref().err().cloned().unwrap_or_default()));
        let evaluated = Memo::new(move |previous: Option<&Evaluated>| match validation.get() {
            Ok(plan) => {
                let evaluation = evaluate_plan(&plan, today());
                (plan, evaluation)
            }
            Err(_) => previous.cloned().unwrap_or_else(|| {
                let evaluation = evaluate_plan(&fallback, today());
                (fallback.clone(), evaluation)
            }),
        });
        PlanDraft {
            draft,
            validation,
            issues,
            evaluated,
            closing_year: RwSignal::new(false),
            show_field: RwSignal::new(None),
            show_risk: RwSignal::new(false),
        }
    }
}
