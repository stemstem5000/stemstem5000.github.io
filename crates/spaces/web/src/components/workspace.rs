//! The parts of a shared workspace every app has: save status,
//! invitation, leaving this device and deleting the space.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{DeviceAccess, invite_link_with};
use spaces_core::space::delete_space;

use crate::account::signed_in_user;
use crate::browser::{app_url, confirm, copy_to_clipboard, format_date_time, format_short_time, now_iso};
use crate::config::app;
use crate::device::{access_expiry, expiring_access};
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

/// «Your access expires on …», from a month before, as the access link told.
fn expiry_notice() -> Option<String> {
    let today: String = now_iso().chars().take(10).collect();
    let (day, days) = expiring_access(&today)?;
    let date = format_day(&day);
    Some(if days < 0 {
        format!("Dein Zugang ist am {date} abgelaufen. Bitte den Admin um einen neuen Zugangslink.")
    } else if days == 0 {
        "Dein Zugang läuft heute ab. Bitte den Admin um einen neuen Zugangslink.".to_owned()
    } else {
        format!(
            "Dein Zugang läuft am {date} ab (in {days} Tagen). Bitte den Admin rechtzeitig um einen neuen Zugangslink."
        )
    })
}

/// «Dein Zugang»: who is signed in and until when the access is valid, for «Mehr».
pub fn access_section() -> impl IntoView {
    let today: String = now_iso().chars().take(10).collect();
    let validity = match access_expiry(&today) {
        Some((day, days)) if days < 0 => format!("Abgelaufen am {}.", format_day(&day)),
        Some((_, 0)) => "Läuft heute ab.".to_owned(),
        Some((day, 1)) => format!("Gültig bis {} (noch 1 Tag).", format_day(&day)),
        Some((day, days)) => format!("Gültig bis {} (noch {days} Tage).", format_day(&day)),
        None => "Ablaufdatum unbekannt: Dein Zugangslink hat keines mitgebracht. Der Admin kennt es.".to_owned(),
    };
    let renew = expiring_access(&today).is_some().then_some(" Bitte den Admin um einen neuen Zugangslink.");
    view! {
        <div class="stack">
            <h2>"Dein Zugang"</h2>
            {signed_in_user().map(|user| view! { <p>"Angemeldet als " <strong>{user}</strong> "."</p> })}
            <p>{validity}{renew}</p>
        </div>
    }
}

/// `2027-03-01` → `1.3.2027`
fn format_day(day: &str) -> String {
    let parts: Vec<&str> = day.split('-').collect();
    match parts.as_slice() {
        [y, m, d] => format!("{}.{}.{y}", d.trim_start_matches('0'), m.trim_start_matches('0')),
        _ => day.to_owned(),
    }
}

/// Messages under the header, only when there is something to say: a failed
/// save, changes from other devices, what offline means, an expiring access.
pub fn sync_notices<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let expiry = RwSignal::new(expiry_notice());
    view! {
        {move || expiry.get().map(|text| view! {
            <p class="banner" role="status">
                {text} " "
                <button type="button" class="link-button" on:click=move |_| expiry.set(None)>"OK"</button>
            </p>
        })}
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

/// Invite someone else to this space. The link carries only the space, no
/// access: the person needs their own account, and the passphrase.
pub fn invite_section(access: DeviceAccess, name: String) -> impl IntoView {
    let show_link = RwSignal::new(false);
    let copied = RwSignal::new(false);
    let space_only = DeviceAccess { space_id: access.space_id, token: String::new() };
    let link = invite_link_with(&space_only, &name, None, &app_url());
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
                "Schicke diesen Link an die Person, die mitmachen soll, und sag ihr die Passphrase separat. "
                "Der Link enthält keinen Zugang: Sie braucht ein eigenes Konto (Zugangslink vom Admin). "
                "Nach der Passphrase liegt der Bereich in ihrem Konto. "
                "Auf dem iPhone in der App vom Home-Bildschirm: Link unter «Einladung einfügen» einfügen. "
                "Deine eigenen Geräte brauchen keine Einladung: Dort reicht die Anmeldung."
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

/// Take this space out of the person's account (on all their devices).
pub fn leave_section(label: String, on_leave: Callback<()>) -> impl IntoView {
    let words = app().words;
    let leave = move |_| {
        if confirm(&format!(
            "«{label}» aus deinem Konto entfernen? Es verschwindet auf allen deinen Geräten; die Daten bleiben für die \
             anderen erhalten. Zurück kommst du mit einer Einladung und der Passphrase."
        )) {
            on_leave.run(());
        }
    };
    let user = signed_in_user().unwrap_or_default();
    view! {
        <div class="stack">
            <h2>"Dein Konto"</h2>
            <p class="muted">
                "Angemeldet als «" {user} "». Entfernen nimmt " {words.content} " aus deinem Konto, auf all "
                "deinen Geräten. Die Daten bleiben erhalten, für dich und alle anderen, die dabei sind."
            </p>
            <div>
                <button type="button" class="button button--ghost button--danger" on:click=leave>"Aus meinem Konto entfernen"</button>
            </div>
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
