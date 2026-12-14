//! What every part of the editor shares, whichever mode the plan is kept in:
//! the plan being edited, its validation, today, and the «step finished» signal.

use leptos::prelude::*;
use mahlzeiten_core::{IsoDate, MealPlan, ValidationIssue, ValidationResult};

#[derive(Clone, Copy)]
pub struct PlanCtx {
    /// The draft of the open plan; changing it is editing.
    pub plan: RwSignal<MealPlan>,
    pub validation: Memo<ValidationResult>,
    pub today: RwSignal<IsoDate>,
    /// A step of editing is finished, e.g. a dialog was closed: the shared mode
    /// then saves soon instead of waiting for the edits to rest. The local mode
    /// saves by hand and ignores it.
    step_done: Option<Callback<()>>,
}

impl PlanCtx {
    pub fn new(
        plan: RwSignal<MealPlan>,
        validation: Memo<ValidationResult>,
        today: RwSignal<IsoDate>,
        step_done: Option<Callback<()>>,
    ) -> Self {
        PlanCtx { plan, validation, today, step_done }
    }

    pub fn edit(&self, change: impl FnOnce(&mut MealPlan)) {
        self.plan.update(change);
    }

    /// An edit that is a finished step of its own (a click in the plan, a changed setting).
    pub fn edit_step(&self, change: impl FnOnce(&mut MealPlan)) {
        self.edit(change);
        self.step_done();
    }

    pub fn step_done(&self) {
        if let Some(callback) = self.step_done {
            callback.run(());
        }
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
