//! The parts of a shared workspace every app has: save status,
//! invitation, leaving this device and deleting the space.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{DeviceAccess, named_invite_link};
use spaces_core::space::delete_space;

use crate::browser::{app_url, confirm, copy_to_clipboard, format_date_time, format_short_time, now_iso};
use crate::config::app;
use crate::editor::{Doc, SpaceEditor, SyncStatus};
use crate::web_crypto::WebCrypto;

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

/// A word or a time, for the small indicator in the header.
fn short_text<D: Doc>(editor: SpaceEditor<D>) -> String {
    match editor.status.get() {
        SyncStatus::Saving => "Speichert …".into(),
        SyncStatus::Pending => "Ungespeichert".into(),
        SyncStatus::Invalid => "Unvollständig".into(),
        SyncStatus::Error => "Fehler".into(),
        SyncStatus::Offline => "Offline".into(),
        SyncStatus::Saved => editor.synced.with(|s| {
            let time = format_short_time(&s.saved_at);
            if time.is_empty() { "Gespeichert".into() } else { time }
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

/// Small indicator for the header: whether everything is saved and shared.
/// A tap saves what is waiting, or else looks for changes from other devices;
/// the full text is in its tooltip and for screen readers.
pub fn sync_status<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let action = move |_| match editor.status.get_untracked() {
        SyncStatus::Pending | SyncStatus::Error => editor.save_now(),
        SyncStatus::Saved | SyncStatus::Offline => editor.refresh(),
        SyncStatus::Saving | SyncStatus::Invalid => {}
    };
    let hint = move || match editor.status.get() {
        SyncStatus::Pending | SyncStatus::Error => format!("{} – tippen zum Speichern", status_text(editor)),
        SyncStatus::Saved | SyncStatus::Offline => {
            format!("{} – tippen, um nach Änderungen von anderen Geräten zu schauen", status_text(editor))
        }
        _ => status_text(editor),
    };
    view! {
        <button type="button" role="status"
            class=move || format!("syncpill syncpill--{}", status_class(editor.status.get()))
            title=hint aria-label=hint on:click=action
            disabled=move || matches!(editor.status.get(), SyncStatus::Saving | SyncStatus::Invalid)>
            <span class="syncpill__dot" aria-hidden="true"></span>
            <span class="syncpill__text" aria-hidden="true">{move || short_text(editor)}</span>
            <span class="syncpill__icon" aria-hidden="true">"↻"</span>
        </button>
    }
}

/// Messages under the header, only when there is something to say: a failed
/// save, changes from other devices, what offline means.
pub fn sync_notices<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    view! {
        {move || editor.error.get().map(|error| view! {
            <div class="banner banner--error" role="alert">
                <p>{error}</p>
                <button type="button" class="button" on:click=move |_| editor.save_now()>"Erneut versuchen"</button>
            </div>
        })}
        {move || (editor.status.get() == SyncStatus::Offline).then(|| view! {
            <p class="banner" role="status">{move || status_text(editor)}</p>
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
            <p class="muted">"Der Name ist nicht verschlüsselt, damit der Admin die Bereiche auseinanderhalten kann: Er und alle "
                "mit einem Zugangslink können ihn sehen. Der Inhalt bleibt verschlüsselt."</p>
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

/// Delete the space for everyone in it; the name must be typed to confirm.
/// `on_deleted` removes it from this device.
pub fn delete_section<D: Doc>(editor: SpaceEditor<D>, on_deleted: Callback<()>) -> impl IntoView {
    let words = app().words;
    let open = RwSignal::new(false);
    let typed = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let name = move || editor.synced.with(|s| s.name.trim().to_owned());
    // Without a name (spaces from before names were kept) the word «löschen» confirms.
    let expected = move || {
        let name = name();
        if name.is_empty() { "löschen".to_owned() } else { name }
    };
    let matches = move || typed.with(|t| t.trim() == expected());
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !matches() || busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let store = editor.store.get_value();
        let space = editor.space.get_value();
        let base = editor.synced.get_untracked();
        spawn_local(async move {
            match delete_space(&*store, &WebCrypto, &space, &base, &now_iso()).await {
                Ok(()) => on_deleted.run(()),
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                    busy.try_set(false);
                }
            }
        });
    };
    view! {
        <div class="stack">
            <h2>{format!("{} löschen", words.space)}</h2>
            <p class="muted">
                "Löscht " {words.content} " für alle, die dabei sind – nicht nur auf diesem Gerät. "
                "Ihre Geräte zeigen danach, dass gelöscht wurde. Wer dabei war, kann die letzte Version "
                "mit der Passphrase noch zurückholen."
            </p>
            <Show when=move || open.get() fallback=move || view! {
                <button type="button" class="button button--ghost button--danger" on:click=move |_| open.set(true)>
                    {format!("{} löschen …", words.space)}
                </button>
            }>
                <form class="stack" on:submit=submit>
                    <label class="field">
                        <span class="field__label">"Zum Bestätigen «" {expected} "» eintippen"</span>
                        <input autocomplete="off" spellcheck="false" autofocus
                            prop:value=move || typed.get() on:input=move |ev| typed.set(event_target_value(&ev)) />
                    </label>
                    <div class="button-row">
                        <button type="submit" class="button button--danger" disabled=move || busy.get() || !matches()>
                            {move || if busy.get() { "Lösche …" } else { "Endgültig löschen" }}
                        </button>
                        <button type="button" class="button button--ghost" on:click=move |_| { open.set(false); typed.set(String::new()); }>
                            "Abbrechen"
                        </button>
                    </div>
                    {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
                </form>
            </Show>
        </div>
    }
}
