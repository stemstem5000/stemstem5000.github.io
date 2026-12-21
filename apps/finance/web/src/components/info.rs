//! A section that is folded until someone opens it. The info symbol is shared by all apps.

use leptos::prelude::*;
pub use spaces_web::components::info::Info;

/// Folded details. `open` lives outside, so the section stays as it is when its content changes.
#[component]
pub fn More(
    title: &'static str,
    /// What is inside, in a few words, so nothing important is hidden.
    #[prop(into)]
    detail: Signal<String>,
    open: RwSignal<bool>,
    children: Children,
) -> impl IntoView {
    view! {
        <details class="more" prop:open=move || open.get()
            on:toggle=move |ev| open.set(event_target::<web_sys::Element>(&ev).has_attribute("open"))>
            <summary>
                <span class="more__title">{title}</span>
                <span class="more__detail">{move || detail.get()}</span>
            </summary>
            <div class="more__content">{children()}</div>
        </details>
    }
}
