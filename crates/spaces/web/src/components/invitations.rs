//! Invitations on screen: those waiting for this person (hub and start page),
//! and in a space who is in it, whom to invite, whom to take out.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::account::MAX_USERNAME;
use spaces_core::crypto::PublicJwk;
use spaces_core::invites::Trust;
use spaces_core::links::{DeviceAccess, INVITATIONS_HASH};
use spaces_core::space::{Invited, Member};

use super::workspace::fold;
use crate::account::{add_space, cached_member, signed_in_user};
use crate::browser::{app_url, can_share, confirm, copy_to_clipboard, format_date_time, share};
use crate::config::{SpaceApp, app};
use crate::device::load_own_access;
use crate::editor::{Doc, SpaceEditor};
use crate::invites::{
    NewKey, Sender, Waiting, accept, answered, code_with, decline, find_person, invite, renew, staying, waiting,
    withdraw,
};
use crate::state::Spaces;

/// The emojis both people see if nobody exchanged a key (see
/// `spaces_core::invites::safety_code`), in rows of four.
fn safety_code(name: String, key: PublicJwk) -> impl IntoView {
    let code = RwSignal::new(None::<Result<Vec<char>, String>>);
    spawn_local(async move {
        code.try_set(Some(code_with(&key).await.map_err(|e| e.to_string())));
    });
    view! {
        <div>
            <p class="muted">"Prüfcode mit " <strong>{name}</strong> ":"</p>
            {move || match code.get() {
                None => view! { <p class="muted">"Einen Moment …"</p> }.into_any(),
                Some(Err(e)) => view! { <p class="banner banner--error" role="alert">{e}</p> }.into_any(),
                Some(Ok(code)) => view! {
                    <p class="safety-code">{code.into_iter().map(|c| view! { <span>{c.to_string()}</span> }).collect_view()}</p>
                }
                .into_any(),
            }}
        </div>
    }
}

/// A folded line with the codes for these people; they are slow to work out, so only once it is open.
fn codes_fold(title: &'static str, people: Vec<(String, PublicJwk)>, note: &'static str) -> impl IntoView {
    let opened = RwSignal::new(false);
    view! {
        <div on:click=move |_| opened.set(true)>
            {fold(title, "freiwillig vergleichen".to_owned(), view! {
                {move || opened.get().then(|| {
                    people.iter().cloned().map(|(name, key)| safety_code(name, key)).collect_view()
                })}
                <p class="muted">{note}</p>
            })}
        </div>
    }
}

/// Reads the invitations waiting for this person into `list` (best effort).
pub fn load_waiting(list: RwSignal<Vec<Waiting>>) {
    spawn_local(async move {
        if let Ok(found) = waiting().await {
            list.try_set(found);
        }
    });
}

/// The invitations waiting for an answer, for these apps. New keys for spaces
/// the person is in are left out: opening the space takes them (`renewals`:
/// where it could not, they are shown). `on_accepted` gets the app and the space's id and name.
pub fn waiting_cards(
    list: RwSignal<Vec<Waiting>>,
    apps: Vec<&'static SpaceApp>,
    renewals: bool,
    on_accepted: Callback<(&'static SpaceApp, String, String)>,
) -> impl IntoView {
    move || {
        let cards: Vec<_> = list
            .get()
            .into_iter()
            .filter(|w| renewals || !w.invitation.offer.renewal)
            .filter_map(|w| apps.iter().find(|app| w.is_for(app)).map(|app| waiting_card(list, app, w, on_accepted)))
            .collect();
        cards.into_view()
    }
}

fn waiting_card(
    list: RwSignal<Vec<Waiting>>,
    app: &'static SpaceApp,
    waiting: Waiting,
    on_accepted: Callback<(&'static SpaceApp, String, String)>,
) -> impl IntoView {
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let offer = waiting.invitation.offer.clone();
    let (from, sender) = (offer.from.clone(), waiting.invitation.sender.clone());
    let doubtful = waiting.sender == Sender::Doubtful;
    let id = StoredValue::new(waiting.invitation.id.clone());
    let waiting = StoredValue::new(waiting);
    let gone = move || {
        list.try_update(|l| l.retain(|w| w.invitation.id != id.get_value()));
    };
    let answer = move |yes: bool| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        let waiting = waiting.get_value();
        spawn_local(async move {
            let result = if yes { accept(app, &waiting).await } else { decline(&waiting).await };
            busy.try_set(false);
            match result {
                Ok(()) => {
                    let offer = waiting.invitation.offer;
                    gone();
                    if yes {
                        on_accepted.run((app, offer.space_id, offer.space_name));
                    }
                }
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };
    let sent = format_date_time(&offer.sent_at);
    let what = if offer.renewal {
        format!("schickt dir den neuen Schlüssel zu «{}»", offer.space_name)
    } else {
        format!("lädt dich zu «{}» ein", offer.space_name)
    };
    view! {
        <section class="card start-card stack invitation">
            <h2>{offer.from.clone()} " " {what}</h2>
            <p class="muted">{app.title} " · " {sent}</p>
            {doubtful.then(|| view! {
                <p class="banner banner--error" role="alert">
                    "Achtung: Vielleicht kommt das nicht von «" {offer.from.clone()} "». Der Schlüssel dahinter ist nicht "
                    "der, der zu diesem Benutzernamen gehört oder den dein Konto kennt. Frag nach und vergleicht den "
                    "Prüfcode, bevor du annimmst."
                </p>
            })}
            <div class="button-row">
                <button type="button" class="button button--primary" disabled=move || busy.get() on:click=move |_| answer(true)>
                    {move || if busy.get() { "Einen Moment …" } else { "Annehmen" }}
                </button>
                <button type="button" class="button button--ghost" disabled=move || busy.get() on:click=move |_| answer(false)>
                    "Ablehnen"
                </button>
            </div>
            {codes_fold(
                "Prüfcode",
                vec![(from, sender)],
                "Sieht die andere Person dieselben Emojis, kommt die Einladung sicher von ihr.",
            )}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </section>
    }
}

/// On an app's own pages: the invitations to its spaces. Accepting one puts the
/// space on this device and opens it with `on_open`.
pub fn own_waiting_cards(spaces: Spaces, renewals: bool, on_open: Callback<String>) -> impl IntoView {
    let accepted = Callback::new(move |(_, id, name): (&'static SpaceApp, String, String)| {
        let Some(token) = load_own_access() else { return };
        spaces.add_created(&DeviceAccess { space_id: id.clone(), token }, &name);
        on_open.run(id);
    });
    waiting_cards(spaces.waiting, vec![app()], renewals, accepted)
}

/// In an open space: that an invitation waits, with the way there.
pub fn waiting_notice() -> impl IntoView {
    let list = use_context::<Spaces>().map(|s| s.waiting);
    move || {
        let from = list?.with(|l| {
            l.iter().find(|w| w.is_for(app()) && !w.invitation.offer.renewal).map(|w| w.invitation.offer.from.clone())
        })?;
        Some(view! {
            <p class="banner" role="status">{from} " lädt dich ein. " <a href=INVITATIONS_HASH>"Ansehen"</a></p>
        })
    }
}

/// Tells the person invited, any way they like: the link only opens the app.
fn tell_button(name: String) -> impl IntoView {
    let copied = RwSignal::new(false);
    let tell = move |_| {
        spawn_local(async move {
            let text =
                format!("Ich habe dich in der App «{}» eingeladen. Öffne sie und nimm die Einladung an:", app().title);
            let url = format!("{}{INVITATIONS_HASH}", app_url());
            // Closing the share sheet is an answer, too.
            if can_share() && share("Einladung", Some(&text), &url).await != Err(false) {
                return;
            }
            copied.try_set(copy_to_clipboard(&format!("{text} {url}")).await);
        });
    };
    view! {
        <button type="button" class="link-button" on:click=tell aria-label=format!("{name} Bescheid geben")>
            {move || if copied.get() { "Nachricht kopiert ✓" } else { "Bescheid geben" }}
        </button>
    }
}

/// Who is in the space and who is invited; inviting, taking someone out, and a new key.
pub fn people_section<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let words = app().words;
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let done = RwSignal::new(None::<String>);
    // A new key that did not get into the account yet: kept here to try again.
    let unsaved = StoredValue::new(None::<NewKey>);
    let unsaved_shown = RwSignal::new(false);
    let save_key = move || {
        spawn_local(async move {
            let Some(new) = unsaved.get_value() else { return };
            match add_space(&new.space_id, &new.raw, &new.salt, &new.name).await {
                Ok(()) => {
                    unsaved.try_set_value(None);
                    unsaved_shown.try_set(false);
                    error.try_set(None);
                }
                Err(e) => {
                    unsaved_shown.try_set(true);
                    error.try_set(Some(format!(
                        "Der neue Schlüssel ist noch nicht in deinem Konto ({e}). Lass diese Seite offen und versuch es \
                         erneut – sonst öffnet nur dieses Gerät {}.",
                        words.content
                    )));
                }
            }
        });
    };
    // A new key for all but `removed`.
    let change_key = move |removed: Option<Member>| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        done.set(None);
        spawn_local(async move {
            let result = async {
                let stays = staying(editor, removed.as_ref().map(|m| m.id.as_str())).await?;
                let missing = stays.missing.join(", ");
                let question = match &removed {
                    Some(member) => format!(
                        "«{}» entfernen? {} bekommt einen neuen Schlüssel, alle anderen erhalten ihn von selbst. Was \
                         schon gespeichert ist, könnte «{}» im Verlauf weiterhin lesen, Neues nicht mehr.",
                        member.name, words.this_space, member.name
                    ),
                    None => "Schlüssel erneuern? Alle, die dabei sind, bekommen den neuen von selbst.".to_owned(),
                };
                let warning = if missing.is_empty() {
                    String::new()
                } else {
                    format!(
                        " Achtung: {missing} kann den neuen Schlüssel nicht von selbst bekommen und ist danach draussen, \
                         bis du neu einlädst."
                    )
                };
                if !confirm(&format!("{question}{warning}")) {
                    return Ok(None);
                }
                let new = renew(editor, stays, removed.as_ref().map(|m| m.id.clone())).await?;
                let mut text = match &removed {
                    Some(member) => format!("«{}» ist nicht mehr dabei.", member.name),
                    None => "Der Schlüssel ist erneuert.".to_owned(),
                };
                if !missing.is_empty() {
                    text.push_str(&format!(" Lade neu ein, wer dabei bleiben soll: {missing}."));
                }
                Ok::<_, spaces_core::Error>(Some((new, text)))
            }
            .await;
            busy.try_set(false);
            match result {
                Ok(Some((new, text))) => {
                    unsaved.try_set_value(Some(new));
                    done.try_set(Some(text));
                    save_key();
                }
                Ok(None) => {}
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
        });
    };

    let me = StoredValue::new(cached_member().map(|m| m.id));
    let members = Memo::new(move |_| editor.synced.with(|s| s.members.clone()));
    let rows = move || {
        members
            .get()
            .into_iter()
            .map(|member| {
                let you = me.with_value(|me| me.as_deref() == Some(member.id.as_str()));
                let (name, label) = (member.name.clone(), format!("{} entfernen", member.name));
                view! {
                    <li>
                        <span>{name}{you.then_some(" (du)")}</span>
                        {(!you).then(|| view! {
                            <button type="button" class="link-button" aria-label=label disabled=move || busy.get()
                                on:click=move |_| change_key(Some(member.clone()))>"Entfernen"</button>
                        })}
                    </li>
                }
            })
            .collect_view()
    };
    let codes = move || {
        let others: Vec<_> = members
            .get()
            .into_iter()
            .filter(|m| me.with_value(|me| me.as_deref() != Some(m.id.as_str())))
            .filter_map(|m| m.key.map(|key| (m.name, key)))
            .collect();
        (!others.is_empty()).then(|| {
            codes_fold(
                "Prüfcodes",
                others,
                "Sieht die andere Person dieselben Emojis in derselben Reihenfolge, hat niemand unterwegs einen \
                 Schlüssel ausgetauscht. Vergleicht sie am besten, wenn ihr euch seht oder telefoniert.",
            )
        })
    };
    view! {
        <div class="stack">
            <h2>"Wer dabei ist"</h2>
            {move || if members.with(Vec::is_empty) {
                view! { <p class="muted">"Noch niemand eingetragen: Wer " {words.content} " öffnet, erscheint hier."</p> }
                    .into_any()
            } else {
                view! { <ul class="people-list">{rows()}</ul> }.into_any()
            }}
            {move || busy.get().then(|| view! { <p class="muted" role="status">"Einen Moment …"</p> })}
            {move || done.get().map(|text| view! { <p class="banner" role="status">{text}</p> })}
            {move || error.get().map(|e| view! {
                <div class="banner banner--error" role="alert">
                    <p>{e}</p>
                    {unsaved_shown.get().then(|| view! {
                        <button type="button" class="button" on:click=move |_| save_key()>"Erneut versuchen"</button>
                    })}
                </div>
            })}
            {invited_list(editor)}
            {invite_form(editor)}
            <div>
                {codes}
                {fold("Schlüssel erneuern", "alle bleiben dabei".to_owned(), view! {
                    <p class="muted">
                        "Nötig ist das selten, zum Beispiel wenn jemand selbst gegangen ist, ein alter Einladungslink "
                        "herumliegt oder ein Gerät verloren ging. Wer dabei ist, bekommt den neuen Schlüssel von selbst. "
                        "Ältere Versionen im Verlauf bleiben mit dem alten Schlüssel verschlüsselt."
                    </p>
                    <div>
                        <button type="button" class="button button--ghost" disabled=move || busy.get()
                            on:click=move |_| change_key(None)>"Schlüssel erneuern …"</button>
                    </div>
                })}
            </div>
        </div>
    }
}

/// The open invitations, for everyone in the space.
fn invited_list<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let invited = Memo::new(move |_| editor.synced.with(|s| s.invited.clone()));
    let without_file = RwSignal::new(Vec::<String>::new());
    Effect::new(move |_| {
        let list = invited.get();
        if !list.is_empty() {
            spawn_local(async move {
                without_file.try_set(answered(&list).await);
            });
        }
    });
    let take_back = move |entry: Invited| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            if let Err(e) = withdraw(editor, &entry).await {
                error.try_set(Some(e.to_string()));
            }
            busy.try_set(false);
        });
    };
    let row = move |entry: Invited| {
        let id = entry.id.clone();
        let is_answered = Signal::derive(move || without_file.with(|l| l.contains(&id)));
        let (name, by) = (entry.name.clone(), entry.by.clone());
        let label = format!("Einladung für {name} zurückziehen");
        view! {
            <li>
                <span>
                    {name.clone()}
                    <span class="muted">
                        {move || if is_answered.get() {
                            " – abgelehnt oder noch nicht geöffnet".to_owned()
                        } else {
                            format!(" – eingeladen von {by}")
                        }}
                    </span>
                </span>
                <span class="button-row">
                    {move || (!is_answered.get()).then(|| tell_button(name.clone()))}
                    <button type="button" class="link-button" aria-label=label disabled=move || busy.get()
                        on:click=move |_| take_back(entry.clone())>
                        {move || if is_answered.get() { "Aus der Liste nehmen" } else { "Zurückziehen" }}
                    </button>
                </span>
            </li>
        }
    };
    view! {
        {move || invited.with(|l| !l.is_empty()).then(|| view! {
            <ul class="people-list">{invited.get().into_iter().map(row).collect_view()}</ul>
        })}
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
    }
}

/// Invite someone by their username.
fn invite_form<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let sent = RwSignal::new(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        error.set(None);
        sent.set(None);
        spawn_local(async move {
            let result = async {
                let person = find_person(&name.get_untracked()).await?;
                if person.trust == Trust::Changed
                    && !confirm(&format!(
                        "Der Schlüssel von «{}» ist nicht mehr derselbe wie beim letzten Mal. Vielleicht hat ihn jemand \
                         ausgetauscht, um mitzulesen; vielleicht wurde auch das Konto neu angelegt. Frag im Zweifel \
                         zuerst nach. Trotzdem einladen?",
                        person.name
                    ))
                {
                    return Ok(None);
                }
                invite(editor, &person).await?;
                Ok::<_, spaces_core::Error>(Some(person.name))
            }
            .await;
            match result {
                Ok(Some(person)) => {
                    name.try_set(String::new());
                    sent.try_set(Some(person));
                }
                Ok(None) => {}
                Err(e) => {
                    error.try_set(Some(e.to_string()));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <form class="stack" on:submit=submit>
            <label class="field">
                <span class="field__label">"Jemanden einladen"</span>
                <span class="rename-row">
                    // Somebody else's name: password managers must not offer the person's own
                    // sign-in. They go by the words around a field and by its type.
                    <input type="search" name="invite-person" autocomplete="off" autocapitalize="none"
                        spellcheck="false" placeholder="z. B. anna"
                        data-1p-ignore="true" data-lpignore="true" data-bwignore="true" data-form-type="other"
                        maxlength=MAX_USERNAME.to_string()
                        prop:value=move || name.get() on:input=move |ev| { name.set(event_target_value(&ev)); error.set(None); } />
                    <button type="submit" class="button" disabled=move || busy.get() || name.with(|n| n.trim().is_empty())>
                        {move || if busy.get() { "Lade ein …" } else { "Einladen" }}
                    </button>
                </span>
            </label>
            {move || sent.get().map(|person| view! {
                <p class="banner" role="status">
                    "«" {person} "» ist eingeladen und sieht das auf der Startseite und in der App."
                </p>
            })}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            <p class="muted">
                "Gib den Benutzernamen der Person ein. Die Einladung ist für sie verschlüsselt, nur sie kann sie öffnen. Deine eigenen Geräte brauchen "
                "keine: Dort reicht die Anmeldung."
            </p>
        </form>
    }
}

/// How to get into a space this account has no key for.
pub fn ask_for_invitation() -> impl IntoView {
    view! {
        <p class="muted">
            "Bitte jemanden, der dabei ist, dich unter «Mehr» einzuladen"
            {signed_in_user().map(|user| view! { ", mit deinem Benutzernamen " <strong>{user}</strong> })}
            ". Die Einladung erscheint dann hier."
        </p>
    }
}
