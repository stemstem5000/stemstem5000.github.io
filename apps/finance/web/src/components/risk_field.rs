//! «Einstufung»: what kind of investment it is, recognised automatically until someone chooses.

use finanzapp_core::Risk;
use leptos::prelude::*;
use spaces_core::lang::tr;
use spaces_core::trf;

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
    let consequence = move || match risk().crash_loss() {
        0.0 => tr("Verliert auch in einem Crash nichts.", "Loses nothing, even in a crash.").to_owned(),
        loss => trf!("Verlust im Crash {:.0}%.", "Loss in a crash {:.0}%.", loss * 100.0),
    };
    view! {
        <div class="field">
            <span class="field__label">
                {tr("Einstufung", "Type")}
                <Info about=tr("Einstufung", "Type")>
                    {tr("Was für eine Anlage ist das, und wie stark schwankt sie? Danach richten sich Bear und Bull Case und die ", "What kind of investment is it, and how much does it go up and down? The bear and bull case and the ")}
                    {tr("Belastungsproben. Krypto erkennt die App am Namen, zum Beispiel «Bitcoin» oder ", "single events depend on it. The app recognises crypto by its name, for example “Bitcoin” or ")}
                    {tr("«ETH», den Rest schätzt sie aus der Rendite. Einzelne Aktien wählst du selbst.", "“ETH”, and estimates the rest from the return. You choose single stocks yourself.")}
                </Info>
            </span>
            <select aria-label=tr("Einstufung", "Type") data-path=move || path.get()
                on:change=move |ev| on_change.run(Risk::from_key(&event_target_value(&ev)))>
                <option value="" prop:selected=move || chosen.get().is_none()>
                    {tr("Automatisch: ", "Automatic: ")} {move || estimate.get().label()}
                </option>
                {Risk::ALL.into_iter().map(|r| view! {
                    <option value=r.key() prop:selected=move || chosen.get() == Some(r)>{r.label()}</option>
                }).collect_view()}
            </select>
            <span class="field__hint">{consequence}</span>
        </div>
    }
}
