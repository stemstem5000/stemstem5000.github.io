//! Inviting by username: key pairs, invitations, and who a space knows.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use spaces_core::account::{Keyring, merge_keyrings};
use spaces_core::crypto::{new_random_key, random_key_params};
use spaces_core::encoding::bytes_to_base64;
use spaces_core::invites::{
    CODE_EMOJIS, Offer, Trust, invitation_ids, list_invitations, move_person, offer, open_invitation, open_person_key,
    person_key, remove_invitation, safety_code, seal_offer, send_invitation,
};
use spaces_core::keypair::KeyPair;
use spaces_core::space::{
    Invited, Member, change_people, create_space_with, load_space, rekey_space, save_space, with_member,
};
use spaces_core::testing::{TestCrypto, block_on};
use spaces_core::{DataStore, Error, MemoryStore, Space, SpaceDocument, ValidationIssue};

const ID: &str = "0123456789abcdef";
const INVITE: &str = "1111111111111111";
const NOW: &str = "2026-12-23T10:00:00.000Z";
const LATER: &str = "2026-12-23T11:00:00.000Z";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Text(String);

impl SpaceDocument for Text {
    const FILE_FORMAT: &'static str = "test-text";
    const CONTENT_KEY: &'static str = "text";
    fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> {
        Ok(serde_json::from_value(value).unwrap())
    }
    fn merge(_: &Self, mine: &Self, _: &Self) -> Self {
        mine.clone()
    }
}

fn pair(store: &MemoryStore, crypto: &TestCrypto, name: &str, key: u8) -> KeyPair {
    block_on(open_person_key(store, crypto, name, &[key; 32])).unwrap()
}

fn offer_from(name: &str) -> Offer {
    offer("budget", ID, "Haushalt Bern", &[7; 32], "salz", name, NOW, false)
}

#[test]
fn an_invitation_is_only_for_the_person_invited() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (anna, berta, eve) =
        (pair(&store, &crypto, "anna", 1), pair(&store, &crypto, "berta", 2), pair(&store, &crypto, "eve", 3));
    let to = block_on(person_key(&store, "berta")).unwrap().unwrap();
    assert_eq!(to, berta.public);
    block_on(send_invitation(&store, &crypto, &anna, "berta", &to, INVITE, &offer_from("anna"))).unwrap();

    let got = block_on(list_invitations(&store, &crypto, &berta, "berta")).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].offer.clone(), got[0].sender.clone()), (offer_from("anna"), anna.public.clone()));
    assert_eq!(got[0].offer.raw_key(), Some(vec![7; 32]));

    // Nobody else opens it, not even who sent it, and it shows neither sender nor space.
    let text = block_on(store.read(&format!("invites/berta/{INVITE}.json"))).unwrap().unwrap().text;
    for other in [&anna, &eve] {
        assert_eq!(block_on(open_invitation(&crypto, other, INVITE, &text)), None);
    }
    for secret in ["anna", "Bern", "budget", ID, &anna.public.x, &bytes_to_base64(&[7; 32])] {
        assert!(!text.contains(secret), "{secret}");
    }
    // Bound to its id.
    assert_eq!(block_on(open_invitation(&crypto, &berta, "2222222222222222", &text)), None);

    block_on(remove_invitation(&store, "berta", INVITE)).unwrap();
    block_on(remove_invitation(&store, "berta", INVITE)).unwrap();
    assert!(block_on(invitation_ids(&store, "berta")).unwrap().is_empty());
}

#[test]
fn an_invitation_in_someone_elses_name_shows_the_real_sender() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (anna, berta, eve) =
        (pair(&store, &crypto, "anna", 1), pair(&store, &crypto, "berta", 2), pair(&store, &crypto, "eve", 3));
    let mut keyring = Keyring::default();
    keyring.remember_person("anna", &anna.public, NOW);

    let text = block_on(seal_offer(&crypto, &eve, &berta.public, INVITE, &offer_from("anna"))).unwrap();
    let got = block_on(open_invitation(&crypto, &berta, INVITE, &text)).unwrap();
    assert_eq!(got.sender, eve.public);
    assert_eq!(keyring.trust(&got.offer.from, &got.sender), Trust::Changed);
}

#[test]
fn the_account_remembers_peoples_keys() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (one, two) = (pair(&store, &crypto, "berta", 1).public, pair(&store, &crypto, "x", 2).public);
    let mut mine = Keyring::default();
    assert_eq!(mine.trust("berta", &one), Trust::New);
    mine.remember_person("berta", &one, NOW);
    assert_eq!(mine.trust("berta", &one), Trust::Known);
    // A new username keeps the key, a new key does not pass for the old one.
    assert_eq!(mine.trust("berta.b", &one), Trust::Known);
    assert_eq!(mine.trust("berta", &two), Trust::Changed);
    let mut both = mine.clone();
    both.remember_person("carl", &two, NOW);
    assert_eq!(both.trust("berta", &two), Trust::Changed);

    let mut theirs = Keyring::default();
    theirs.remember_person("berta", &two, LATER);
    for merged in [merge_keyrings(&theirs, &mine), merge_keyrings(&mine, &theirs)] {
        assert_eq!(merged.people, theirs.people);
    }
}

#[test]
fn a_replaced_key_comes_back_and_the_pair_moves_with_the_username() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (anna, berta) = (pair(&store, &crypto, "anna", 1), pair(&store, &crypto, "berta", 2));
    pair(&store, &crypto, "eve", 3);
    let eves = block_on(store.read("keys/eve.json")).unwrap().unwrap().text;
    let sha = block_on(store.read("keys/berta.json")).unwrap().unwrap().sha;
    block_on(store.write("keys/berta.json", &eves, Some(&sha), "x")).unwrap();
    assert_ne!(block_on(person_key(&store, "berta")).unwrap().unwrap(), berta.public);
    assert_eq!(pair(&store, &crypto, "berta", 2), berta);
    assert_eq!(block_on(person_key(&store, "berta")).unwrap().unwrap(), berta.public);

    block_on(send_invitation(&store, &crypto, &anna, "berta", &berta.public, INVITE, &offer_from("anna"))).unwrap();
    block_on(move_person(&store, "berta", "bea")).unwrap();
    assert_eq!(pair(&store, &crypto, "bea", 2), berta);
    assert_eq!(block_on(person_key(&store, "berta")).unwrap(), None);
    assert_eq!(block_on(list_invitations(&store, &crypto, &berta, "bea")).unwrap().len(), 1);
}

#[test]
fn both_people_see_the_same_code() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let (a, b, e) = (
        pair(&store, &crypto, "a1", 1).public,
        pair(&store, &crypto, "b1", 2).public,
        pair(&store, &crypto, "e1", 3).public,
    );
    let code = block_on(safety_code(&crypto, &a, &b)).unwrap();
    assert_eq!(code, block_on(safety_code(&crypto, &b, &a)).unwrap());
    assert_ne!(code, block_on(safety_code(&crypto, &a, &e)).unwrap());
    assert_eq!(code.len(), 12);
    let different: std::collections::HashSet<char> = CODE_EMOJIS.into_iter().collect();
    assert_eq!(different.len(), 256);
}

#[test]
fn a_space_lists_who_is_invited_until_they_are_in() {
    let (store, crypto) = (MemoryStore::new(), TestCrypto::new());
    let key = pair(&store, &crypto, "berta", 2).public;
    let (kdf, (_, space_key)) = (random_key_params(&crypto), block_on(new_random_key(&crypto)).unwrap());
    let space = Space { id: ID.into(), key: space_key };
    let anna = Member { id: "aaaaaaaaaaaaaaaa".into(), name: "anna".into(), key: None, picture: None };
    let berta = Member { id: "bbbbbbbbbbbbbbbb".into(), name: "berta".into(), key: Some(key.clone()), picture: None };
    let base =
        block_on(create_space_with(&store, &crypto, &space, &kdf, "WG", Text("a".into()), vec![anna.clone()], NOW))
            .unwrap();
    let invited =
        Invited { id: INVITE.into(), name: "berta".into(), key: key.clone(), by: "anna".into(), at: NOW.into() };
    let with_invite = block_on(change_people::<_, Text>(&store, &crypto, &space, 0, NOW, |_, list| {
        list.push(invited.clone());
        Ok(())
    }))
    .unwrap();
    assert_eq!(with_invite.invited, [invited]);

    // Someone saves from before the invitation: it stays.
    let saved = block_on(save_space(&store, &crypto, &space, &base, "WG", Text("b".into()), None, NOW)).unwrap().synced;
    assert_eq!(saved.invited, with_invite.invited);

    let joined = block_on(save_space(&store, &crypto, &space, &saved, "WG", Text("b".into()), Some(&berta), NOW))
        .unwrap()
        .synced;
    assert!(joined.invited.is_empty());
    assert_eq!(joined.members, [anna.clone(), berta.clone()]);
    // A device that has not read its key yet does not take it out of the list.
    assert_eq!(with_member(&joined.members, &Member { key: None, ..berta.clone() }), None);

    // Berta stays, Anna's key is new; the old key opens nothing.
    let (_, fresh) = block_on(new_random_key(&crypto)).unwrap();
    let kdf = random_key_params(&crypto);
    let (next, _) =
        block_on(rekey_space(&store, &crypto, &space, &joined, fresh, &kdf, joined.members.clone(), vec![], NOW))
            .unwrap();
    let latest = block_on(load_space::<_, Text>(&store, &crypto, &next, 0)).unwrap().unwrap();
    assert_eq!(latest.members, [anna, berta]);
    assert_eq!(block_on(load_space::<_, Text>(&store, &crypto, &space, 0)).unwrap_err(), Error::Decryption);
}
