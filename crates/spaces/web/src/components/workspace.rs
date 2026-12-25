//! The parts of a shared workspace every app has: save status,
//! people, leaving and deleting the space.

use leptos::prelude::*;
use leptos::tachys::reactive_graph::OwnedView;
use leptos::task::spawn_local;
use spaces_core::Error;
use spaces_core::space::{delete_space, is_alone};

use super::account_pages::SpaceSettings;
use super::info::Info;
use super::invitations::{people_section, waiting_notice};
use super::start::gear_icon;
use crate::account::{cached_member, current};
use crate::browser::{confirm, format_date_time, now_iso};
use crate::config::app;
use crate::device::expiring_access;
use crate::editor::{Doc, SpaceEditor, SyncStatus};
use crate::history::history_buttons;
use crate::invites::withdraw_all;
use crate::mode::SETTINGS_HASH;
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

/// A word for the small indicator in the header; nothing while all is saved, the green dot says so.
fn short_text<D: Doc>(editor: SpaceEditor<D>) -> Option<&'static str> {
    match editor.status.get() {
        SyncStatus::Saving => Some("Speichert …"),
        SyncStatus::Pending => Some("Ungespeichert"),
        SyncStatus::Invalid => Some("Unvollständig"),
        SyncStatus::Error => Some("Fehler"),
        SyncStatus::Offline => Some("Offline"),
        SyncStatus::Saved => None,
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
        {history_buttons(editor.history)}
        <button type="button" role="status"
            class=move || format!("syncpill syncpill--{}", status_class(editor.status.get()))
            title=hint aria-label=hint on:click=action
            disabled=move || matches!(editor.status.get(), SyncStatus::Saving | SyncStatus::Invalid)>
            <span class="syncpill__dot" aria-hidden="true"></span>
            {move || short_text(editor).map(|text| view! { <span class="syncpill__text" aria-hidden="true">{text}</span> })}
            <span class="syncpill__icon" aria-hidden="true">"↻"</span>
        </button>
        <a class="header__settings" href=SETTINGS_HASH aria-label="Einstellungen" title="Einstellungen">{gear_icon()}</a>
    }
}

/// «Your access expires on …», from a month before, as the access link told.
fn expiry_notice() -> Option<String> {
    let today: String = now_iso().chars().take(10).collect();
    let (day, days) = expiring_access(&today)?;
    let date = format_day(&day);
    Some(if days < 0 {
        format!("Dein Zugang ist am {date} abgelaufen. Bitte den Admin um einen neuen Zugangslink und füg ihn in den Einstellungen ein.")
    } else if days == 0 {
        "Dein Zugang läuft heute ab. Bitte den Admin um einen neuen Zugangslink und füg ihn in den Einstellungen ein.".to_owned()
    } else {
        format!(
            "Dein Zugang läuft am {date} ab (in {days} Tagen). Bitte den Admin rechtzeitig um einen neuen \
             Zugangslink und füg ihn in den Einstellungen ein."
        )
    })
}

/// A line in the settings of a space: what it is about, with the explanation behind an info symbol, and
/// what can be done, right there.
pub fn option_row(title: &'static str, info: impl Into<String>, action: impl IntoView) -> impl IntoView {
    let info = info.into();
    view! {
        <div class="option-row">
            <span class="option-row__title">{title} <Info about=title>{info}</Info></span>
            <div class="option-row__action">{action}</div>
        </div>
    }
}

/// Puts the settings of the open space on the page of settings (see
/// `account_pages::SettingsPage`), as long as the space is open: who shares
/// it, and the space itself, with `extras`, the lines of the app.
pub fn offer_space_settings<D: Doc>(
    editor: SpaceEditor<D>,
    on_leave: Callback<()>,
    extras: impl Fn() -> AnyView + Send + Sync + 'static,
) {
    let (Some(settings), Some(owner)) = (use_context::<SpaceSettings>(), Owner::current()) else { return };
    let on_leave = Callback::new(move |()| {
        settings.close.run(());
        on_leave.run(());
    });
    // Built under the workspace, not under the page: that is where its contexts are.
    settings.view.set(Some(ViewFn::from(move || {
        let owner = owner.child();
        let view = owner.with(|| {
            // Like going to another tab: whatever was changed is done.
            on_cleanup(move || editor.save_now());
            space_settings(editor, on_leave, extras()).into_any()
        });
        OwnedView::new_with_owner(view, owner)
    })));
    on_cleanup(move || {
        settings.view.try_set(None);
    });
}

fn space_settings<D: Doc>(editor: SpaceEditor<D>, on_leave: Callback<()>, extras: AnyView) -> impl IntoView {
    // A memo: what is typed to confirm stays when the space is saved.
    let alone = Memo::new(move |_| editor.synced.with(|s| is_alone(&s.members, cached_member().as_ref())));
    view! {
        // The page covers the header of the workspace, so what went wrong shows here, too.
        {sync_notices(editor)}
        <section class="card stack">
            {people_section(editor)}
        </section>
        <section class="card">
            <h2>{app().words.space}</h2>
            {name_section(editor)}
            {extras}
            {move || (!alone.get()).then(|| leave_section(editor, on_leave))}
            {move || delete_section(editor, alone.get(), on_leave)}
        </section>
    }
}

/// `2027-03-01` → `1.3.2027`
pub(super) fn format_day(day: &str) -> String {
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
        {waiting_notice()}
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
    let form = view! {
        <form on:submit=submit>
            <div class="rename-row">
                <input maxlength=spaces_core::space::MAX_NAME.to_string() aria-label="Name"
                    prop:value=move || draft.get() on:input=move |ev| draft.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || !changed()>"Umbenennen"</button>
            </div>
        </form>
    };
    option_row(
        "Name",
        "Der Name ist nicht verschlüsselt, damit der Admin die Bereiche auseinanderhalten kann: Er und alle mit einem \
         Zugangslink können ihn sehen. Der Inhalt bleibt verschlüsselt.",
        form,
    )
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
                 Zurück kommst du, wenn dich jemand von ihnen neu einlädt.",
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
    option_row(
        "Verlassen",
        format!(
            "Verlassen nimmt {} aus deinem Konto, auf all deinen Geräten. Für die anderen bleibt alles, wie es ist.",
            words.content
        ),
        view! {
            <button type="button" class="button button--danger" disabled=move || busy.get() on:click=leave>
                {format!("{} verlassen …", words.space)}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        },
    )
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
                Ok(()) => {
                    withdraw_all(&base.invited).await;
                    on_deleted.run(());
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                    busy.try_set(false);
                }
            }
        });
    };
    let info = if alone {
        format!(
            "Ausser dir ist niemand eingetragen. Darum kannst du {} nur löschen, nicht verlassen: Sonst bliebe etwas \
             zurück, das niemand mehr öffnen kann. Auch wer eingeladen ist, aber noch nie geöffnet hat, kommt danach \
             nicht mehr hinein. Brauchst du die Daten noch, lade vorher eine Kopie herunter.",
            words.content
        )
    } else {
        format!(
            "Löscht {} für alle, die dabei sind – nicht nur auf diesem Gerät. Ihre Geräte zeigen danach, dass gelöscht \
             wurde. Wer dabei war, kann die letzte Version noch zurückholen.",
            words.content
        )
    };
    // Said again before the last step, where nobody should have to look for it.
    let warning = StoredValue::new(info.clone());
    let action = view! {
        <Show when=move || open.get() fallback=move || view! {
            <button type="button" class="button button--danger" on:click=move |_| open.set(true)>
                {format!("{} löschen …", words.space)}
            </button>
        }>
            <form class="stack" on:submit=submit>
                <p class="muted">{warning.get_value()}</p>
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
    };
    option_row("Löschen", info, action)
}
