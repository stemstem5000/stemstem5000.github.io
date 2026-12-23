//! The parts of a shared workspace every app has: save status,
//! invitation, leaving and deleting the space.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::Error;
use spaces_core::crypto::{new_random_key, random_key_params};
use spaces_core::links::{DeviceAccess, invite_link_with, invite_link_with_key};
use spaces_core::space::{delete_space, is_alone, rekey_space};

use crate::account::{add_space, cached_member, current, signed_in_user, space_raw_key};
use crate::browser::{app_url, confirm, copy_to_clipboard, format_date_time, format_short_time, now_iso};
use crate::config::app;
use crate::device::{access_expiry, expiring_access, store_key};
use crate::editor::{Doc, SpaceEditor, SyncStatus};
use crate::history::history_buttons;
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

/// Small indicator for the header: whether everything is saved and shared,
/// after the arrows to undo and redo.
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
        {history_buttons(editor.history, Some(Callback::new(move |()| editor.step_done())))}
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

/// A folded line: what it is about, and in a few words what it holds. The content
/// stays in place while folded, so nothing being worked on gets lost.
pub fn fold(title: &'static str, detail: impl Into<Signal<String>>, content: impl IntoView) -> impl IntoView {
    let detail = detail.into();
    view! {
        <details class="fold">
            <summary>
                <span class="fold__title">{title}</span>
                <span class="fold__detail">{move || detail.get()}</span>
            </summary>
            <div class="fold__content stack">{content}</div>
        </details>
    }
}

/// The tab «Mehr»: who shares the space, the space itself (with `extras`, the folded
/// lines of the app), and the person's account. Only what is used often is open.
pub fn more_tab<D: Doc>(
    editor: SpaceEditor<D>,
    access: DeviceAccess,
    on_leave: Callback<()>,
    extras: impl IntoView,
) -> impl IntoView {
    let label = Signal::derive(move || editor.name.get());
    // A memo: what is typed to confirm stays when the space is saved.
    let alone = Memo::new(move |_| editor.synced.with(|s| is_alone(&s.members, cached_member().as_ref())));
    view! {
        <div class="stack">
            <section class="card stack">
                {members_section(editor)}
                <div>
                    {invite_section(access, label)}
                    {renew_section(editor)}
                </div>
            </section>
            <section class="card">
                <h2>{app().words.space}</h2>
                {name_section(editor)}
                {extras}
                {move || if alone.get() {
                    fold("Löschen", "niemand sonst ist dabei".to_owned(), delete_section(editor, true, on_leave)).into_any()
                } else {
                    fold("Verlassen oder löschen", "nur für dich oder für alle".to_owned(), view! {
                        {leave_section(editor, on_leave)}
                        {delete_section(editor, false, on_leave)}
                    })
                    .into_any()
                }}
            </section>
            <section class="card">
                <h2>"Dein Zugang"</h2>
                {access_section()}
            </section>
        </div>
    }
}

/// Who is signed in and until when the access is valid.
fn access_section() -> impl IntoView {
    let today: String = now_iso().chars().take(10).collect();
    let validity = match access_expiry(&today) {
        Some((day, days)) if days < 0 => format!("Abgelaufen am {}.", format_day(&day)),
        Some((_, 0)) => "Läuft heute ab.".to_owned(),
        Some((day, 1)) => format!("Gültig bis {} (noch 1 Tag).", format_day(&day)),
        Some((day, days)) => format!("Gültig bis {} (noch {days} Tage).", format_day(&day)),
        None => "Dein Zugang ist unbegrenzt gültig.".to_owned(),
    };
    let renew = expiring_access(&today).is_some().then_some(" Bitte den Admin um einen neuen Zugangslink.");
    view! {
        <p class="muted">
            {signed_in_user().map(|user| view! { "Angemeldet als " <strong>{user}</strong> ". " })}
            {validity}{renew}
        </p>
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
                {notice.text()} " "
                <button type="button" class="link-button" on:click=move |_| editor.notice.set(None)>"OK"</button>
            </p>
        })}
    }
}

/// The invitation to a space: with its key from the account, so the person
/// invited needs no passphrase. Made anew each time, since the key can change.
async fn invitation(space_id: &str, name: &str) -> String {
    let space_only = DeviceAccess { space_id: space_id.to_owned(), token: String::new() };
    match space_raw_key(space_id).await {
        Some(key) => invite_link_with_key(&space_only, name, &key, &app_url()),
        // Not in the account (e.g. offline): the link without key still names the space.
        None => invite_link_with(&space_only, name, None, &app_url()),
    }
}

/// Invite someone else to this space. The link carries the space's key, no
/// access: the person needs their own account.
fn invite_section(access: DeviceAccess, name: Signal<String>) -> impl IntoView {
    let show_link = RwSignal::new(false);
    let copied = RwSignal::new(false);
    let link = RwSignal::new(String::new());
    let id = StoredValue::new(access.space_id);
    let refresh = move || {
        spawn_local(async move {
            link.try_set(invitation(&id.get_value(), &name.get_untracked()).await);
        });
    };
    let copy = move |_| {
        spawn_local(async move {
            let text = invitation(&id.get_value(), &name.get_untracked()).await;
            link.try_set(text.clone());
            if copy_to_clipboard(&text).await {
                copied.try_set(true);
            } else {
                show_link.try_set(true);
            }
        });
    };
    view! {
            <div class="button-row">
                <button type="button" class="button" on:click=copy>
                    {move || if copied.get() { "Kopiert ✓" } else { "Einladungslink kopieren" }}
                </button>
                <button type="button" class="button button--ghost"
                    on:click=move |_| { if !show_link.get_untracked() { refresh(); } show_link.update(|v| *v = !*v); }>
                    {move || if show_link.get() { "Verbergen" } else { "Anzeigen" }}
                </button>
            </div>
            <Show when=move || show_link.get()>
                <textarea class="invite-link" readonly rows="3" prop:value=move || link.get()
                    on:focus=move |ev| {
                        use wasm_bindgen::JsCast;
                        if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) { t.select(); }
                    }></textarea>
            </Show>
            <p class="muted invite-note">
                "Schick den Link nur über einen Ende-zu-Ende-verschlüsselten Messenger wie Signal, Threema, WhatsApp oder "
                "iMessage, nicht per Mail oder SMS: Er enthält den Schlüssel."
            </p>
            {fold("So funktioniert die Einladung", String::new(), view! {
                <p class="muted">
                    "Wer den Link hat und ein eigenes Konto (Zugangslink vom Admin), öffnet " {app().words.content}
                    " ohne Passphrase. Gib ihn darum niemandem sonst."
                </p>
                <p class="muted">
                    "Auf dem iPhone in der App vom Home-Bildschirm: Link unter «Einladung einfügen» einfügen. "
                    "Deine eigenen Geräte brauchen keine Einladung: Dort reicht die Anmeldung."
                </p>
            })}
    }
}

/// Who is in the space.
fn members_section<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let me = cached_member().map(|m| m.id);
    let rows = move || {
        let me = me.clone();
        editor.synced.with(|s| {
            s.members
                .iter()
                .map(|m| {
                    let you = me.as_deref() == Some(m.id.as_str());
                    view! { <li>{m.name.clone()}{you.then_some(" (du)")}</li> }
                })
                .collect_view()
        })
    };
    let empty = move || editor.synced.with(|s| s.members.is_empty());
    view! {
        <div>
            <h2>"Wer dabei ist"</h2>
            {move || if empty() {
                view! { <p class="muted">"Noch niemand eingetragen: Wer " {app().words.content} " öffnet, erscheint hier."</p> }
                    .into_any()
            } else {
                view! { <ul class="member-list">{rows()}</ul> }.into_any()
            }}
        </div>
    }
}

/// A new key for the space: everyone else (also whoever got a link meant for
/// someone else) loses access until they get a new invitation.
fn renew_section<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let words = app().words;
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let done = RwSignal::new(false);
    // A new key that did not get into the account yet: kept here to try again.
    let unsaved = StoredValue::new(None::<(String, Vec<u8>, String, String)>);
    let save_key = move || {
        spawn_local(async move {
            let Some((id, raw, salt, name)) = unsaved.get_value() else { return };
            match add_space(&id, &raw, &salt, &name).await {
                Ok(()) => {
                    unsaved.set_value(None);
                    error.try_set(None);
                    done.try_set(true);
                }
                Err(e) => {
                    error.try_set(Some(format!(
                        "Der neue Schlüssel ist noch nicht in deinem Konto ({e}). Lass diese Seite offen und versuch es erneut – sonst öffnet nur dieses Gerät {}.",
                        words.content
                    )));
                }
            }
        });
    };
    let renew = move |_| {
        if busy.get_untracked() {
            return;
        }
        if editor.status.get_untracked() != SyncStatus::Saved {
            error.set(Some("Warte, bis alles gespeichert ist, und versuch es dann noch einmal.".into()));
            return;
        }
        if !confirm(&format!(
            "Schlüssel erneuern? Alle anderen verlieren den Zugang, bis du ihnen einen neuen Einladungslink schickst. Deine eigenen Geräte öffnen {} weiter.",
            words.content
        )) {
            return;
        }
        busy.set(true);
        error.set(None);
        done.set(false);
        let store = editor.store.get_value();
        let space = editor.space.get_value();
        let base = editor.synced.get_untracked();
        spawn_local(async move {
            let result = async {
                let kdf = random_key_params(&WebCrypto);
                let (raw, key) = new_random_key(&WebCrypto).await?;
                let (next, synced) =
                    rekey_space(&*store, &WebCrypto, &space, &base, key.clone(), &kdf, cached_member(), &now_iso())
                        .await?;
                store_key(&next.id, &kdf.salt, &key).await;
                unsaved.set_value(Some((next.id.clone(), raw, kdf.salt.clone(), synced.name.clone())));
                editor.rekeyed(next, synced);
                Ok::<_, Error>(())
            }
            .await;
            busy.try_set(false);
            match result {
                Ok(()) => save_key(),
                Err(Error::Conflict) => {
                    editor.refresh();
                    error.try_set(Some("Inzwischen hat jemand etwas geändert. Versuch es gleich noch einmal.".into()));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let content = view! {
            <p class="muted">
                "Soll jemand nicht mehr dabei sein, oder ist ein Einladungslink in falsche Hände geraten? Erneuere den "
                "Schlüssel: Dann kommt niemand mehr mit dem alten hinein. Wer dabei bleiben soll, bekommt von dir einen "
                "neuen Einladungslink. Ältere Versionen im Verlauf bleiben mit dem alten Schlüssel verschlüsselt."
            </p>
            <div>
                <button type="button" class="button button--ghost" on:click=renew disabled=move || busy.get()>
                    {move || if busy.get() { "Erneuere …" } else { "Schlüssel erneuern …" }}
                </button>
            </div>
            <Show when=move || done.get()>
                <p class="banner" role="status">
                    "Neuer Schlüssel gespeichert. Schick allen, die dabei bleiben sollen, einen neuen Einladungslink."
                </p>
            </Show>
            {move || error.get().map(|e| view! {
                <div class="banner banner--error" role="alert">
                    <p>{e}</p>
                    {unsaved.with_value(Option::is_some).then(|| view! {
                        <button type="button" class="button" on:click=move |_| save_key()>"Erneut versuchen"</button>
                    })}
                </div>
            })}
    };
    fold("Schlüssel erneuern", "wenn jemand nicht mehr dabei sein soll".to_owned(), content)
}

/// The space's name, for everyone in it.
fn name_section<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let draft = RwSignal::new(editor.name.get_untracked());
    Effect::new(move |_| draft.set(editor.name.get()));
    let changed = move || draft.with(|d| editor.name.with(|n| !d.trim().is_empty() && d.trim() != n.trim()));
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if changed() {
            editor.rename(&draft.get_untracked());
        }
    };
    let content = view! {
        <form class="stack" on:submit=submit>
            <div class="rename-row">
                <input maxlength=spaces_core::space::MAX_NAME.to_string() aria-label="Name"
                    prop:value=move || draft.get() on:input=move |ev| draft.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || !changed()>"Umbenennen"</button>
            </div>
            <p class="muted">"Der Name ist nicht verschlüsselt, damit der Admin die Bereiche auseinanderhalten kann: Er und alle "
                "mit einem Zugangslink können ihn sehen. Der Inhalt bleibt verschlüsselt."</p>
        </form>
    };
    fold("Name", Signal::derive(move || editor.name.get()), content)
}

/// Take the person out of the space, and the space out of their account (on
/// all their devices). Only while others are in it: see [`is_alone`].
fn leave_section<D: Doc>(editor: SpaceEditor<D>, on_leave: Callback<()>) -> impl IntoView {
    let words = app().words;
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let leave = move |_| {
        if busy.get_untracked()
            || !confirm(&format!(
                "«{}» verlassen? Es verschwindet auf allen deinen Geräten; die Daten bleiben für die anderen erhalten. \
                 Zurück kommst du mit einem neuen Einladungslink.",
                editor.name.get_untracked()
            ))
        {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let result = async {
                let me = current().await?.and_then(|account| account.member()).ok_or(Error::Access)?;
                editor.leave(&me).await
            }
            .await;
            match result {
                // Already deleted by someone else: nothing left to leave.
                Ok(()) | Err(Error::MissingSpace | Error::Deleted) => on_leave.run(()),
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                    busy.try_set(false);
                    if e == Error::LastMember {
                        editor.refresh(); // then only deleting is offered
                    }
                }
            }
        });
    };
    view! {
        <div class="stack">
            <p class="muted">
                "Verlassen nimmt " {words.content} " aus deinem Konto, auf all deinen Geräten. Für die anderen bleibt alles, wie es ist."
            </p>
            <div>
                <button type="button" class="button button--ghost button--danger" disabled=move || busy.get() on:click=leave>
                    {format!("{} verlassen", words.space)}
                </button>
            </div>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </div>
    }
}

/// Delete the space for everyone in it; the name must be typed to confirm.
/// `on_deleted` removes it from this device. `alone`: nobody else is in it.
fn delete_section<D: Doc>(editor: SpaceEditor<D>, alone: bool, on_deleted: Callback<()>) -> impl IntoView {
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
            {if alone {
                view! {
                    <p class="muted">
                        "Ausser dir ist niemand eingetragen. Darum kannst du " {words.content} " nur löschen, nicht verlassen: "
                        "Sonst bliebe etwas zurück, das niemand mehr öffnen kann. Auch wer eingeladen ist, aber noch nie "
                        "geöffnet hat, kommt danach nicht mehr hinein. Brauchst du die Daten noch, lade vorher eine Kopie herunter."
                    </p>
                }
                .into_any()
            } else {
                view! {
                    <p class="muted">
                        "Löscht " {words.content} " für alle, die dabei sind – nicht nur auf diesem Gerät. "
                        "Ihre Geräte zeigen danach, dass gelöscht wurde. Wer dabei war, kann die letzte Version "
                        "noch zurückholen."
                    </p>
                }
                .into_any()
            }}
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
