//! The admin area (#admin): create the signing key once, then add or remove
//! spaces and hand out invitations. Nothing entered here is stored.

use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::links::{DeviceAccess, MAX_REQUEST_NAME, SpaceRequest, invite_link};
use spaces_core::registry::{REGISTRY_PATH, RegistryEntry, keys_match, load_registry, sign_registry};
use spaces_core::{Crypto, DataStore, Error};
use wasm_bindgen::JsCast;
use web_sys::CryptoKey;

use crate::browser::{app_url, can_share, confirm, copy_to_clipboard, format_date_time, now_iso, share};
use crate::config::app;
use crate::store::{Store, admin_public_key, open_data_store, set_dev_admin_key};
use crate::web_crypto::WebCrypto;

#[derive(Clone)]
struct Connection {
    store: Rc<Store>,
    private_key: CryptoKey,
    spaces: Vec<RegistryEntry>,
    /// sha of registry.json, None while it does not exist yet.
    sha: Option<String>,
    /// The newest registry was forged; the last valid one is shown and the next save repairs it.
    tampered: bool,
}

fn select_on_focus(ev: leptos::ev::FocusEvent) {
    if let Some(t) = ev.target().and_then(|t| t.dyn_into::<web_sys::HtmlTextAreaElement>().ok()) {
        t.select();
    }
}

#[component]
fn CopyField(label: &'static str, #[prop(into)] value: Signal<String>) -> impl IntoView {
    let copied = RwSignal::new(false);
    let copy = move |_| {
        let text = value.get_untracked();
        spawn_local(async move {
            if copy_to_clipboard(&text).await {
                copied.try_set(true);
            }
        });
    };
    view! {
        <label class="field">
            <span class="field__label">{label}</span>
            <textarea readonly rows="3" prop:value=move || value.get() on:focus=select_on_focus></textarea>
            <button type="button" class="button copy-button" on:click=copy>
                {move || if copied.get() { "Kopiert ✓" } else { "Kopieren" }}
            </button>
        </label>
    }
}

#[component]
fn KeySetup() -> impl IntoView {
    let keys = RwSignal::new(None::<(String, String)>);
    let error = RwSignal::new(None::<String>);
    let generate = move |_| {
        spawn_local(async move {
            match WebCrypto.generate_signing_key().await {
                Ok((private, public)) => {
                    // Development: the app accepts the new key right away.
                    set_dev_admin_key(&public);
                    keys.set(Some((private.to_string(), serde_json::to_string(&public).unwrap_or_default())));
                }
                Err(e) => error.set(Some(e.to_string())),
            }
        });
    };
    let dev = cfg!(debug_assertions);
    view! {
        <section class="card stack">
            <h2>"Admin-Schlüssel erzeugen"</h2>
            <p class="muted">
                "Einmalig: Der Schlüssel signiert das Verzeichnis der " {app().words.spaces} ". Nur damit lassen sich "
                {app().words.spaces} " hinzufügen. Derselbe Schlüssel kann für mehrere Apps gelten."
            </p>
            {dev.then(|| view! {
                <p class="muted">"Entwicklung: Ein hier erzeugter Schlüssel gilt sofort in diesem Browser (zusammen mit dem Token «dev»)."</p>
            })}
            {move || match keys.get() {
                None => view! {
                    <button type="button" class="button button--primary" on:click=generate>"Schlüssel erzeugen"</button>
                }
                .into_any(),
                Some((private, public)) => view! {
                    <p class="banner">
                        <strong>"1."</strong> " Den privaten Schlüssel jetzt im Passwortmanager speichern – er wird nirgends abgelegt und lässt sich "
                        "nicht wiederherstellen. " <strong>"2."</strong> " Die Koordinaten " <code>"x"</code> " und " <code>"y"</code> " des öffentlichen Schlüssels in der "
                        "Konfiguration der App (" <code>"admin_key"</code> ") eintragen und veröffentlichen."
                    </p>
                    <CopyField label="Privater Schlüssel (geheim!)" value=private />
                    <CopyField label="Öffentlicher Schlüssel (für die Konfiguration)" value=public />
                }
                .into_any(),
            }}
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </section>
    }
}

async fn connect(private_text: &str, token: &str) -> Result<Connection, String> {
    let jwk: serde_json::Value =
        serde_json::from_str(private_text).map_err(|_| "Der Admin-Schlüssel ist ungültig.".to_owned())?;
    let private_key =
        WebCrypto.import_sign_key(&jwk).await.map_err(|_| "Der Admin-Schlüssel ist ungültig.".to_owned())?;
    if !keys_match(&WebCrypto, &private_key, &admin_public_key()).await {
        return Err("Der Admin-Schlüssel passt nicht zu dieser App.".into());
    }
    let store = open_data_store(token);
    let connection = reload(store, private_key).await.map_err(|e| e.to_string())?;
    Ok(connection)
}

async fn reload(store: Rc<Store>, private_key: CryptoKey) -> Result<Connection, Error> {
    let admin = WebCrypto.import_verify_key(&admin_public_key()).await?;
    let registry = load_registry(&*store, &WebCrypto, &admin, app().registry_format, None).await?;
    Ok(match registry {
        Some(r) => Connection { store, private_key, spaces: r.spaces, sha: Some(r.sha), tampered: r.tampered },
        None => Connection { store, private_key, spaces: Vec::new(), sha: None, tampered: false },
    })
}

#[component]
fn ConnectForm(connection: RwSignal<Option<Connection>, LocalStorage>) -> impl IntoView {
    let private_text = RwSignal::new(String::new());
    let token = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        busy.set(true);
        error.set(None);
        let (private, token) = (private_text.get_untracked(), token.get_untracked().trim().to_owned());
        spawn_local(async move {
            match connect(&private, &token).await {
                Ok(c) => connection.set(Some(c)),
                Err(e) => {
                    error.try_set(Some(e));
                }
            }
            busy.try_set(false);
        });
    };
    view! {
        <form class="card stack" on:submit=submit>
            <h2>"Anmelden als Admin"</h2>
            <p class="muted">"Beides wird nur für diese Sitzung verwendet und nicht gespeichert."</p>
            <label class="field">
                <span class="field__label">"Privater Admin-Schlüssel"</span>
                <textarea rows="3" spellcheck="false" prop:value=move || private_text.get()
                    on:input=move |ev| private_text.set(event_target_value(&ev))></textarea>
            </label>
            <label class="field">
                <span class="field__label">"GitHub-Token mit Schreibrecht auf " {app().repo_owner} "/" {app().repo_name}</span>
                <input type="password" autocomplete="off" prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
            </label>
            <button type="submit" class="button button--primary"
                disabled=move || busy.get() || private_text.with(String::is_empty) || token.with(String::is_empty)>
                {move || if busy.get() { "Verbinde …" } else { "Verbinden" }}
            </button>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </form>
    }
}

#[component]
fn InviteForm(space_id: String) -> impl IntoView {
    let token = RwSignal::new(String::new());
    let link = Signal::derive(move || {
        invite_link(
            &DeviceAccess { space_id: space_id.clone(), token: token.with(|t| t.trim().to_owned()) },
            &app_url(),
        )
    });
    let share_link = move |_| {
        let url = link.get_untracked();
        spawn_local(async move {
            let _ = share(&format!("Einladung: {}", app().title), None, &url).await;
        });
    };
    view! {
        <div class="invite">
            <label class="field">
                <span class="field__label">"Token für " {app().repo_name}</span>
                <input type="password" autocomplete="off" placeholder="github_pat_…"
                    prop:value=move || token.get() on:input=move |ev| token.set(event_target_value(&ev)) />
            </label>
            <p class="muted">
                "Noch keinen? "
                <a href="https://github.com/settings/personal-access-tokens/new" target="_blank" rel="noopener noreferrer">"Token auf GitHub erstellen"</a>
                " (Fine-grained, nur Repository " {app().repo_name} ", «Contents: Read and write»). Ein Token pro Person reicht für alle ihre "
                {app().words.spaces} " und für alle Apps, die dieses Repository nutzen."
            </p>
            <Show when=move || !token.with(|t| t.trim().is_empty())>
                <CopyField label="Einladungslink" value=link />
                {can_share().then(|| view! { <button type="button" class="button" on:click=share_link>"Einladungslink teilen …"</button> })}
                <p class="muted">"Der Link enthält den Token: nur direkt an die Person schicken (z. B. Signal), nicht in Gruppen oder öffentlich."</p>
            </Show>
        </div>
    }
}

/// A request someone sent as link: check the name and approve it with one click.
#[component]
fn RequestPanel(
    request: SpaceRequest,
    #[prop(into)] households: Signal<Vec<String>>,
    #[prop(into)] busy: Signal<bool>,
    #[prop(into)] on_approve: Callback<String>,
    #[prop(into)] on_dismiss: Callback<()>,
) -> impl IntoView {
    let label = RwSignal::new(request.name.clone());
    let duplicate = move || {
        let wanted = label.with(|l| l.trim().to_lowercase());
        households.with(|h| h.iter().any(|name| name.trim().to_lowercase() == wanted))
    };
    let message = if request.message.is_empty() {
        view! { <p class="muted">"Ohne Nachricht."</p> }.into_any()
    } else {
        view! { <p class="request-panel__message">{request.message.clone()}</p> }.into_any()
    };
    view! {
        <form class="request-panel stack" on:submit=move |ev| { ev.prevent_default(); on_approve.run(label.get_untracked().trim().to_owned()); }>
            <div>
                <h3>"Anfrage von «" {request.name.clone()} "»"</h3>
                {message}
                <p class="muted">"Prüfe, ob du die Anfrage wirklich von dieser Person bekommen hast. Der Link selbst beweist nichts."</p>
            </div>
            <label class="field">
                <span class="field__label">"Name im Verzeichnis"</span>
                <input maxlength=MAX_REQUEST_NAME.to_string() prop:value=move || label.get() on:input=move |ev| label.set(event_target_value(&ev)) />
            </label>
            <Show when=duplicate>
                <p class="banner">"Es gibt schon einen Eintrag mit diesem Namen. Ist die Anfrage doppelt?"</p>
            </Show>
            <div class="button-row">
                <button type="submit" class="button button--primary" disabled=move || busy.get() || label.with(|l| l.trim().is_empty())>"Freischalten"</button>
                <button type="button" class="button button--ghost" on:click=move |_| on_dismiss.run(())>"Verwerfen"</button>
            </div>
        </form>
    }
}

#[component]
fn Households(
    connection: RwSignal<Option<Connection>, LocalStorage>,
    request: RwSignal<Option<SpaceRequest>>,
    #[prop(into)] on_request_done: Callback<()>,
) -> impl IntoView {
    let label = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let invite_for = RwSignal::new(None::<String>);
    let households = Memo::new(move |_| connection.with(|c| c.as_ref().map(|c| c.spaces.clone()).unwrap_or_default()));
    let tampered = move || connection.with(|c| c.as_ref().is_some_and(|c| c.tampered));

    // Signs and writes the new list. On a conflict the latest list is loaded and nothing is written.
    let publish = move |list: Vec<RegistryEntry>, after: Option<Box<dyn FnOnce()>>| {
        let Some(c) = connection.get_untracked() else { return };
        busy.set(true);
        error.set(None);
        spawn_local(async move {
            let result = async {
                let text = sign_registry(&WebCrypto, &c.private_key, app().registry_format, &list).await?;
                c.store.write(REGISTRY_PATH, &text, c.sha.as_deref(), "Verzeichnis aktualisiert").await
            }
            .await;
            match result {
                Ok(sha) => {
                    connection.set(Some(Connection { spaces: list, sha: Some(sha), tampered: false, ..c }));
                    if let Some(after) = after {
                        after();
                    }
                }
                Err(Error::Conflict) => {
                    if let Ok(latest) = reload(c.store.clone(), c.private_key.clone()).await {
                        connection.set(Some(latest));
                    }
                    error.set(Some(
                        "Das Verzeichnis wurde inzwischen geändert und neu geladen. Bitte nochmals versuchen.".into(),
                    ));
                }
                Err(e) => error.set(Some(e.to_string())),
            }
            busy.set(false);
        });
    };

    // Adds a space; its invitation is opened right away.
    let add_household = move |name: String, after: Box<dyn FnOnce()>| {
        let entry = RegistryEntry { id: WebCrypto.random_hex(8), label: name, created_at: now_iso() };
        let id = entry.id.clone();
        let mut list = households.get_untracked();
        list.push(entry);
        publish(
            list,
            Some(Box::new(move || {
                invite_for.set(Some(id));
                after();
            })),
        );
    };
    let add = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        add_household(label.get_untracked().trim().to_owned(), Box::new(move || label.set(String::new())));
    };
    let remove = move |entry: RegistryEntry| {
        let message = format!(
            "«{}» aus dem Verzeichnis entfernen? Niemand kann ihn danach mehr öffnen. Seine verschlüsselte Datei \
             bleibt im Repository. Tokens, die nur dafür da waren, auf GitHub löschen.",
            entry.label
        );
        if confirm(&message) {
            publish(households.get_untracked().into_iter().filter(|h| h.id != entry.id).collect(), None);
        }
    };

    view! {
        <section class="card stack">
            <div>
                <h2>{app().words.spaces}</h2>
                <p class="muted">
                    "Für jede Person auf GitHub einen Token erstellen (Fine-grained, nur Repository " {app().repo_name} ", "
                    "Berechtigung «Contents: Read and write»). Mit dem Einladungslink richtet sie die Passphrase ein; wer später "
                    "dazukommt, bekommt sie von ihr."
                </p>
            </div>
            <Show when=tampered>
                <div class="banner banner--error" role="alert">
                    <p>
                        "Das Verzeichnis wurde ohne deinen Schlüssel verändert – jemand mit einem Token hat es überschrieben. "
                        "Die Apps verwenden weiterhin die letzte gültige Version (unten). Alle Tokens laufen über deinen Account, darum "
                        "zeigt GitHub bei den Commits nicht, wer es war. Anhaltspunkt: «Last used» in der Token-Übersicht. "
                        "Im Zweifel alle Tokens ersetzen und neue Einladungslinks verschicken."
                    </p>
                    <button type="button" class="button" disabled=move || busy.get()
                        on:click=move |_| publish(households.get_untracked(), None)>"Gültige Version wiederherstellen"</button>
                </div>
            </Show>
            {move || request.get().map(|r| view! {
                <RequestPanel request=r
                    households=Signal::derive(move || households.with(|h| h.iter().map(|e| e.label.clone()).collect()))
                    busy=busy
                    on_approve=move |name: String| add_household(name, Box::new(move || on_request_done.run(())))
                    on_dismiss=on_request_done />
            })}
            <Show when=move || households.with(Vec::is_empty)>
                <p class="empty">"Noch keine " {app().words.spaces} "."</p>
            </Show>
            <ul class="households">
                <For each=move || households.get() key=|e| e.id.clone() let:entry>
                    {
                        let id = entry.id.clone();
                        let toggle_id = id.clone();
                        let shown = move || invite_for.with(|i| i.as_deref() == Some(id.as_str()));
                        let removed = entry.clone();
                        let invite_id = entry.id.clone();
                        view! {
                            <li class="household">
                                <div class="household__head">
                                    <span class="household__name">{entry.label.clone()}</span>
                                    <span class="muted">{entry.id.clone()} " · seit " {format_date_time(&entry.created_at)}</span>
                                    <span class="row-actions">
                                        <button type="button" class="button button--ghost"
                                            on:click=move |_| invite_for.update(|i| *i = if i.as_deref() == Some(toggle_id.as_str()) { None } else { Some(toggle_id.clone()) })>
                                            "Einladungslink"
                                        </button>
                                        <button type="button" class="button button--ghost button--danger" disabled=move || busy.get()
                                            on:click=move |_| remove(removed.clone())>"Entfernen"</button>
                                    </span>
                                </div>
                                <Show when=shown.clone()>
                                    <InviteForm space_id=invite_id.clone() />
                                </Show>
                            </li>
                        }
                    }
                </For>
            </ul>
            <form class="add-meal" on:submit=add>
                <input placeholder=format!("Neuer Eintrag, z. B. «{}»", app().words.example) maxlength="100" aria-label="Bezeichnung"
                    prop:value=move || label.get() on:input=move |ev| label.set(event_target_value(&ev)) />
                <button type="submit" class="button button--primary" disabled=move || busy.get() || label.with(|l| l.trim().is_empty())>"Hinzufügen"</button>
            </form>
            <p class="muted">"Die Bezeichnung sehen alle mit Zugriff auf das Repository; die Inhalte bleiben verschlüsselt."</p>
            {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
        </section>
    }
}

#[component]
pub fn AdminView(
    /// A request for a space, opened from its link.
    request: Option<SpaceRequest>,
    /// The request was approved or dismissed.
    #[prop(into)]
    on_request_done: Callback<()>,
    #[prop(into)] on_back: Callback<()>,
) -> impl IntoView {
    let connection = RwSignal::new_local(None::<Connection>);
    let request = RwSignal::new(request);
    let done = Callback::new(move |()| {
        request.set(None);
        on_request_done.run(());
    });
    let connected = Memo::new(move |_| connection.with(Option::is_some));
    view! {
        <main class="app app--narrow">
            <header class="header">
                <div class="header__title">
                    <button type="button" class="button button--ghost" on:click=move |_| on_back.run(())>"← Zurück"</button>
                    <h1>"Admin"</h1>
                </div>
            </header>
            {move || if connected.get() {
                view! { <Households connection request on_request_done=done /> }.into_any()
            } else {
                view! {
                    {move || request.get().map(|r| view! {
                        <section class="card">
                            <h2>"Anfrage von «" {r.name} "»"</h2>
                            <p class="muted">"Melde dich unten als Admin an, um sie zu prüfen und freizuschalten."</p>
                        </section>
                    })}
                    <ConnectForm connection />
                    {cfg!(debug_assertions).then(|| view! { <KeySetup /> })}
                }
                .into_any()
            }}
        </main>
    }
}
