# Architecture

How the apps fit together, what they share, and how accounts, sharing and security work. The [README](README.md) gives an overview of the
repository; all details about spaces are in [`crates/spaces/README.md`](crates/spaces/README.md).

## The essentials

- **There is no server of our own.** The apps are a static website and run entirely in the browser. The data are encrypted files in a
  private GitHub repository.
- **Encryption happens on the device.** GitHub and the admin only see encrypted content.
- **One account for all apps.** It holds the keys to all spaces of a person.
- **You share a space, not an account.** A space is, for example, a budget or a recipe book, for one person or several.

## Accounts, keys and spaces

Anna and Ben share a budget; Anna's financial plan is hers alone. Every arrow means "opens":

```mermaid
flowchart TB
    subgraph anna["Anna"]
        aPass["Passkey<br/>(Face ID, fingerprint, PIN)"]
        aRec["Recovery key"]
    end
    subgraph ben["Ben"]
        bPass["Passkey"]
        bRec["Recovery key"]
    end

    subgraph data["Private repository app-data on GitHub"]
        subgraph aFile["users/anna.json"]
            aKey["Account key<br/>(random)"] --> aRing["Key ring"]
        end
        subgraph bFile["users/ben.json"]
            bKey["Account key<br/>(random)"] --> bRing["Key ring"]
        end
        plan["Anna's financial plan<br/>finance/households/….json"]
        budget["Shared budget<br/>budget/households/….json"]
    end

    aPass --> aKey
    aRec --> aKey
    bPass --> bKey
    bRec --> bKey
    aRing -- "key of the plan" --> plan
    aRing -- "key of the budget" --> budget
    bRing -- "key of the budget" --> budget

    classDef person fill:#dbeafe,stroke:#2563eb,color:#111827
    classDef key fill:#fef3c7,stroke:#d97706,color:#111827
    classDef space fill:#dcfce7,stroke:#16a34a,color:#111827
    class aPass,aRec,bPass,bRec person
    class aKey,aRing,bKey,bRing key
    class plan,budget space
```

- **Passkey:** after Face ID, fingerprint or PIN it releases a secret that is only valid on this website. The secret decrypts the account
  key. Older accounts may still have a password for this.
- **Recovery key:** 32 characters to keep in a safe place. They open the account when all passkeys are gone. If they are lost, too, nobody
  can open the account, not even the admin.
- **Key ring:** it holds one random key per space, across all apps. A new passkey changes nothing in it, because only the account key is
  wrapped again.
- **Space:** a file with its own key. Its name and its members are inside, too.

Encryption is AES-GCM with 256 bits, which also detects when someone has changed the ciphertext.

## Access and keys are two things

Reading a space takes both:

| | What it allows | Where it comes from |
|---|---|---|
| **Access** (GitHub token) | loading and saving the files in the repository `app-data` | once from the admin, as a personal link |
| **Key** | decrypting the content of a space | from your own account |

On a new device the passkey is enough: the token is on a small separate website of `app-data`, encrypted with the passkey, under a name that
only the passkey yields.

## Inviting someone

Every account has a key pair: others use the public part to encrypt something for this person, and only they can open it with the private
part. This is how the key of the space gets from Anna to Ben without anyone else seeing it:

```mermaid
sequenceDiagram
    actor Anna
    participant G as app-data (GitHub)
    actor Ben
    Anna->>G: fetch Ben's public key (keys/ben.json)
    Note over Anna: encrypts the key<br/>of the budget for Ben
    Anna->>G: store the invitation (invites/ben/….json)
    G->>Ben: an invitation is waiting
    Note over Ben: opens it with the<br/>private key
    Ben->>G: put the key into the own key ring, delete the invitation
    Ben->>G: open the budget and add oneself as a member
    opt Check code
        Anna-->>Ben: compare twelve emojis: equal = nobody has swapped keys
    end
```

**Removing someone** gives the space a new key. Those who stay receive it automatically in the same way. What the removed person could read
before remains readable for them in the history.

## Saving

```mermaid
flowchart LR
    edit["Change<br/>in the app"] --> copy["Encrypted copy<br/>on the device"]
    copy --> check{"Has someone<br/>saved meanwhile?"}
    check -- no --> save["Encrypt<br/>and save"]
    check -- yes --> merge["Merge<br/>both changes"] --> save
    save --> git[("app-data<br/>one commit")]
    copy -. "no connection:<br/>send later" .-> copy
```

- If two devices changed the same field, the newer change counts.
- New entries have random IDs, so two devices never assign the same one.
- Every version stays in the git history. Deleted or damaged spaces can be restored from it.
- A counter in the encrypted part reveals when someone writes back an old file.

**Local mode:** without an account you work with a file on your own device. With an account, only Budget and Finanzen can be switched to
this, because income, spending and wealth are sensitive. That file is not encrypted, and backing it up is up to you.

## Who sees what?

| | Members of the space | Admin | Others with access | Without access |
|---|---|---|---|---|
| Content of a space | yes | no | no | no |
| Name of a space | yes | no | no | no |
| When it was changed and by whom | yes | yes | yes | no |
| Usernames, and for whom an invitation is waiting | yes | yes | yes | no |
| Profile picture | yes | no | no | no |
| Published recipes, with the name of the recipe book or household | yes | yes | yes, that is their purpose | no |

The admin sees that a space exists and which account last saved it and when, but not its name. Older versions in the git history may still
contain the name in plain text.

The apps do not show usernames and times to everyone; you only see them by accessing the repository directly with the token. The admin also
sees them in the admin area. Private feedback tickets can only be read by the admin and by their author.

### Limits

- A token is valid for the whole repository. Whoever has one cannot read other people's files, but can overwrite or delete them. The apps
  notice, and the git history has the last genuine version.
- Whoever holds an unlocked device on which someone is signed in can get at that person's data.
- The website itself must be genuine: whoever can change the code on `main` could bypass the encryption.
- The encryption is strong, but nobody can guarantee complete security.

## How the code is divided

Everything about accounts, sharing and encryption exists once, in `crates/spaces`. An app only describes its own document: how it is validated
and how it is merged (`SpaceDocument`).

```mermaid
flowchart TB
    hub["Home<br/>sign-in, admin, feedback"]
    subgraph apps["Apps"]
        direction LR
        meals["Kochen"]
        baking["Backen"]
        shopping["Einkaufen"]
        budget["Budget"]
        finance["Finanzen"]
    end
    subgraph food["Everything about food"]
        direction LR
        recipes["recipes, recipe-web<br/>recipe texts and photos"]
        take["take-over<br/>ingredients onto the shopping list"]
    end
    subgraph spaces["crates/spaces: for all apps"]
        direction LR
        web["spaces-web<br/>browser, GitHub, interface"] --> core["spaces-core<br/>accounts, encryption,<br/>invitations, merging"]
    end
    hub --> spaces
    meals & baking & shopping --> food
    food --> spaces
    budget & finance --> spaces

    classDef app fill:#dbeafe,stroke:#2563eb,color:#111827
    classDef shared fill:#dcfce7,stroke:#16a34a,color:#111827
    class hub,meals,baking,shopping,budget,finance app
    class recipes,take,web,core shared
```

Every app has two parts: `core/` calculates and validates without a browser and is tested, `web/` is the interface. `spaces` is divided the
same way.

| Topic | File in `crates/spaces/core/src/` |
|---|---|
| Account, key ring, recovery | [`account.rs`](crates/spaces/core/src/account.rs) |
| Passkeys | [`passkey.rs`](crates/spaces/core/src/passkey.rs) |
| Spaces: format, saving, repairing | [`space.rs`](crates/spaces/core/src/space.rs) |
| Invitations and check code | [`invites.rs`](crates/spaces/core/src/invites.rs), [`keypair.rs`](crates/spaces/core/src/keypair.rs) |
| Texts in German and English | [`lang.rs`](crates/spaces/core/src/lang.rs) |
| Merging | [`merge.rs`](crates/spaces/core/src/merge.rs) |
| Working without a connection | [`offline.rs`](crates/spaces/core/src/offline.rs) |
| Encryption | [`crypto.rs`](crates/spaces/core/src/crypto.rs), in the browser [`web_crypto.rs`](crates/spaces/web/src/web_crypto.rs) |
