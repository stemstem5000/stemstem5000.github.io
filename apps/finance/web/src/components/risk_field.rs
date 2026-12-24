//! «Einstufung»: what kind of investment it is, recognised automatically until someone chooses.

use finanzapp_core::Risk;
use leptos::prelude::*;

use super::info::Info;

#[component]
pub fn RiskField(
    #[prop(into)] chosen: Signal<Option<Risk>>,
    /// What applies without a choice.
    #[prop(into)]
    estimate: Signal<Risk>,
    #[prop(into)] on_change: Callback<Option<Risk>>,
    /// The field's path in validation messages.
    #[prop(into, optional)]
    path: MaybeProp<String>,
) -> impl IntoView {
    let risk = move || chosen.get().unwrap_or_else(|| estimate.get());
    let consequence = move || {
        let percent = |loss: f64| format!("{:.0}%", loss * 100.0);
        match risk() {
            Risk::Account => "Verliert auch in einem Crash nichts.".to_owned(),
            Risk::Crypto => {
                format!("Verlust im Crash {}, im Extremfall alles.", percent(Risk::Crypto.crash_loss()))
            }
            risk => format!(
                "Verlust im Crash {}, im Extremfall {}.",
                percent(risk.crash_loss()),
                percent(risk.century_crash_loss())
            ),
        }
    };
    view! {
        <div class="field risk-field">
            <span class="field__label">
                "Einstufung"
                <Info about="Einstufung">
                    "Was für eine Anlage ist das, und wie stark schwankt sie? Danach richten sich Bear und Bull Case, die "
                    "Belastungsproben und die Extremereignisse. Krypto erkennt die App am Namen, zum Beispiel «Bitcoin» oder "
                    "«ETH», den Rest schätzt sie aus der Rendite. Einzelne Aktien wählst du selbst."
                </Info>
            </span>
            <select aria-label="Einstufung" data-path=move || path.get()
                on:change=move |ev| on_change.run(Risk::from_key(&event_target_value(&ev)))>
                <option value="" prop:selected=move || chosen.get().is_none()>
                    "Automatisch: " {move || estimate.get().label()}
                </option>
                {Risk::ALL.into_iter().map(|r| view! {
                    <option value=r.key() prop:selected=move || chosen.get() == Some(r)>{r.label()}</option>
                }).collect_view()}
            </select>
            <span class="field__hint">{consequence}</span>
        </div>
    }
}
