//! The budget being edited, as the inputs and the overview see it, whether it
//! lives in a local file or in a shared space.

use budget_core::{Budget, BudgetEvaluation, ValidationIssue, ValidationResult, evaluate_budget};
use leptos::prelude::*;

#[derive(Clone, Copy)]
pub struct BudgetDraft {
    pub draft: RwSignal<Budget>,
    pub issues: Memo<Vec<ValidationIssue>>,
    /// While the draft is invalid, the figures of the last valid state.
    pub evaluation: Memo<BudgetEvaluation>,
}

impl BudgetDraft {
    pub fn new(
        draft: RwSignal<Budget>,
        validation: Memo<ValidationResult>,
        fallback: Budget,
    ) -> Self {
        let issues = Memo::new(move |_| validation.with(|r| r.as_ref().err().cloned().unwrap_or_default()));
        let evaluation = Memo::new(move |previous: Option<&BudgetEvaluation>| match validation.get() {
            Ok(budget) => evaluate_budget(&budget),
            Err(_) => previous.cloned().unwrap_or_else(|| evaluate_budget(&fallback)),
        });
        BudgetDraft { draft, issues, evaluation }
    }

    pub fn edit(&self, change: impl FnOnce(&mut Budget)) {
        self.draft.update(change);
    }
}
