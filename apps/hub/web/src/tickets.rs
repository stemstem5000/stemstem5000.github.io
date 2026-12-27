//! Bugs, suggestions and wishes (at `#feedback`, see `spaces_core::tickets`):
//! the list, one ticket with its comments (`#feedback/<id>`) and the form for a
//! new one (`#feedback/neu`). Everyone who is signed in sees the public ones;
//! private ones only their author and the admins.

use spaces_core::lang::tr;
use spaces_core::trf;
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::is_admin;
use spaces_core::app::ALL_APPS;
use spaces_core::tickets::{
    Kind, Listed, MAX_TEXT, MAX_TITLE, NewTicket, Recipient, Status, Tickets, Viewer, add_comment, change_ticket,
    create_ticket, list_tickets, open_admin_key, recipients, remove_ticket,
};
use spaces_core::{Crypto, Error};
use spaces_web::account::{current, signed_in_user};
use spaces_web::browser::{
    confirm, format_date_time, load_setting, location_hash, now_iso, scroll_to_top, store_setting, window,
};
use spaces_web::device::load_own_access;
use spaces_web::store::{Store, open_ticket_store};
use spaces_web::web_crypto::WebCrypto;

use crate::SPACE_APPS;

pub const HASH: &str = "#feedback";
/// What tickets about the home screen itself name as their app.
const HOME: &str = "Home";

/// The data repository and who is signed in here.
async fn open() -> Result<(Rc<Store>, Viewer<<WebCrypto as Crypto>::Key>), Error> {
    let signed_out = || Error::Other(tr("Melde dich zuerst an.", "Sign in first.").into());
    let account = current().await?.ok_or_else(signed_out)?;
    let store = open_ticket_store(SPACE_APPS[0], &load_own_access().ok_or_else(signed_out)?);
    let admin = if is_admin(&account.username) {
        Some(open_admin_key(&*store, &WebCrypto, &account.username, &account.key).await?)
    } else {
        None
    };
    Ok((store, Viewer { username: account.username, key: account.key, admin }))
}

/// On an admin's device: makes sure others can report privately (see
/// `spaces_core::tickets`). Best effort, tried again with the next visit.
pub fn prepare_admin_key() {
    if signed_in_user().is_some_and(|user| is_admin(&user)) {
        spawn_local(async {
            let _ = open().await;
        });
    }
}

fn seen_key(admin: &str) -> String {
    format!("spaces:ticket-admin:{admin}")
}

/// The admins a private ticket goes to. This device remembers their keys: a
/// different one may be someone else's, so it asks. None if the person says no.
async fn trusted_recipients(store: &Store) -> Result<Option<Vec<Recipient>>, Error> {
    let found = recipients(store).await?;
    for recipient in &found {
        let known = load_setting(&seen_key(&recipient.username));
        if known.is_some_and(|k| k != recipient.key.key_id())
            && !confirm(&trf!(
                "Der Schlüssel von «{}» für private Tickets ist nicht mehr derselbe wie beim letzten Mal. Vielleicht \
                 hat ihn jemand ausgetauscht, um mitzulesen. Frag im Zweifel zuerst nach. Trotzdem senden?",
                "The key of “{}” for private tickets is no longer the same as last time. Perhaps someone swapped it to read along. If in doubt, ask first. Send anyway?",
                recipient.username
            ))
        {
            return Ok(None);
        }
    }
    for recipient in &found {
        store_setting(&seen_key(&recipient.username), &recipient.key.key_id());
    }
    Ok(Some(found))
}

#[derive(Clone, PartialEq, Eq)]
enum View {
    List,
    New,
    One(String),
}

fn view_of(hash: &str) -> View {
    match hash.strip_prefix(HASH).and_then(|rest| rest.strip_prefix('/')) {
        Some("neu") => View::New,
        Some(id) if !id.is_empty() => View::One(id.to_owned()),
        _ => View::List,
    }
}

/// A speech bubble.
pub fn icon() -> impl IntoView {
    view! {
        <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="none"
            stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <path d="M4 5h16a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1h-8l-5 4v-4H4a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1z" />
            <path d="M8 9.5h8M8 12.8h5" />
        </svg>
    }
}

fn go(hash: &str) {
    let _ = window().location().set_hash(hash);
}

/// «Fehler · Kochen»
fn topic(ticket: &Listed) -> String {
    let kind = ticket.ticket.kind.label();
    if ticket.ticket.app.is_empty() { kind.to_owned() } else { format!("{kind} · {}", ticket.ticket.app) }
}

fn badges(ticket: &Listed) -> impl IntoView + use<> {
    let status = ticket.ticket.status;
    let class = if status.is_closed() { "badge badge--closed" } else { "badge" };
    view! {
        <span class="ticket__badges">
            {ticket.private.then(|| view! { <span class="badge badge--private">{tr("Privat", "Private")}</span> })}
            <span class=class>{status.label()}</span>
        </span>
    }
}

#[component]
pub fn TicketsPage(#[prop(into)] on_back: Callback<()>) -> impl IntoView {
    let shown = RwSignal::new(view_of(&location_hash()));
    let listener = window_event_listener_untyped("hashchange", move |_| {
        let next = view_of(&location_hash());
        if next != shown.get_untracked() {
            shown.set(next);
            scroll_to_top();
        }
    });
    on_cleanup(move || listener.remove());

    let tickets = RwSignal::new(None::<Tickets>);
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let load = move || {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let loaded = match open().await {
                Ok((store, viewer)) => list_tickets(&*store, &WebCrypto, &viewer).await,
                Err(e) => Err(e),
            };
            match loaded {
                Ok(list) => {
                    tickets.try_set(Some(list));
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
            busy.try_set(false);
        });
    };
    let signed_in = signed_in_user().is_some();
    if signed_in {
        load();
    }

    let back = move |_| if shown.get_untracked() == View::List { on_back.run(()) } else { go(HASH) };
    view! {
        <main class="screen admin tickets">
            <header class="admin__header">
                <button type="button" class="button button--ghost" on:click=back>{tr("← Zurück", "← Back")}</button>
                <h1>{tr("Feedback", "Feedback")}</h1>
            </header>
            {if signed_in {
                view! {
                    {move || error.get().map(|e| view! {
                        <div class="banner banner--error" role="alert">
                            {e} " "
                            <button type="button" class="link-button" on:click=move |_| load()>{tr("Nochmals versuchen", "Try again")}</button>
                        </div>
                    })}
                    {move || match shown.get() {
                        View::List => view! { <TicketList tickets busy on_reload=load /> }.into_any(),
                        View::New => view! { <NewTicketForm tickets /> }.into_any(),
                        View::One(id) => view! { <TicketView id tickets busy /> }.into_any(),
                    }}
                }
                .into_any()
            } else {
                view! {
                    <section class="card stack">
                        <p class="muted">
                            {tr("Hier meldest du Fehler, gibst Anregungen und wünschst dir neue Funktionen oder Apps. ", "This is where you report bugs, make suggestions and ask for new features or apps. ")}
                            {tr("Dafür brauchst du ein Konto.", "You need an account for this.")}
                        </p>
                        <div><a class="button button--primary" href="#anmelden">{tr("Anmelden", "Sign in")}</a></div>
                    </section>
                }
                .into_any()
            }}
        </main>
    }
}

#[component]
fn TicketList(
    tickets: RwSignal<Option<Tickets>>,
    busy: RwSignal<bool>,
    #[prop(into)] on_reload: Callback<()>,
) -> impl IntoView {
    let closed = RwSignal::new(false);
    let count = move |closed: bool| {
        tickets.with(|t| {
            let list = t.as_ref().map(|t| t.tickets.as_slice()).unwrap_or_default();
            list.iter().filter(|t| t.ticket.status.is_closed() == closed).count()
        })
    };
    let filter = move |value: bool, label: &'static str| {
        view! {
            <button type="button" class="button" class:button--selected=move || closed.get() == value
                aria-pressed=move || (closed.get() == value).to_string() on:click=move |_| closed.set(value)>
                {label} {move || tickets.with(Option::is_some).then(|| format!(" ({})", count(value)))}
            </button>
        }
    };
    let admin = signed_in_user().is_some_and(|user| is_admin(&user));
    view! {
        <section class="card stack">
            <p class="muted">
                {tr("Etwas funktioniert nicht, oder dir fehlt eine Funktion oder eine ganze App? Melde es hier. ", "Something does not work, or you miss a feature or a whole app? Report it here. ")}
                {tr("Alle mit einem Konto sehen die Tickets und können mitreden, ausser du meldest sie privat.", "Everyone with an account sees the tickets and can comment, unless you report them privately.")}
            </p>
            <div><a class="button button--primary" href="#feedback/neu">{tr("Neues Ticket", "New ticket")}</a></div>
        </section>
        <section class="card stack">
            <div class="button-row">
                {filter(false, tr("Offen", "Open"))}
                {filter(true, tr("Abgeschlossen", "Closed"))}
                <button type="button" class="button button--ghost" disabled=move || busy.get()
                    on:click=move |_| on_reload.run(())>
                    {move || if busy.get() { tr("Lade …", "Loading …") } else { tr("Neu laden", "Reload") }}
                </button>
            </div>
            {move || tickets.get().map(|all| {
                let list: Vec<Listed> =
                    all.tickets.into_iter().filter(|t| t.ticket.status.is_closed() == closed.get()).collect();
                if list.is_empty() {
                    let text = if closed.get() { tr("Noch nichts abgeschlossen.", "Nothing closed yet.") } else { tr("Keine offenen Tickets.", "No open tickets.") };
                    return view! { <p class="muted">{text}</p> }.into_any();
                }
                view! {
                    <ul class="ticket-list">
                        {list.into_iter().map(|t| {
                            let comments = match t.ticket.comments.len() {
                                0 => String::new(),
                                1 => tr(" · 1 Kommentar", " · 1 comment").to_owned(),
                                n => trf!(" · {n} Kommentare", " · {n} comments"),
                            };
                            view! {
                                <li>
                                    <a class="ticket-list__item" href=format!("{HASH}/{}", t.id)>
                                        <span class="ticket-list__text">
                                            <strong>{t.ticket.title.clone()}</strong>
                                            <span class="muted">
                                                {topic(&t)} " · " {t.ticket.author.clone()} " · "
                                                {format_date_time(&t.ticket.created_at)} {comments}
                                            </span>
                                        </span>
                                        {badges(&t)}
                                    </a>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                }
                .into_any()
            })}
            // Others need not know that there are private tickets; an admin should be able to open all.
            {move || {
                let unreadable = tickets.with(|t| t.as_ref().map_or(0, |t| t.unreadable));
                (admin && unreadable > 0).then(|| view! {
                    <p class="muted">{trf!("{unreadable} nicht lesbar (beschädigt oder für einen anderen Schlüssel).", "{unreadable} not readable (damaged or for another key).")}</p>
                })
            }}
        </section>
    }
}

#[component]
fn NewTicketForm(tickets: RwSignal<Option<Tickets>>) -> impl IntoView {
    let kind = RwSignal::new(Kind::Bug);
    let app = RwSignal::new(String::new());
    let title = RwSignal::new(String::new());
    let text = RwSignal::new(String::new());
    let private = RwSignal::new(false);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let ready = move || {
        !busy.get() && !title.with(|t| t.trim().is_empty()) && (kind.get() == Kind::App || !app.with(String::is_empty))
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if !ready() {
            return;
        }
        let new = NewTicket {
            kind: kind.get_untracked(),
            app: app.get_untracked(),
            title: title.get_untracked(),
            text: text.get_untracked(),
        };
        let private = private.get_untracked();
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let sent = async {
                let (store, viewer) = open().await?;
                let to = if private {
                    let Some(to) = trusted_recipients(&store).await? else { return Ok(None) };
                    Some(to)
                } else {
                    None
                };
                create_ticket(&*store, &WebCrypto, &viewer, &new, to.as_deref(), &now_iso()).await.map(Some)
            }
            .await;
            busy.try_set(false);
            match sent {
                Ok(Some(ticket)) => {
                    let target = format!("{HASH}/{}", ticket.id);
                    tickets.try_update(|t| t.get_or_insert_default().tickets.insert(0, ticket));
                    // Unless the person has left the form meanwhile.
                    if view_of(&location_hash()) == View::New {
                        go(&target);
                    }
                }
                Ok(None) => {}
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    view! {
        <form class="card stack" on:submit=submit>
            <h2>{tr("Neues Ticket", "New ticket")}</h2>
            <fieldset class="field ticket-kinds">
                <legend class="field__label">{tr("Worum geht es?", "What is it about?")}</legend>
                <div class="button-row">
                    {Kind::ALL.into_iter().map(|k| view! {
                        <button type="button" class="button" class:button--selected=move || kind.get() == k
                            aria-pressed=move || (kind.get() == k).to_string() on:click=move |_| kind.set(k)>
                            {k.label()}
                        </button>
                    }).collect_view()}
                </div>
            </fieldset>
            <Show when=move || kind.get() != Kind::App>
                <label class="field">
                    <span class="field__label">{tr("App", "App")}</span>
                    <select prop:value=move || app.get() on:change=move |ev| app.set(event_target_value(&ev))>
                        <option value="">{tr("Bitte wählen", "Please choose")}</option>
                        // Stored under its German name, shown in the current language.
                        {ALL_APPS.iter().map(|a| (a.title, a.title())).chain([(HOME, HOME)]).map(|(value, name)| view! {
                            <option value=value selected=move || app.with(|a| a == value)>{name}</option>
                        }).collect_view()}
                    </select>
                </label>
            </Show>
            <label class="field">
                <span class="field__label">{tr("Titel", "Title")}</span>
                <input type="text" autocomplete="off" maxlength=MAX_TITLE.to_string()
                    prop:value=move || title.get() on:input=move |ev| title.set(event_target_value(&ev)) />
            </label>
            <label class="field">
                <span class="field__label">{tr("Beschreibung (freiwillig)", "Description (optional)")}</span>
                <textarea rows="6" maxlength=MAX_TEXT.to_string()
                    prop:value=move || text.get() on:input=move |ev| text.set(event_target_value(&ev))></textarea>
                <Show when=move || kind.get() == Kind::Bug>
                    <span class="field__hint">
                        {tr("Was hast du gemacht, was ist passiert, was hättest du erwartet? Auf welchem Gerät?", "What did you do, what happened, what did you expect? On which device?")}
                    </span>
                </Show>
            </label>
            <label class="checkbox">
                <input type="checkbox" prop:checked=move || private.get()
                    on:change=move |ev| private.set(event_target_checked(&ev)) />
                {tr("Privat melden", "Report privately")}
            </label>
            <p class="muted">
                {move || if private.get() {
                    tr("Nur die Admins und du selbst sehen dieses Ticket. Es wird auf deinem Gerät verschlüsselt.", "Only the admins and you can see this ticket. It is encrypted on your device.")
                } else {
                    tr("Alle mit einem Konto sehen dieses Ticket und deinen Benutzernamen.", "Everyone with an account sees this ticket and your username.")
                }}
            </p>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            <div>
                <button type="submit" class="button button--primary" disabled=move || !ready()>
                    {move || if busy.get() { tr("Sende …", "Sending …") } else { tr("Senden", "Send") }}
                </button>
            </div>
        </form>
    }
}

/// What someone does with a ticket.
#[derive(Clone)]
enum Action {
    Comment(String),
    Status(Status),
    Remove,
}

/// The ticket afterwards; None once it is removed.
async fn perform(id: &str, action: Action) -> Result<Option<Listed>, Error> {
    let (store, viewer) = open().await?;
    match action {
        Action::Comment(text) => add_comment(&*store, &WebCrypto, &viewer, id, &text, &now_iso()).await.map(Some),
        Action::Status(status) => {
            change_ticket(&*store, &WebCrypto, &viewer, id, |t| t.status = status).await.map(Some)
        }
        Action::Remove => remove_ticket(&*store, id).await.map(|()| None),
    }
}

#[component]
fn TicketView(id: String, tickets: RwSignal<Option<Tickets>>, busy: RwSignal<bool>) -> impl IntoView {
    let id = StoredValue::new(id);
    let comment = RwSignal::new(String::new());
    let working = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let ticket = Memo::new(move |_| {
        tickets.with(|t| t.as_ref()?.tickets.iter().find(|t| id.with_value(|id| t.id == *id)).cloned())
    });
    let user = signed_in_user().unwrap_or_default();
    let admin = is_admin(&user);
    let run = move |action: Action| {
        if working.get_untracked() {
            return;
        }
        working.set(true);
        error.set(None);
        spawn_local(async move {
            let id = id.get_value();
            let result = perform(&id, action.clone()).await;
            working.try_set(false);
            match result {
                Ok(changed) => {
                    if matches!(action, Action::Comment(_)) {
                        comment.try_set(String::new());
                    }
                    let removed = changed.is_none();
                    tickets.try_update(|t| {
                        let Some(t) = t else { return };
                        match changed {
                            Some(changed) => {
                                if let Some(entry) = t.tickets.iter_mut().find(|t| t.id == id) {
                                    *entry = changed;
                                }
                            }
                            None => t.tickets.retain(|t| t.id != id),
                        }
                    });
                    if removed && view_of(&location_hash()) == View::One(id) {
                        go(HASH);
                    }
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                    // The view shows the status that is stored, not the one just chosen.
                    tickets.try_update(|_| {});
                }
            }
        });
    };
    let remove = move |_| {
        if confirm(tr(
            "Dieses Ticket mit allen Kommentaren für alle entfernen?",
            "Remove this ticket with all comments for everyone?",
        )) {
            run(Action::Remove);
        }
    };
    let send = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        run(Action::Comment(comment.get_untracked()));
    };
    view! {
        {move || match ticket.get() {
            None => {
                let text = if busy.get() || tickets.with(Option::is_none) {
                    tr("Lade …", "Loading …")
                } else {
                    tr("Dieses Ticket gibt es nicht, oder es ist privat.", "This ticket does not exist, or it is private.")
                };
                view! { <p class="muted">{text}</p> }.into_any()
            }
            Some(t) => {
                let status = t.ticket.status;
                let may_remove = admin || t.ticket.author == user;
                view! {
                    <article class="card stack">
                        <div class="ticket__head">
                            <h2>{t.ticket.title.clone()}</h2>
                            {badges(&t)}
                        </div>
                        <p class="muted">
                            {topic(&t)} " · " {t.ticket.author.clone()} " · " {format_date_time(&t.ticket.created_at)}
                        </p>
                        {(!t.ticket.text.is_empty()).then(|| view! { <p class="ticket__text">{t.ticket.text.clone()}</p> })}
                        {t.private.then(|| view! {
                            <p class="muted">{tr("Privat: Nur die Admins und wer es gemeldet hat sehen dieses Ticket.", "Private: only the admins and the author can see this ticket.")}</p>
                        })}
                        {admin.then(|| view! {
                            <div class="field">
                                <span class="field__label">{tr("Status", "Status")}</span>
                                <div class="button-row">
                                    {Status::ALL.into_iter().map(|s| view! {
                                        <button type="button" class="button" class:button--selected=s == status
                                            aria-pressed=(s == status).to_string()
                                            disabled=move || working.get()
                                            on:click=move |_| if s != status { run(Action::Status(s)) }>
                                            {s.label()}
                                        </button>
                                    }).collect_view()}
                                </div>
                            </div>
                        })}
                        {may_remove.then(|| view! {
                            <div>
                                <button type="button" class="button button--ghost button--danger"
                                    disabled=move || working.get() on:click=remove>{tr("Ticket entfernen", "Remove ticket")}</button>
                            </div>
                        })}
                    </article>
                    {t.ticket.comments.iter().map(|c| view! {
                        <article class="card stack">
                            <p class="muted">
                                <strong>{c.author.clone()}</strong>
                                {is_admin(&c.author).then_some(tr(" (Admin)", " (admin)"))} " · " {format_date_time(&c.created_at)}
                            </p>
                            <p class="ticket__text">{c.text.clone()}</p>
                        </article>
                    }).collect_view()}
                }
                .into_any()
            }
        }}
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        // Outside the part above, so what is typed stays when the ticket changes.
        <form class="card stack" on:submit=send hidden=move || ticket.with(Option::is_none)>
            <label class="field">
                <span class="field__label">{tr("Kommentar", "Comment")}</span>
                <textarea rows="3" maxlength=MAX_TEXT.to_string()
                    prop:value=move || comment.get() on:input=move |ev| comment.set(event_target_value(&ev))></textarea>
            </label>
            <div>
                <button type="submit" class="button"
                    disabled=move || working.get() || comment.with(|c| c.trim().is_empty())>
                    {move || if working.get() { tr("Sende …", "Sending …") } else { tr("Kommentieren", "Comment") }}
                </button>
            </div>
        </form>
    }
}
