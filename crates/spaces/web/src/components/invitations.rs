//! Invitations on screen: those waiting for this person (hub and start page),
//! and in a space who is in it, whom to invite, whom to take out.

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::SpaceDocument;
use spaces_core::account::MAX_USERNAME;
use spaces_core::crypto::PublicJwk;
use spaces_core::invites::Trust;
use spaces_core::lang::tr;
use spaces_core::links::{DeviceAccess, INVITATIONS_HASH};
use spaces_core::space::{Invited, Member, is_alone};
use spaces_core::trf;

use super::sheet::sheet;
use super::workspace::option_row;
use crate::account::{add_space, cached_member, read_spaces_of, signed_in_user};
use crate::browser::{
    app_url, can_share, confirm, copy_to_clipboard, format_date_time, load_setting, share, store_setting,
};
use crate::config::{SpaceApp, app};
use crate::device::load_own_access;
use crate::editor::{Doc, SpaceEditor};
use crate::invites::{
    NewKey, Sender, Waiting, accept, answered, code_with, decline, find_person, invite, renew, staying, waiting,
    withdraw,
};
use crate::pictures::avatar;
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
            <p class="muted">{tr("Prüfcode mit ", "Check code with ")} <strong>{name}</strong> ":"</p>
            {move || match code.get() {
                None => view! { <p class="muted">{tr("Einen Moment …", "One moment …")}</p> }.into_any(),
                Some(Err(e)) => view! { <p class="banner banner--error" role="alert">{e}</p> }.into_any(),
                Some(Ok(code)) => view! {
                    <p class="safety-code">{code.into_iter().map(|c| view! { <span>{c.to_string()}</span> }).collect_view()}</p>
                }
                .into_any(),
            }}
        </div>
    }
}

/// A button to the codes for these people in a window; they are slow to work out, so only once it is open.
fn codes_button(title: &'static str, people: Vec<(String, PublicJwk)>, note: &'static str) -> impl IntoView {
    let open = RwSignal::new(false);
    view! {
        <button type="button" class="button button--ghost" on:click=move |_| open.set(true)>{title} {tr(" vergleichen", ": compare")}</button>
        {sheet(open, title, move || view! {
            {people.iter().cloned().map(|(name, key)| safety_code(name, key)).collect_view()}
            <p class="muted">{note}</p>
        })}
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
        trf!("schickt dir den neuen Schlüssel zu «{}»", "sends you the new key for “{}”", offer.space_name)
    } else {
        trf!("lädt dich zu «{}» ein", "invites you to “{}”", offer.space_name)
    };
    view! {
        <section class="card start-card stack invitation">
            <h2>{offer.from.clone()} " " {what}</h2>
            <p class="muted">{app.title()} " · " {sent}</p>
            {doubtful.then(|| view! {
                <p class="banner banner--error" role="alert">
                    {tr("Achtung: Vielleicht kommt das nicht von «", "Caution: this may not come from “")} {offer.from.clone()} {tr("». Der Schlüssel dahinter ist nicht ", "”. The key behind it is not ")}
                    {tr("der, der zu diesem Benutzernamen gehört oder den dein Konto kennt. Frag nach und vergleicht den ", "the one that belongs to this username or that your account knows. Ask them and compare the ")}
                    {tr("Prüfcode, bevor du annimmst.", "check code before you accept.")}
                </p>
            })}
            <div class="button-row">
                <button type="button" class="button button--primary" disabled=move || busy.get() on:click=move |_| answer(true)>
                    {move || if busy.get() { tr("Einen Moment …", "One moment …") } else { tr("Annehmen", "Accept") }}
                </button>
                <button type="button" class="button button--ghost" disabled=move || busy.get() on:click=move |_| answer(false)>
                    {tr("Ablehnen", "Decline")}
                </button>
                {codes_button(
                    tr("Prüfcode", "Check code"),
                    vec![(from, sender)],
                    tr("Sieht die andere Person dieselben Emojis, kommt die Einladung sicher von ihr.", "If the other person sees the same emojis, the invitation is definitely from them."),
                )}
            </div>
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
            <p class="banner" role="status">{from} {tr(" lädt dich ein. ", " invites you. ")} <a href=INVITATIONS_HASH>{tr("Ansehen", "View")}</a></p>
        })
    }
}

/// Tells the person invited, any way they like: the link only opens the app.
fn tell_button(name: String) -> impl IntoView {
    let copied = RwSignal::new(false);
    let tell = move |_| {
        spawn_local(async move {
            let text = trf!(
                "Ich habe dich in der App «{}» eingeladen. Öffne sie und nimm die Einladung an:",
                "I have invited you in the app “{}”. Open it and accept the invitation:",
                app().title()
            );
            let url = format!("{}{INVITATIONS_HASH}", app_url());
            // Closing the share sheet is an answer, too.
            if can_share() && share(tr("Einladung", "Invitation"), Some(&text), &url).await != Err(false) {
                return;
            }
            copied.try_set(copy_to_clipboard(&format!("{text} {url}")).await);
        });
    };
    view! {
        <button type="button" class="link-button" on:click=tell aria-label=trf!("{name} Bescheid geben", "Let {name} know")>
            {move || if copied.get() { tr("Nachricht kopiert ✓", "Message copied ✓") } else { tr("Bescheid geben", "Let them know") }}
        </button>
    }
}

/// Who is in the space and who is invited; inviting, taking someone out, and a new key.
pub fn people_section<D: Doc>(editor: SpaceEditor<D>) -> impl IntoView {
    let words = app().words();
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
                    error.try_set(Some(trf!(
                        "Der neue Schlüssel ist noch nicht in deinem Konto ({e}). Lass diese Seite offen und versuch es \
                         erneut – sonst öffnet nur dieses Gerät {}.", "The new key is not in your account yet ({e}). Leave this page open and try again – otherwise only this device can open {}.",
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
                    Some(member) => trf!(
                        "«{}» entfernen? {} bekommt einen neuen Schlüssel, alle anderen erhalten ihn von selbst. Was \
                         schon gespeichert ist, könnte «{}» im Verlauf weiterhin lesen, Neues nicht mehr.", "Remove “{}”? {} gets a new key, and everyone else receives it automatically. “{}” could still read in the history what is already saved, but nothing new.",
                        member.name, words.this_space, member.name
                    ),
                    None => tr("Schlüssel erneuern? Alle, die dabei sind, bekommen den neuen von selbst.", "Renew the key? All members receive the new one automatically.").to_owned(),
                };
                let warning = if missing.is_empty() {
                    String::new()
                } else {
                    trf!(
                        " Achtung: {missing} kann den neuen Schlüssel nicht von selbst bekommen und ist danach draussen, \
                         bis du neu einlädst.", " Caution: {missing} cannot receive the new key automatically and will be out until you invite them again."
                    )
                };
                if !confirm(&format!("{question}{warning}")) {
                    return Ok(None);
                }
                let new = renew(editor, stays, removed.as_ref().map(|m| m.id.clone())).await?;
                let mut text = match &removed {
                    Some(member) => trf!("«{}» ist nicht mehr dabei.", "“{}” is no longer a member.", member.name),
                    None => tr("Der Schlüssel ist erneuert.", "The key has been renewed.").to_owned(),
                };
                if !missing.is_empty() {
                    text.push_str(&trf!(" Lade neu ein, wer dabei bleiben soll: {missing}.", " Invite again whoever should stay: {missing}."));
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
                let (name, label) = (member.name.clone(), trf!("{} entfernen", "Remove {}", member.name));
                view! {
                    <li>
                        <span class="person">{avatar(&name, member.picture.as_ref())} <span>{name.clone()}{you.then_some(tr(" (du)", " (you)"))}</span></span>
                        {(!you).then(|| view! {
                            <button type="button" class="link-button" aria-label=label disabled=move || busy.get()
                                on:click=move |_| change_key(Some(member.clone()))>{tr("Entfernen", "Remove")}</button>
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
            let note = tr("Sieht die andere Person dieselben Emojis in derselben Reihenfolge, hat niemand unterwegs \
                einen Schlüssel ausgetauscht. Vergleicht sie am besten, wenn ihr euch seht oder telefoniert.", "If the other person sees the same emojis in the same order, nobody has swapped a key on the way. It is best to compare them when you meet or talk on the phone.");
            option_row(tr("Prüfcodes", "Check codes"), trf!("Freiwillig. {note}", "Optional. {note}"), codes_button(tr("Prüfcodes", "Check codes"), others, note))
        })
    };
    view! {
        <div class="stack">
            <h2>{tr("Wer dabei ist", "Members")}</h2>
            {move || if members.with(Vec::is_empty) {
                view! { <p class="muted">{tr("Noch niemand eingetragen: Wer ", "Nobody here yet: whoever opens ")} {words.content} {tr(" öffnet, erscheint hier.", " appears here.")}</p> }
                    .into_any()
            } else {
                view! { <ul class="people-list">{rows()}</ul> }.into_any()
            }}
            {move || busy.get().then(|| view! { <p class="muted" role="status">{tr("Einen Moment …", "One moment …")}</p> })}
            {move || done.get().map(|text| view! { <p class="banner" role="status">{text}</p> })}
            {move || error.get().map(|e| view! {
                <div class="banner banner--error" role="alert">
                    <p>{e}</p>
                    {unsaved_shown.get().then(|| view! {
                        <button type="button" class="button" on:click=move |_| save_key()>{tr("Erneut versuchen", "Try again")}</button>
                    })}
                </div>
            })}
            {invited_list(editor)}
            {invite_form(editor)}
            <div>
                {codes}
                {option_row(
                    tr("Schlüssel", "Key"),
                    tr("Erneuern ist selten nötig, zum Beispiel wenn jemand selbst gegangen ist, ein alter Einladungslink \
                     herumliegt oder ein Gerät verloren ging. Wer dabei ist, bekommt den neuen Schlüssel von selbst. \
                     Ältere Versionen im Verlauf bleiben mit dem alten Schlüssel verschlüsselt.", "Renewing it is rarely needed, for example if someone has left by themselves, an old invitation link is lying around or a device was lost. The members receive the new key automatically. Older versions in the history stay encrypted with the old key."),
                    view! {
                        <button type="button" class="button button--ghost" disabled=move || busy.get()
                            on:click=move |_| change_key(None)>{tr("Schlüssel erneuern …", "Renew key …")}</button>
                    },
                )}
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
        let label = trf!("Einladung für {name} zurückziehen", "Withdraw the invitation for {name}");
        view! {
            <li>
                <span>
                    {name.clone()}
                    <span class="muted">
                        {move || if is_answered.get() {
                            tr(" – abgelehnt oder noch nicht geöffnet", " – declined or not opened yet").to_owned()
                        } else {
                            trf!(" – eingeladen von {by}", " – invited by {by}")
                        }}
                    </span>
                </span>
                <span class="button-row">
                    {move || (!is_answered.get()).then(|| tell_button(name.clone()))}
                    <button type="button" class="link-button" aria-label=label disabled=move || busy.get()
                        on:click=move |_| take_back(entry.clone())>
                        {move || if is_answered.get() { tr("Aus der Liste nehmen", "Take off the list") } else { tr("Zurückziehen", "Withdraw") }}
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

/// Invites someone by username; asks first if their key is not the one known
/// from before (`known` from another space, or the last invitation). Returns
/// their name, or None if the answer was no.
async fn invite_by_name<D: Doc>(
    editor: SpaceEditor<D>,
    name: &str,
    known: Option<&PublicJwk>,
) -> Result<Option<String>, spaces_core::Error> {
    let person = find_person(name).await?;
    let changed = person.trust == Trust::Changed || known.is_some_and(|key| *key != person.key);
    if changed
        && !confirm(&trf!(
            "Der Schlüssel von «{}» ist nicht mehr derselbe wie beim letzten Mal. Vielleicht hat ihn jemand \
             ausgetauscht, um mitzulesen; vielleicht wurde auch das Konto neu angelegt. Frag im Zweifel \
             zuerst nach. Trotzdem einladen?",
            "The key of “{}” is no longer the same as last time. Perhaps someone swapped it to read along; perhaps the account was created again. If in doubt, ask first. Invite anyway?",
            person.name
        ))
    {
        return Ok(None);
    }
    invite(editor, &person).await?;
    Ok(Some(person.name))
}

/// The people of one space of another app, to invite them here too.
#[derive(Clone)]
struct Group {
    space: String,
    people: Vec<(Member, RwSignal<bool>)>,
}

#[derive(Clone)]
enum InviteCard {
    Hidden,
    Offer(Vec<Group>),
    Done { invited: Vec<String>, failed: Vec<String> },
}

/// As long as nobody else is in the space: offers to invite the people from
/// this person's spaces in another app `O`, e.g. the household in Kochen.
/// Nothing is shown if there are none, or after «Nicht jetzt» on this device.
pub fn invite_card<D: Doc, O: SpaceDocument + 'static>(
    editor: SpaceEditor<D>,
    other: &'static SpaceApp,
    title: &'static str,
    other_title: &'static str,
) -> impl IntoView {
    let key = StoredValue::new(format!(
        "{}:no-invite-card:{}",
        app().storage_prefix,
        editor.space.with_value(|s| s.id.clone())
    ));
    let state = RwSignal::new(InviteCard::Hidden);
    let busy = RwSignal::new(false);
    let alone = Memo::new(move |_| {
        editor.synced.with(|s| s.invited.is_empty() && is_alone(&s.members, cached_member().as_ref()))
    });
    let asked = StoredValue::new(false);
    Effect::new(move |_| {
        let is_off = key.with_value(|key| load_setting(key)).is_some();
        if !alone.get() || asked.get_value() || is_off || signed_in_user().is_none() {
            return;
        }
        asked.set_value(true);
        spawn_local(async move {
            // Only an offer: without a connection there is none.
            let (Ok(spaces), Some(me)) = (read_spaces_of::<O>(other, None).await, cached_member()) else { return };
            let mut seen = vec![me.id];
            let mut groups: Vec<Group> = vec![];
            for space in spaces {
                let people: Vec<Member> = space.members.into_iter().filter(|m| !seen.contains(&m.id)).collect();
                seen.extend(people.iter().map(|m| m.id.clone()));
                if !people.is_empty() {
                    let people = people.into_iter().map(|m| (m, RwSignal::new(false))).collect();
                    groups.push(Group { space: space.name, people });
                }
            }
            // With several households nobody is chosen: it is not clear which one this is for.
            if let [group] = &groups[..] {
                group.people.iter().for_each(|(_, chosen)| chosen.set(true));
            }
            if !groups.is_empty() && alone.try_get_untracked() == Some(true) {
                state.try_set(InviteCard::Offer(groups));
            }
        });
    });
    let close = move || {
        key.with_value(|key| store_setting(key, "1"));
        state.set(InviteCard::Hidden);
    };
    let send = move |groups: &[Group]| {
        if busy.get_untracked() {
            return;
        }
        let chosen: Vec<Member> = groups
            .iter()
            .flat_map(|g| &g.people)
            .filter(|(_, on)| on.get_untracked())
            .map(|(m, _)| m.clone())
            .collect();
        busy.set(true);
        spawn_local(async move {
            let (mut invited, mut failed) = (vec![], vec![]);
            // One after the other: each is noted in the space.
            for person in chosen {
                match invite_by_name(editor, &person.name, person.key.as_ref()).await {
                    Ok(Some(name)) => invited.push(name),
                    Ok(None) => {}
                    Err(e) => failed.push(format!("{}: {e}", person.name)),
                }
            }
            busy.try_set(false);
            state.try_set(InviteCard::Done { invited, failed });
        });
    };
    let offer = move |groups: Vec<Group>| {
        let rows = groups
            .iter()
            .map(|group| {
                let boxes = group
                    .people
                    .iter()
                    .map(|(person, chosen)| {
                        let chosen = *chosen;
                        view! {
                            <label class="checkbox">
                                <input type="checkbox" prop:checked=move || chosen.get()
                                    on:change=move |ev| chosen.set(event_target_checked(&ev)) />
                                {person.name.clone()}
                            </label>
                        }
                    })
                    .collect_view();
                view! {
                    <p class="muted">{trf!("Aus «{}» in {other_title}:", "From “{}” in {other_title}:", group.space)}</p>
                    <div class="invite-card__people">{boxes}</div>
                }
            })
            .collect_view();
        let nobody = {
            let chosen: Vec<_> = groups.iter().flat_map(|g| g.people.iter().map(|(_, on)| *on)).collect();
            move || !chosen.iter().any(|on| on.get())
        };
        view! {
            {rows}
            <div class="button-row">
                <button type="button" class="button button--primary" disabled=move || busy.get() || nobody()
                    on:click=move |_| send(&groups)>{move || if busy.get() { tr("Lade ein …", "Inviting …") } else { tr("Einladen", "Invite") }}</button>
                <button type="button" class="button button--ghost" disabled=move || busy.get()
                    on:click=move |_| close()>{tr("Nicht jetzt", "Not now")}</button>
            </div>
        }
    };
    move || {
        let content = match state.get() {
            InviteCard::Hidden => return None,
            InviteCard::Offer(groups) => offer(groups).into_any(),
            InviteCard::Done { invited, failed } => view! {
                {(!invited.is_empty()).then(|| view! {
                    <p role="status">{tr("Eingeladen. Die Einladung steht auf der Startseite und in der App.", "Invited. The invitation is on the home screen and in the app.")}</p>
                    <ul class="people-list">
                        {invited.into_iter().map(|name| view! { <li><span>{name.clone()}</span>{tell_button(name)}</li> }).collect_view()}
                    </ul>
                })}
                {(!failed.is_empty()).then(|| view! {
                    <div class="banner banner--error" role="alert">
                        {failed.into_iter().map(|text| view! { <p>{text}</p> }).collect_view()}
                    </div>
                })}
                <p class="muted">{tr("Weitere lädst du in den Einstellungen ein (Zahnrad oben).", "You can invite more people in the settings (gear at the top).")}</p>
                <button type="button" class="button" on:click=move |_| close()>{tr("Fertig", "Done")}</button>
            }
            .into_any(),
        };
        Some(view! { <section class="card invite-card"><h2>{title}</h2>{content}</section> })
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
            let result = invite_by_name(editor, &name.get_untracked(), None).await;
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
                <span class="field__label">{tr("Jemanden einladen", "Invite someone")}</span>
                <span class="rename-row">
                    // Somebody else's name: password managers must not offer the person's own
                    // sign-in. They go by the words around a field and by its type.
                    <input type="search" name="invite-person" autocomplete="off" autocapitalize="none"
                        spellcheck="false" placeholder=tr("z. B. anna", "e.g. anna")
                        data-1p-ignore="true" data-lpignore="true" data-bwignore="true" data-form-type="other"
                        maxlength=MAX_USERNAME.to_string()
                        prop:value=move || name.get() on:input=move |ev| { name.set(event_target_value(&ev)); error.set(None); } />
                    <button type="submit" class="button" disabled=move || busy.get() || name.with(|n| n.trim().is_empty())>
                        {move || if busy.get() { tr("Lade ein …", "Inviting …") } else { tr("Einladen", "Invite") }}
                    </button>
                </span>
            </label>
            {move || sent.get().map(|person| view! {
                <p class="banner" role="status">
                    {tr("«", "“")} {person} {tr("» ist eingeladen und sieht das auf der Startseite und in der App.", "” is invited and sees it on the home screen and in the app.")}
                </p>
            })}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
            <p class="muted">
                {tr("Gib den Benutzernamen der Person ein. Die Einladung ist für sie verschlüsselt, nur sie kann sie öffnen. Deine eigenen Geräte brauchen ", "Enter the person's username. The invitation is encrypted for them, and only they can open it. Your own devices do not need ")}
                {tr("keine: Dort reicht die Anmeldung.", "one: signing in is enough there.")}
            </p>
        </form>
    }
}

/// How to get into a space this account has no key for.
pub fn ask_for_invitation() -> impl IntoView {
    view! {
        <p class="muted">
            {tr("Bitte jemanden, der dabei ist, dich in den Einstellungen einzuladen", "Ask a member to invite you in the settings")}
            {signed_in_user().map(|user| view! { {tr(", mit deinem Benutzernamen ", ", with your username ")} <strong>{user}</strong> })}
            {tr(". Die Einladung erscheint dann hier.", ". The invitation will then appear here.")}
        </p>
    }
}
