# Spaces

Shared, encrypted spaces for all apps: accounts, encryption, sharing, saving, merging and the interface for them.
[ARCHITECTURE.md](../../ARCHITECTURE.md) gives an overview with diagrams; the details are here.

| Folder | Content |
|---|---|
| `core/` | `spaces-core`: everything without a browser, tested with `cargo test`. The feature `test-support` provides pure Rust implementations for the tests of the apps. |
| `web/` | `spaces-web`: WebCrypto, GitHub API, IndexedDB, local storage, Leptos views |

**Terms**

- **Space** («Bereich»): an encrypted file with its own key in the data repository, for one person or several, e.g. a budget or a recipe
  book. Every app has its folder there (`data_dir`). The files are under `households/` because Kochen was the first app; the name is part of
  the format and stays.
- **Token**: the access to the data repository, one per person. It loads and saves files, but cannot read them.
- **Account**: `users/<username>.json`, with a person's key ring across all apps.
- **Admin**: whoever hands out access. The admin cannot read any content.

## Use in an app

1. The app's document describes its name and how it is read and merged:

   ```rust
   impl spaces_core::SpaceDocument for Budget {
       const FILE_FORMAT: &'static str = "budget-space";
       const CONTENT_KEY: &'static str = "budget";
       fn validate(value: Value) -> Result<Self, Vec<ValidationIssue>> { … }
       fn merge(base: &Self, mine: &Self, theirs: &Self) -> Self { … }
   }
   ```

2. A `pub const SPACE_APP: SpaceApp` (from `spaces-core`) in the app's `core`, and `spaces_web::configure(&SPACE_APP)` once at the start. It
   holds the names, the storage prefix, the data repository and the folder in it.
3. `space_gate` opens the active space, `SpaceEditor` saves, `SpaceSwitcher` switches.

## Access

The admin creates a token per person and sends it as a personal access link (`#admin` in the hub). All apps run at the same address and share
it, so one link is enough for all. When opening it for the first time, the person creates an account. Links carry their data in the fragment,
which never goes to a server.

- Someone without access creates a link with name and message at `#zugang` and sends it to the admin.
- New tokens do not expire. Older links name a date: from 30 days before it, after it, and when GitHub rejects the token, the app shows a field
  for a new link (`components/access.rs`). The new token goes into the account; other devices fetch it from there.
- A token belongs to at most one account.
- All tokens run through the admin's GitHub account, so git alone does not show who saved. Every device therefore appends the username to the
  commit message (`Von: anna`). This is a statement by the device, not proof.

## Account

The account has its own random key, which encrypts the **key ring**: the keys of all the person's spaces in all apps. This account key is in
the file several times, encrypted once per passkey and once with the **recovery key** (32 characters, Crockford Base32, in groups of eight).
Only the username and fingerprints (SHA-256) of the tokens are readable in the file, not the tokens themselves.

If two devices change the account at the same time, the key ring is merged: per space the newer change wins, and what was removed stays
removed.

### Passkeys

`spaces_core::passkey`, in the browser `spaces_web::passkey`. Without a server nobody checks the signature; what counts is the secret the
passkey releases through the WebAuthn extension PRF (32 bytes, always the same for `PRF_INPUT`, only at this address). SHA-256 turns it into a
file name and a key. Under `passkeys`, the account file has for each passkey the name, the account key and the login (username and token),
the latter two encrypted with the passkey's key.

- **New device:** a workflow in the data repository ([`login.yml`](../../docs/app-data/login.yml)) publishes only name and login on GitHub Pages,
  at `/app-data/login/<name>.json`. The browser finds the file with the passkey, decrypts the token and is signed in. Pages does not list
  files: without the passkey nobody finds it.
- **New token or username:** label, date and keys of the passkeys are in the key ring. That way both get into all logins without asking every
  passkey.
- **Removing** deletes the file on the website. The passkey still opens older versions of the account file in the history.
- **All passkeys lost:** with the access link and the recovery key you create a new one (`recover_with_passkey`). If the recovery key is missing,
  too, the spaces you share with nobody are lost.
- **New address:** a passkey is tied to the address of the website. At another one, all have to be created again.

### Accounts with a password

New accounts only come with a passkey. Older ones may still have a password; `components/passkey_prompt.rs` then asks to create a passkey.

- The account key is additionally encrypted with the password, and the login is in the field `login`. Its file name is PBKDF2 (600,000 rounds)
  of the password, with a salt from the username (`login_name`).
- Whoever has a token can read the account files and try passwords offline. A new password therefore has to be hard to guess
  (`new_password_problem`: 16 characters, or 12 with three kinds of characters, counted without known words, username, years, repetitions and
  sequences). With a weaker one there is no `login`; `components/login_gate.rs` then demands a new one.
- At the third sign-in with a passkey the app removes the password (`remove_password`); in the settings it can be done at once. After that the
  device shows the recovery key until the person confirms having saved it (`key_to_save`). An account without a password never gets one again,
  and its last passkey cannot be removed.

### Managing the account

- At `#einstellungen` (`components/account_pages.rs`), in the hub and in every app: show or renew the recovery key, passkeys, username, sign out.
  Confirmed with a passkey or password (`Proof`).
- A new username moves the file together with the key pair and invitations; other devices find it again through their token. Admin accounts
  (`ADMINS`) keep their name.
- **Format version:** whoever adds a field (also in the key ring) raises `ACCOUNT_FORMAT_VERSION`. Older apps then save nothing until they are
  reloaded, instead of losing the field. Version 2 (password only), 3 (with passkeys) or 4 (with profile picture) is written; version 1 is
  converted at the next sign-in.

### Profile pictures

`spaces_core::pictures`. A picture is a small encrypted file `pictures/<id>.json` (128 × 128 pixels, JPEG, at most 30 kB) with its own key. Id and
key are in the person's key ring and next to their name in `members`, so only people who share a space with them see it. A new picture replaces
the content of the same file. A first picture reaches the other spaces when the person next opens them. Whoever was removed keeps the key of the
picture; earlier pictures stay in the history. If an admin deletes the account, the file remains (its id is only in the account, encrypted).

## Spaces

- **Key**: random, one per space, in the account of every member (`kdf.random: true`; the salt then only names the key). Encryption is AES-GCM;
  the app's format and the id of the space are bound to the ciphertext. Older spaces have a passphrase instead (PBKDF2-SHA-256, 600,000 rounds):
  whoever does not have the key in their account yet enters it once.
- **People**: the encrypted content says who is a member (`members`: account id, username, public key), entered when opening it, and who is
  invited (`invited`).
- **Name**: only in the encrypted content, so the admin cannot read it either. Older files also have it in plain text (`name`); the next save or
  the admin area removes it (`spaces_core::plain_name`), but it stays in the git history.
- **Removing** someone (every member may) encrypts the space with a new key and sends it to everyone who stays. Older versions in the history remain
  readable with the old key.
- **Leaving**: whoever leaves takes themselves off the list, and the space disappears from their account. If nobody else is on the list, it can
  only be deleted, so that no space is left behind that nobody can open.
- **Deleting** is for everyone (type the name to confirm). Before that, a last version is encrypted and marked as deleted: this tells the devices of
  the others that it was intended, and lets them restore the last version.
- **Copying** (`Starter.copy`, in Budget and Finanzen) creates a new space with the same content and its own key, only for the person who copies.
  Members, invitations and history do not come along.

### Invitations

`spaces_core::invites`. You invite with the username; the person needs an account.

- **Key pair per account** (ECDH P-256) in `keys/<username>.json`: the public part readable, the private part encrypted with the account key. It is
  created when someone opens the hub or an app signed in; before that, the person cannot be invited. If someone replaces the file, the person's
  device restores the genuine one from the history (`keypair.rs`, also for the ticket keys).
- **Invitation** in `invites/<username>/<id>.json`: app, space, key, name and sender. The outer layer (a throwaway key pair with the key of the
  invited person) hides who it is from; the inner one comes from the keys of both people and proves the sender. What remains visible is for whom an
  invitation is waiting and since when. Accepting puts the key into the account; accepting and declining both remove the file.
- **Known keys**: the key ring remembers people's public keys (`people`) and warns when one changes. The **check code** («Prüfcode», twelve emojis out
  of 256, made with PBKDF2 from both public keys) is the same for both if nobody has swapped a key.
- **New key** (`renewal`): those who stay receive it in the same way. The devices accept it without asking, but only from someone who was a member
  in the last state they know. Whoever has no public key yet, or one that does not match, is named beforehand and needs a new invitation.
- **Withdrawing** only helps as long as the person has not opened the invitation; after that, removing them or a new key helps.
- The app no longer accepts invitation links with a key (`#join=…`) from earlier versions.

## Saving

- **Nothing is overwritten**: every save is a commit. If someone else has saved meanwhile, both changes are merged (the app's three-way merge). If
  both changed the same thing, the newer change counts, not the device that saves last. Every save names in the ciphertext the editor that made it
  (`savedBy`): this is how a device recognises changes that did arrive although the answer was missing, and does not apply them again
  (`rebase_edits`). For the same reason the device remembers its last editors (`note_editor`): the notice «Auf einem anderen Gerät wurde etwas
  geändert» only appears if content or name differ and the save did not come from here (`changed_elsewhere`).
- **When** (`editor.rs`, `typing.rs`), the same in all apps: 5 seconds after the last change. Whoever is typing is not interrupted: then 30 seconds
  after the last character, or 5 seconds after leaving the text fields. Immediately when switching tabs or leaving the app. The apps do not have to
  report anything for this.
- **Protection against tampering**: a counter in the ciphertext detects old files that were written back. The newest genuine version can be restored
  from the history.
- **Without a connection**: every device keeps an encrypted copy per space (IndexedDB `spaces-offline`): the last state and changes not sent yet. If
  GitHub cannot be reached, the space opens from it; changes are sent and merged once the connection is back.

## Interface

- **Menu** (`components/app_menu.rs`): the app icon at the top left switches between spaces and leads to the other apps. The gear next to it opens the
  settings of the open space (`#bereich`), the picture at the top right the account. Apps installed on their own do not lead to the others
  (`launch.rs`). «Home» and other apps replace the open one in the browser history, so going back does not lead into it again.
- **Admin area** (`components/admin.rs`, `#admin` in the hub): storage of the data repository (`usage.rs`), accounts, spaces of all apps with their
  last change (names only for those in the admin's own account), access links. Forgotten ones can be deleted; «Gelöschte anzeigen» looks for them in
  the history and restores them, encrypted as they were. The search covers the newest 500 commits of the folder and at most 40 of them in detail;
  anything older is in the git history.

## Limits

On purpose:

- A token is valid for the whole data repository, not for one file. Whoever has one can overwrite or delete files; a rule against force pushes
  protects the history.
- Only one space is open at a time. Others are loaded when opened, not in the background.
- "Personal" and "household" are not concepts of their own: it only depends on who is invited.
- Local mode (a file on the device) applies in all apps without an account, and with one only in Budget and Finanzen (`web/src/mode.rs`).
- In a debug build, the tokens `dev` and `dev-…` save to local storage instead of GitHub.
