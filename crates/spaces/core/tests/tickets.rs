//! Tickets: public ones for everyone, private ones for the admins and the author.

use spaces_core::crypto::Crypto;
use spaces_core::testing::{TestCrypto, block_on};
use spaces_core::tickets::{
    Kind, MAX_TITLE, NewTicket, Status, Viewer, add_comment, change_ticket, create_ticket, list_tickets,
    open_admin_key, recipients, remove_ticket,
};
use spaces_core::{DataStore, MemoryStore};

const ADMIN: &str = spaces_core::app::OWNER;
fn admin_file() -> String {
    format!("tickets/admins/{ADMIN}.json")
}
const NOW: &str = "2026-12-21T10:00:00.000Z";
const LATER: &str = "2026-12-21T11:00:00.000Z";

type Person = Viewer<[u8; 32]>;

fn person(name: &str, key: u8) -> Person {
    Viewer { username: name.into(), key: [key; 32], admin: None }
}

fn admin(store: &MemoryStore, crypto: &TestCrypto) -> Person {
    let key = [9; 32];
    let admin = block_on(open_admin_key(store, crypto, ADMIN, &key)).unwrap();
    Viewer { username: ADMIN.into(), key, admin: Some(admin) }
}

fn wish(title: &str) -> NewTicket {
    NewTicket { kind: Kind::Feature, app: "Kochen".into(), title: title.into(), text: "Geheime Details".into() }
}

fn titles(store: &MemoryStore, crypto: &TestCrypto, viewer: &Person) -> Vec<String> {
    block_on(list_tickets(store, crypto, viewer)).unwrap().tickets.into_iter().map(|t| t.ticket.title).collect()
}

#[test]
fn everyone_sees_public_tickets_newest_first() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (anna, ben) = (person("anna", 1), person("ben", 2));
    block_on(create_ticket(&store, &crypto, &anna, &wish(" Einkaufsliste "), None, NOW)).unwrap();
    block_on(create_ticket(&store, &crypto, &ben, &wish("Druckansicht"), None, LATER)).unwrap();
    assert_eq!(titles(&store, &crypto, &anna), ["Druckansicht", "Einkaufsliste"]);
    assert_eq!(titles(&store, &crypto, &ben), ["Druckansicht", "Einkaufsliste"]);
}

#[test]
fn only_admins_and_the_author_see_a_private_ticket() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (anna, ben, admin) = (person("anna", 1), person("ben", 2), admin(&store, &crypto));
    let to = block_on(recipients(&store)).unwrap();
    let made = block_on(create_ticket(&store, &crypto, &anna, &wish("Vertraulich"), Some(&to), NOW)).unwrap();
    assert!(made.private);

    assert_eq!(titles(&store, &crypto, &anna), ["Vertraulich"]);
    assert_eq!(titles(&store, &crypto, &admin), ["Vertraulich"]);
    let others = block_on(list_tickets(&store, &crypto, &ben)).unwrap();
    assert!(others.tickets.is_empty());
    assert_eq!(others.unreadable, 1);

    // Neither the file nor the commit says what it is about or from whom.
    for version in store.versions(&format!("tickets/{}.json", made.id)) {
        for secret in ["Vertraulich", "Geheime Details", "anna", "Kochen", "feature"] {
            assert!(!version.text.contains(secret) && !version.message.contains(secret), "{secret} is readable");
        }
    }
}

#[test]
fn a_private_ticket_stays_private_when_it_is_answered() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (anna, ben, admin) = (person("anna", 1), person("ben", 2), admin(&store, &crypto));
    let to = block_on(recipients(&store)).unwrap();
    let id = block_on(create_ticket(&store, &crypto, &anna, &wish("Vertraulich"), Some(&to), NOW)).unwrap().id;
    block_on(add_comment(&store, &crypto, &admin, &id, "Danke, schaue ich an", LATER)).unwrap();
    block_on(change_ticket(&store, &crypto, &admin, &id, |t| t.status = Status::Planned)).unwrap();

    let seen = block_on(list_tickets(&store, &crypto, &anna)).unwrap().tickets.remove(0);
    assert!(seen.private);
    assert_eq!(seen.ticket.status, Status::Planned);
    assert_eq!(seen.ticket.comments[0].text, "Danke, schaue ich an");
    assert_eq!(seen.ticket.comments[0].author, ADMIN);
    assert!(titles(&store, &crypto, &ben).is_empty());
    assert!(block_on(add_comment(&store, &crypto, &ben, &id, "Hallo", LATER)).is_err());
    let text = block_on(store.read(&format!("tickets/{id}.json"))).unwrap().unwrap().text;
    assert!(!text.contains("Danke"));
}

#[test]
fn a_private_ticket_without_an_admin_key_is_not_sent() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let to = block_on(recipients(&store)).unwrap();
    assert!(to.is_empty());
    assert!(block_on(create_ticket(&store, &crypto, &person("anna", 1), &wish("X"), Some(&to), NOW)).is_err());
    assert!(store.files.borrow().is_empty());
}

#[test]
fn the_admins_key_is_made_once_and_a_replaced_one_comes_back() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let first = admin(&store, &crypto).admin.unwrap();
    assert_eq!(admin(&store, &crypto).admin.unwrap(), first);
    assert_eq!(store.versions(&admin_file()).len(), 1);

    // Someone puts their own public key there.
    let file = block_on(store.read(&admin_file())).unwrap().unwrap();
    let (_, other) = block_on(crypto.generate_agreement_key()).unwrap();
    let forged = file.text.replace(&first.pair.public.x, &other.x).replace(&first.pair.public.y, &other.y);
    block_on(store.write(&admin_file(), &forged, Some(&file.sha), "x")).unwrap();
    assert_eq!(block_on(recipients(&store)).unwrap()[0].key, other);
    assert_eq!(admin(&store, &crypto).admin.unwrap(), first);
    assert_eq!(block_on(recipients(&store)).unwrap()[0].key, first.pair.public);

    // Or removes the file.
    let file = block_on(store.read(&admin_file())).unwrap().unwrap();
    block_on(store.remove(&admin_file(), &file.sha, "x")).unwrap();
    assert_eq!(admin(&store, &crypto).admin.unwrap(), first);
}

#[test]
fn input_is_checked_and_trimmed() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let anna = person("anna", 1);
    let create = |new: &NewTicket| block_on(create_ticket(&store, &crypto, &anna, new, None, NOW));
    assert!(create(&wish("  ")).is_err());
    assert!(create(&wish(&"ä".repeat(MAX_TITLE + 1))).is_err());
    assert_eq!(create(&wish(&"ä".repeat(MAX_TITLE))).unwrap().ticket.status, Status::Open);
    // A new app is about none of the existing ones.
    assert_eq!(create(&NewTicket { kind: Kind::App, ..wish("Reisen") }).unwrap().ticket.app, "");
}

#[test]
fn damaged_and_removed_tickets_do_not_break_the_list() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let anna = person("anna", 1);
    let id = block_on(create_ticket(&store, &crypto, &anna, &wish("Weg"), None, NOW)).unwrap().id;
    block_on(create_ticket(&store, &crypto, &anna, &wish("Bleibt"), None, NOW)).unwrap();
    block_on(store.write("tickets/0123456789abcdef.json", "{}", None, "x")).unwrap();
    block_on(remove_ticket(&store, &id)).unwrap();
    let list = block_on(list_tickets(&store, &crypto, &anna)).unwrap();
    assert_eq!(list.tickets.len(), 1);
    assert_eq!(list.unreadable, 1);
    assert!(block_on(add_comment(&store, &crypto, &anna, &id, "Hallo", LATER)).is_err());
}
