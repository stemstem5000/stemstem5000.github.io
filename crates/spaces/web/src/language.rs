//! The language of the apps: chosen in the settings for all of them, kept on this device.
//! Without a choice it is German if the browser speaks German, otherwise English.

use leptos::prelude::*;
use spaces_core::lang::{Lang, lang, set_lang, tr};

use crate::browser::{load_setting, store_setting, window};
use crate::config::{SpaceApp, app};

/// Not under the app's own prefix: one choice for all apps.
const LANGUAGE_KEY: &str = "spaces:language";

/// Sets the language for the running app, before it shows anything.
pub(crate) fn start_language(app: &SpaceApp) {
    let chosen = load_setting(LANGUAGE_KEY).as_deref().and_then(Lang::from_code);
    let wanted = chosen.unwrap_or_else(|| Lang::of_browser(&window().navigator().language().unwrap_or_default()));
    set_lang(if app.english.is_some() { wanted } else { Lang::German });
    // For screen readers and hyphenation, and for the note about a new version (update.js).
    let Some(document) = window().document() else { return };
    if lang() == Lang::English && document.title() == app.title {
        document.set_title(app.title());
    }
    if let Some(root) = document.document_element() {
        let _ = root.set_attribute("lang", if lang() == Lang::German { "de-CH" } else { "en" });
    }
}

/// In the settings: German or English. The page starts anew in the chosen language.
#[component]
pub fn LanguageCard() -> impl IntoView {
    let failed = RwSignal::new(false);
    let choose = move |wanted: Lang| {
        if wanted == lang() {
            return;
        }
        if store_setting(LANGUAGE_KEY, wanted.code()) {
            let _ = window().location().reload();
        } else {
            failed.set(true);
        }
    };
    app().english.is_some().then(|| {
        view! {
            <section class="card stack">
                // In both languages, so everyone finds it.
                <h2>"Sprache / Language"</h2>
                <div class="button-row">
                    {Lang::ALL.into_iter().map(|l| view! {
                        <button type="button" class="button" class:button--selected=l == lang() lang=l.code()
                            aria-pressed=(l == lang()).to_string() on:click=move |_| choose(l)>{l.name()}</button>
                    }).collect_view()}
                </div>
                <Show when=move || failed.get()>
                    <p class="banner banner--error" role="alert">
                        {tr("Der Browser konnte die Wahl nicht speichern.", "The browser could not store the choice.")}
                    </p>
                </Show>
            </section>
        }
    })
}
