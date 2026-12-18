//! The parts of a shared workspace every app has: save status,
//! invitation and leaving this device.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{DeviceAccess, named_invite_link};

use crate::browser::{app_url, confirm, copy_to_clipboard, format_date_time};
use crate::config::app;
use crate::editor::{Doc, SpaceEditor, SyncStatus};

fn status_text<D: Doc>(editor: SpaceEditor<D>) -> String {
    match editor.status.get() {
        SyncStatus::Saving => "Speichert …".into(),
        SyncStatus::Pending => "Noch nicht gespeichert – wird gespeichert, wenn du fertig bist".into(),
        SyncStatus::Invalid => "Nicht gespeichert: Eingaben unvollständig".into(),
        SyncStatus::Error => "Nicht gespeichert".into(),
        SyncStatus::Offline => {
            let dirty = editor
                .synced
                .with(|s| editor.draft.with(|d| *d != s.document) || editor.name.with(|n| n.trim() != s.name));
            if dirty {
                "Offline – Änderungen sind auf diesem Gerät gesichert und werden gesendet, sobald du wieder online bist"
                    .into()
            } else {
                "Offline – du siehst den letzten Stand auf diesem Gerät".into()
            }
        }
        SyncStatus::Saved => editor.synced.with(|s| {
            if s.saved_at.is_empty() {
                "Gespeichert".into()
            } else {
                format!("Gespeichert · {}", format_date_time(&s.saved_at))
            }
        }),
    }
}

fn status_class(status: SyncStatus) -> &'static str {
    match status {
        SyncStatus::Saved => "saved",
        SyncStatus::Pending => "pending",
        SyncStatus::Saving => "saving",
        SyncStatus::Invalid => "invalid",
        SyncStatus::Error => "error",
        SyncStatus::Offline => "offline",
    }
}

/// Whether everything is saved and shared, plus messages about changes from other devices.
pub fn sync_bar<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    view! {
        <div class=move || format!("savebar savebar--sync savebar--{}", status_class(editor.status.get())) role="status">
            <span class="savebar__dot" aria-hidden="true"></span>
            <span class="savebar__status">{move || status_text(editor)}</span>
            <button type="button" class="button button--ghost" on:click=move |_| editor.refresh()
                disabled=move || !matches!(editor.status.get(), SyncStatus::Saved | SyncStatus::Offline) title="Nach Änderungen von anderen Geräten schauen">
                "Aktualisieren"
            </button>
        </div>
        {move || editor.error.get().map(|error| view! {
            <div class="banner banner--error" role="alert">
                <p>{error}</p>
                <button type="button" class="button" on:click=move |_| editor.save_now()>"Erneut versuchen"</button>
            </div>
        })}
        {move || editor.notice.get().map(|notice| view! {
            <p class="banner" role="status">
                {notice} " "
                <button type="button" class="link-button" on:click=move |_| editor.notice.set(None)>"OK"</button>
            </p>
        })}
    }
}

/// Invite someone else (or another own device) to this space.
pub fn invite_section(access: DeviceAccess, name: String) -> impl IntoView {
    let show_link = RwSignal::new(false);
    let copied = RwSignal::new(false);
    let link = named_invite_link(&access, &name, &app_url());
    let copy = {
        let link = link.clone();
        move |_| {
            let link = link.clone();
            spawn_local(async move {
                if copy_to_clipboard(&link).await {
                    copied.set(true);
                } else {
                    show_link.set(true);
                }
            });
        }
    };
    view! {
        <div>
            <h2>"Jemanden einladen"</h2>
            <p class="muted">
                "Schicke diesen Link an die Person, die mitmachen soll (z. B. per Signal oder Threema), nur direkt, "
                "nicht in Gruppen. Er enthält deinen Zugang zu den Apps; die Passphrase sagst du ihr separat. "
                "Auf dem iPhone in der App vom Home-Bildschirm: Link unter «Einladung einfügen» einfügen. "
                "Für ein anderes eigenes Gerät gilt dasselbe – am besten legst du den Link mit der Passphrase im "
                "Passwortmanager ab."
            </p>
            <div class="button-row">
                <button type="button" class="button" on:click=copy>
                    {move || if copied.get() { "Kopiert ✓" } else { "Einladungslink kopieren" }}
                </button>
                <button type="button" class="button button--ghost" on:click=move |_| show_link.update(|v| *v = !*v)>
                    {move || if show_link.get() { "Verbergen" } else { "Anzeigen" }}
                </button>
            </div>
            <Show when=move || show_link.get()>
                <textarea class="invite-link" readonly rows="3" prop:value=link.clone()
                    on:focus=move |ev| {
                        use wasm_bindgen::JsCast;
                        if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) { t.select(); }
                    }></textarea>
            </Show>
        </div>
    }
}

/// The space's name, for everyone in it.
pub fn name_section<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let draft = RwSignal::new(editor.name.get_untracked());
    Effect::new(move |_| draft.set(editor.name.get()));
    let changed = move || draft.with(|d| editor.name.with(|n| !d.trim().is_empty() && d.trim() != n.trim()));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if changed() {
            editor.rename(&draft.get_untracked());
        }
    };
    view! {
        <form class="stack" on:submit=submit>
            <h2>"Name"</h2>
            <div class="rename-row">
                <input maxlength=spaces_core::space::MAX_NAME.to_string() aria-label="Name"
                    prop:value=move || draft.get() on:input=move |ev| draft.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || !changed()>"Umbenennen"</button>
            </div>
            <p class="muted">"Der Name ist verschlüsselt gespeichert: Nur wer die Passphrase kennt, sieht ihn."</p>
        </form>
    }
}

/// Log out of this space on this device.
pub fn leave_section(label: String, on_leave: Callback<()>) -> impl IntoView {
    let words = app().words;
    let leave = move |_| {
        if confirm(&format!(
            "«{label}» auf diesem Gerät abmelden? Zum erneuten Anmelden brauchst du den Einladungslink und die Passphrase."
        )) {
            on_leave.run(());
        }
    };
    view! {
        <div>
            <h2>"Dieses Gerät"</h2>
            <p class="muted">
                "Abmelden entfernt Zugangsschlüssel und Passphrase " {words.of_space} " von diesem Gerät. Die Daten bleiben erhalten."
            </p>
            <button type="button" class="button button--ghost button--danger" on:click=leave>"Auf diesem Gerät abmelden"</button>
        </div>
    }
}
