# Run your own copy

This gives you your own copy of the apps, with your own data, separate from everyone else's. You need no server, only GitHub. The result:

| Repository | Visible | Content |
|---|---|---|
| `<name>.github.io` | public or private | the website, a copy of this repository |
| `app-data` | **always private** | the encrypted data of everyone who uses your copy |

`<name>` is always your GitHub username, in lower case. GitHub Pages needs a paid GitHub plan for private repositories.

## 1. The website

1. Fork this repository and name the fork `<name>.github.io`. The name matters: the apps expect to be at the root of their address.
2. In [`crates/spaces/core/src/app.rs`](../crates/spaces/core/src/app.rs), set `OWNER` to `<name>`. It decides whose `app-data` the apps
   use and which account is the admin. Nothing else in the code has to change.
3. Under Settings → Pages, choose «GitHub Actions» as the source.
4. Enable the workflows in the «Actions» tab (they start out disabled in a fork) and push the change to `main`, or start «Deploy to
   GitHub Pages» by hand.

The apps then run at `https://<name>.github.io/`, for now only with files on the device.

## 2. The data repository

1. Create a new, **private** repository named `app-data`, with a README so that the branch `main` exists. The apps create folders and
   files themselves.
2. Under Settings → Rules, add a rule for `main` that blocks deletion and force pushes. The history is the backup of all data.
3. **Signing in on new devices:** put [`app-data/login.yml`](app-data/login.yml) into the new repository as `.github/workflows/login.yml`
   and choose «GitHub Actions» there, too, under Settings → Pages. It publishes only the encrypted logins that a passkey (or the password
   of an older account) opens, and nothing else from the repository. Without this step everything else works, but every new device needs
   the access link again.

## 3. The first access

1. On GitHub, under Settings → Developer settings, create a **fine-grained token**: «Only select repositories» with only `app-data`, and
   the permission «Contents: Read and write».
2. Turn it into an access link: `https://<name>.github.io/#access=` followed by the output of this command, with your token in place of
   `TOKEN`:

   ```bash
   printf '{"t":"TOKEN"}' | base64 | tr '+/' '-_' | tr -d '=\n'
   ```

3. Open the link and create an account with the username `<name>`. Because it equals `OWNER`, this account sees the admin area
   (`#admin`).

From now on you create access links for others in the admin area under «Zugang geben», with a separate token for each person.

## What to watch out for

- **Never share or commit tokens**, except as a personal link to the person it is for. Whoever has one can overwrite or delete files in
  `app-data`, but cannot read what is in them.
- **Whoever can change the code on `main` could bypass the encryption.** Give write access only to people you trust with all the data.
- **Keep the address.** Passkeys only work at the address where they were created.
- **New versions:** «Sync fork» on GitHub fetches changes from this repository. Your `OWNER` stays; if the same line changes on both sides,
  GitHub reports a conflict.
