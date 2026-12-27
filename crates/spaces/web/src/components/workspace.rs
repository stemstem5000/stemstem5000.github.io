//! The parts of a shared workspace every app has: save status,
//! people, leaving and deleting the space.

use leptos::prelude::*;
use leptos::tachys::reactive_graph::OwnedView;
use leptos::task::spawn_local;
use spaces_core::Error;
use spaces_core::lang::tr;
use spaces_core::space::{delete_space, is_alone};
use spaces_core::trf;

use super::account_pages::SpaceSettings;
use super::info::Info;
use super::invitations::{people_section, waiting_notice};
use super::start::AccountLink;
use crate::account::{cached_member, current};
use crate::browser::{confirm, format_date_time, now_iso};
use crate::config::app;
use crate::device::expiring_access;
use crate::editor::{Doc, SpaceEditor, SyncStatus};
use crate::history::history_buttons;
use crate::invites::withdraw_all;
use crate::web_crypto::WebCrypto;

fn status_text<D: Doc>(editor: SpaceEditor<D>) -> String {
    match editor.status.get() {
        SyncStatus::Saving => tr("Speichert …", "Saving …").into(),
        SyncStatus::Pending => tr(
            "Noch nicht gespeichert – wird gespeichert, wenn du fertig bist",
            "Not saved yet – will be saved when you are done",
        )
        .into(),
        SyncStatus::Invalid => tr("Nicht gespeichert: Eingaben unvollständig", "Not saved: input incomplete").into(),
        SyncStatus::Error => tr("Nicht gespeichert", "Not saved").into(),
        SyncStatus::Offline => {
            let dirty = editor
                .synced
                .with(|s| editor.draft.with(|d| *d != s.document) || editor.name.with(|n| n.trim() != s.name));
            if dirty {
                tr("Offline – Änderungen sind auf diesem Gerät gesichert und werden gesendet, sobald du wieder online bist", "Offline – changes are stored on this device and will be sent once you are online again")
                    .into()
            } else {
                tr(
                    "Offline – du siehst den letzten Stand auf diesem Gerät",
                    "Offline – you see the last version on this device",
                )
                .into()
            }
        }
        SyncStatus::Saved => editor.synced.with(|s| {
            if s.saved_at.is_empty() {
                tr("Gespeichert", "Saved").into()
            } else {
                trf!("Gespeichert · {}", "Saved · {}", format_date_time(&s.saved_at))
            }
        }),
    }
}

/// A word for the small indicator in the header; nothing while all is saved, the green dot says so.
fn short_text<D: Doc>(editor: SpaceEditor<D>) -> Option<&'static str> {
    match editor.status.get() {
        SyncStatus::Saving => Some(tr("Speichert …", "Saving …")),
        SyncStatus::Pending => Some(tr("Ungespeichert", "Unsaved")),
        SyncStatus::Invalid => Some(tr("Unvollständig", "Incomplete")),
        SyncStatus::Error => Some(tr("Fehler", "Error")),
        SyncStatus::Offline => Some(tr("Offline", "Offline")),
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
        SyncStatus::Pending | SyncStatus::Error => {
            trf!("{} – tippen zum Speichern", "{} – tap to save", status_text(editor))
        }
        SyncStatus::Saved | SyncStatus::Offline => {
            trf!(
                "{} – tippen, um nach Änderungen von anderen Geräten zu schauen",
                "{} – tap to look for changes from other devices",
                status_text(editor)
            )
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
        </button>
        <AccountLink />
    }
}

/// «Your access expires on …», from a month before, as the access link told.
fn expiry_notice() -> Option<String> {
    let today: String = now_iso().chars().take(10).collect();
    let (day, days) = expiring_access(&today)?;
    let date = format_day(&day);
    Some(if days < 0 {
        trf!(
            "Dein Zugang ist am {date} abgelaufen. Bitte den Admin um einen neuen Zugangslink und füg ihn unter «Konto» ein.",
            "Your access expired on {date}. Ask the admin for a new access link and paste it under “Account”."
        )
    } else if days == 0 {
        tr(
            "Dein Zugang läuft heute ab. Bitte den Admin um einen neuen Zugangslink und füg ihn unter «Konto» ein.",
            "Your access expires today. Ask the admin for a new access link and paste it under “Account”.",
        )
        .to_owned()
    } else {
        trf!(
            "Dein Zugang läuft am {date} ab (in {days} Tagen). Bitte den Admin rechtzeitig um einen neuen \
             Zugangslink und füg ihn unter «Konto» ein.",
            "Your access expires on {date} (in {days} days). Ask the admin for a new access link in good time and paste it under “Account”."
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

/// Offers the settings of the open space for their page (see
/// `account_pages::SpaceSettings`), as long as the space is open: who shares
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
            <h2>{super::start::capitalize(app().words().space)}</h2>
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
                <button type="button" class="button" on:click=move |_| editor.save_now()>{tr("Erneut versuchen", "Try again")}</button>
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
                <input maxlength=spaces_core::space::MAX_NAME.to_string() aria-label=tr("Name", "Name")
                    prop:value=move || draft.get() on:input=move |ev| draft.set(event_target_value(&ev)) />
                <button type="submit" class="button" disabled=move || !changed()>{tr("Umbenennen", "Rename")}</button>
            </div>
        </form>
    };
    option_row(
        tr("Name", "Name"),
        tr(
            "Der Name ist verschlüsselt: Nur du und die Leute, mit denen du teilst, sehen ihn.",
            "The name is encrypted: only you and the people you share with see it.",
        ),
        form,
    )
}

/// Take the person out of the space, and the space out of their account (on
/// all their devices). Only while others are in it: see [`is_alone`].
fn leave_section<D: Doc>(editor: SpaceEditor<D>, on_leave: Callback<()>) -> impl IntoView {
    let words = app().words();
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let leave = move |_| {
        if busy.get_untracked()
            || !confirm(&trf!(
                "«{}» verlassen? Es verschwindet auf allen deinen Geräten; die Daten bleiben für die anderen erhalten. \
                 Zurück kommst du, wenn dich jemand von ihnen neu einlädt.",
                "Leave “{}”? It disappears from all your devices; the data stays for the others. You can come back if one of them invites you again.",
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
        tr("Verlassen", "Leave"),
        trf!(
            "Verlassen nimmt {} aus deinem Konto, auf all deinen Geräten. Für die anderen bleibt alles, wie es ist.",
            "Leaving takes {} out of your account, on all your devices. Nothing changes for the others.",
            words.content
        ),
        view! {
            <button type="button" class="button button--danger" disabled=move || busy.get() on:click=leave>
                {trf!("{} verlassen …", "Leave {} …", words.space)}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        },
    )
}

/// Delete the space for everyone in it; the name must be typed to confirm.
/// `on_deleted` removes it from this device. `alone`: nobody else is in it.
fn delete_section<D: Doc>(editor: SpaceEditor<D>, alone: bool, on_deleted: Callback<()>) -> impl IntoView {
    let words = app().words();
    let open = RwSignal::new(false);
    let typed = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let name = move || editor.synced.with(|s| s.name.trim().to_owned());
    // Without a name (spaces from before names were kept) the word «löschen» confirms.
    let expected = move || {
        let name = name();
        if name.is_empty() { tr("löschen", "delete").to_owned() } else { name }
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
        trf!(
            "Ausser dir ist niemand eingetragen. Darum kannst du {} nur löschen, nicht verlassen: Sonst bliebe etwas \
             zurück, das niemand mehr öffnen kann. Auch wer eingeladen ist, aber noch nie geöffnet hat, kommt danach \
             nicht mehr hinein. Brauchst du die Daten noch, lade vorher eine Kopie herunter.",
            "Nobody else is a member. That is why you can only delete {}, not leave: otherwise something would remain that nobody can open any more. People who are invited but have never opened it will not be able to get in afterwards either. If you still need the data, download a copy first.",
            words.content
        )
    } else {
        trf!(
            "Löscht {} für alle, die dabei sind – nicht nur auf diesem Gerät. Ihre Geräte zeigen danach, dass gelöscht \
             wurde. Wer dabei war, kann die letzte Version noch zurückholen.",
            "Deletes {} for all members – not only on this device. Their devices will then show that it was deleted. Whoever was a member can still bring back the last version.",
            words.content
        )
    };
    // Said again before the last step, where nobody should have to look for it.
    let warning = StoredValue::new(info.clone());
    let action = view! {
        <Show when=move || open.get() fallback=move || view! {
            <button type="button" class="button button--danger" on:click=move |_| open.set(true)>
                {trf!("{} löschen …", "Delete {} …", words.space)}
            </button>
        }>
            <form class="stack" on:submit=submit>
                <p class="muted">{warning.get_value()}</p>
                <label class="field">
                    <span class="field__label">{tr("Zum Bestätigen «", "To confirm, type “")} {expected} {tr("» eintippen", "”")}</span>
                    <input autocomplete="off" spellcheck="false" autofocus
                        prop:value=move || typed.get() on:input=move |ev| typed.set(event_target_value(&ev)) />
                </label>
                <div class="button-row">
                    <button type="submit" class="button button--danger" disabled=move || busy.get() || !matches()>
                        {move || if busy.get() { tr("Lösche …", "Deleting …") } else { tr("Endgültig löschen", "Delete for good") }}
                    </button>
                    <button type="button" class="button button--ghost" on:click=move |_| { open.set(false); typed.set(String::new()); }>
                        {tr("Abbrechen", "Cancel")}
                    </button>
                </div>
                {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            </form>
        </Show>
    };
    option_row(tr("Löschen", "Delete"), info, action)
}
