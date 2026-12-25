//! What every part of the editor shares, whichever mode the plan is kept in:
//! the plan being edited, its validation and today.

use leptos::prelude::*;
use mahlzeiten_core::{IsoDate, MealPlan, ValidationIssue, ValidationResult};

#[derive(Clone, Copy)]
pub struct PlanCtx {
    /// The draft of the open plan; changing it is editing.
    pub plan: RwSignal<MealPlan>,
    pub validation: Memo<ValidationResult>,
    pub today: RwSignal<IsoDate>,
}

impl PlanCtx {
    pub fn new(
        plan: RwSignal<MealPlan>,
        validation: Memo<ValidationResult>,
        today: RwSignal<IsoDate>,
    ) -> Self {
        PlanCtx { plan, validation, today }
    }

    pub fn edit(&self, change: impl FnOnce(&mut MealPlan)) {
        self.plan.update(change);
    }

    pub fn issues(&self) -> Vec<ValidationIssue> {
        self.validation.with(|v| v.as_ref().err().cloned().unwrap_or_default())
    }

    pub fn is_valid_untracked(&self) -> bool {
        self.validation.with_untracked(Result::is_ok)
    }
}

pub fn use_plan() -> PlanCtx {
    expect_context::<PlanCtx>()
}
