//! The parts of a shared workspace every app has: save status, versions,
//! invitation and leaving this device.

use std::collections::BTreeSet;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::DataStore;
use spaces_core::Space;
use spaces_core::links::{Commit, DeviceAccess, SESSION_GAP_MS, group_commits, named_invite_link};
use spaces_core::space::{load_version, space_path};
use spaces_core::store::HISTORY_PAGE_SIZE;
use web_sys::CryptoKey;

use crate::browser::{app_url, confirm, copy_to_clipboard, format_date_time};
use crate::config::app;
use crate::editor::{Doc, SpaceEditor, SyncStatus};
use crate::store::Store;
use crate::web_crypto::WebCrypto;

/// How many sessions are shown at first; more on demand.
const PAGE: usize = 10;
/// At most this many pages of history are read.
const MAX_HISTORY_PAGES: usize = 10;

fn status_text<D: Doc>(editor: SpaceEditor<D>) -> String {
    match editor.status.get() {
        SyncStatus::Saving => "Speichert …".into(),
        SyncStatus::Pending => "Noch nicht gespeichert – wird gespeichert, wenn du fertig bist".into(),
        SyncStatus::Invalid => "Nicht gespeichert: Eingaben unvollständig".into(),
        SyncStatus::Error => "Nicht gespeichert".into(),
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
    }
}

/// Whether everything is saved and shared, plus messages about changes from other devices.
pub fn sync_bar<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    view! {
        <div class=move || format!("savebar savebar--sync savebar--{}", status_class(editor.status.get())) role="status">
            <span class="savebar__dot" aria-hidden="true"></span>
            <span class="savebar__status">{move || status_text(editor)}</span>
            <button type="button" class="button button--ghost" on:click=move |_| editor.refresh()
                disabled=move || editor.status.get() != SyncStatus::Saved title="Nach Änderungen von anderen Geräten schauen">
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

async fn full_history(store: &Store, path: &str) -> Result<Vec<Commit>, String> {
    let mut commits = Vec::new();
    for page in 1..=MAX_HISTORY_PAGES {
        let list = store.history(path, page).await.map_err(|e| e.to_string())?;
        let done = list.len() < HISTORY_PAGE_SIZE;
        commits.extend(list);
        if done {
            break;
        }
    }
    Ok(commits)
}

/// Every save is a commit in the data repository; older states can be brought back.
pub fn version_list<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let commits = RwSignal::new(None::<Vec<Commit>>);
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(None::<String>);
    let shown = RwSignal::new(PAGE);
    let expanded = RwSignal::new(BTreeSet::<String>::new());
    let disabled = move || editor.status.get() != SyncStatus::Saved;

    Effect::new(move |_| {
        editor.synced.with(|s| s.sha.clone());
        let store = editor.store.get_value();
        let path = space_path(&editor.space.with_value(|h| h.id.clone()));
        spawn_local(async move {
            match full_history(&store, &path).await {
                Ok(list) => {
                    commits.try_set(Some(list));
                }
                Err(message) => {
                    error.try_set(Some(message));
                }
            }
        });
    });

    let restore = move |commit: Commit| {
        if !confirm(&format!(
            "Den Stand vom {} wiederherstellen? Der jetzige Stand bleibt als Version erhalten.",
            format_date_time(&commit.date)
        )) {
            return;
        }
        busy.set(Some(commit.sha.clone()));
        let store = editor.store.get_value();
        let space: Space<CryptoKey> = editor.space.get_value();
        spawn_local(async move {
            match load_version::<_, D>(&*store, &WebCrypto, &space, &commit.sha).await {
                Ok(Some(version)) => editor.replace(version.document),
                Ok(None) => {}
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
            busy.try_set(None);
        });
    };
    let when = |commit: &Commit| {
        if commit.date.is_empty() { commit.sha.chars().take(7).collect() } else { format_date_time(&commit.date) }
    };
    let restore_button = move |commit: Commit| {
        let sha = commit.sha.clone();
        view! {
            <button type="button" class="button button--ghost" disabled=move || disabled() || busy.with(Option::is_some)
                on:click=move |_| restore(commit.clone())>
                {move || if busy.with(|b| b.as_deref() == Some(sha.as_str())) { "Lade …" } else { "Wiederherstellen" }}
            </button>
        }
    };

    let groups = move || {
        let groups = commits.with(|c| c.as_deref().map(|c| group_commits(c, SESSION_GAP_MS)).unwrap_or_default());
        groups
            .into_iter()
            .take(shown.get())
            .enumerate()
            .map(|(index, group)| {
                let latest = group.latest().clone();
                let key = latest.sha.clone();
                let open = {
                    let key = key.clone();
                    Signal::derive(move || expanded.with(|e| e.contains(&key)))
                };
                let open = move || open.get();
                let older: Vec<Commit> = group.commits[1..].to_vec();
                let count = group.commits.len();
                let toggle = {
                    let key = key.clone();
                    move |_| expanded.update(|e| if !e.remove(&key) { e.insert(key.clone()); })
                };
                let toggle_button = (!older.is_empty()).then(|| {
                    view! {
                        <button type="button" class="link-button revision__count" aria-expanded=move || open().to_string() on:click=toggle>
                            {move || if open() { "▾" } else { "▸" }} " " {count} " Speicherungen"
                        </button>
                    }
                });
                let nested = move || {
                    open().then(|| {
                        let rows = older
                            .iter()
                            .map(|c| view! { <li class="revision"><span class="revision__meta">{when(c)}</span>{restore_button(c.clone())}</li> })
                            .collect_view();
                        view! { <ol class="revisions revisions--nested">{rows}</ol> }
                    })
                };
                view! {
                    <li class="revision revision--group">
                        <div class="revision__row">
                            <span class="revision__meta">{when(&latest)} {toggle_button}</span>
                            {if index == 0 { view! { <span class="tag">"aktuell"</span> }.into_any() } else { restore_button(latest.clone()).into_any() }}
                        </div>
                        {nested}
                    </li>
                }
            })
            .collect_view()
    };
    let has_more =
        move || commits.with(|c| c.as_deref().is_some_and(|c| group_commits(c, SESSION_GAP_MS).len() > shown.get()));

    view! {
        <section class="card">
            <h2>"Versionen"</h2>
            <p class="muted">
                "Jede Speicherung bleibt erhalten. Speicherungen kurz nacheinander sind hier zu einer Bearbeitung zusammengefasst. "
                "Wiederherstellen macht einen alten Stand wieder zum aktuellen."
            </p>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            <Show when=move || commits.with(Option::is_none) && error.with(Option::is_none)>
                <p class="muted">"Lade …"</p>
            </Show>
            <ol class="revisions">{groups}</ol>
            <Show when=has_more>
                <button type="button" class="button button--ghost" on:click=move |_| shown.update(|n| *n += PAGE)>"Ältere anzeigen"</button>
            </Show>
        </section>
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
