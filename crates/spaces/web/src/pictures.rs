//! Profile pictures in the browser (see `spaces_core::pictures`): choosing and
//! shrinking one, a copy on this device, and showing it beside a name.

use std::cell::RefCell;
use std::collections::HashMap;

use leptos::prelude::*;
use leptos::task::spawn_local;
use spaces_core::Error;
use spaces_core::pictures::{MAX_PICTURE_LENGTH, Picture, is_picture, read_picture, remove_picture, write_picture};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageBitmap};

use crate::account::{cached_keyring, current, keep_picture};
use crate::browser::{document, window};
use crate::config::app;
use crate::device::load_own_access;
use crate::idb::KeyValueDb;
use crate::store::open_ticket_store;
use crate::web_crypto::WebCrypto;

/// Shown at 64 points at most; twice that for sharp screens.
const SIDE: u32 = 128;

const CACHE: KeyValueDb = KeyValueDb { name: "spaces-pictures", store: "pictures", key_path: None };

thread_local! {
    /// The pictures of this page by id: each is read once.
    static SHOWN: RefCell<HashMap<String, ArcRwSignal<Option<String>>>> = RefCell::new(HashMap::new());
    static CHANGES: ArcRwSignal<u32> = ArcRwSignal::new(0);
}

/// Counts how often this person changed their picture on this page, for the
/// open space to put it into its list of members.
pub(crate) fn changes() -> ArcRwSignal<u32> {
    CHANGES.with(Clone::clone)
}

/// The middle of the image as a small square JPEG.
async fn shrink(file: &web_sys::File) -> Result<String, Error> {
    let unreadable = || Error::Other("Das Bild konnte nicht gelesen werden. Versuch ein JPEG oder PNG.".into());
    let promise = window().create_image_bitmap_with_blob(file).map_err(|_| unreadable())?;
    let bitmap: ImageBitmap = JsFuture::from(promise).await.map_err(|_| unreadable())?.unchecked_into();
    let result = draw(&bitmap);
    bitmap.close();
    result.ok().flatten().ok_or_else(unreadable)
}

fn draw(bitmap: &ImageBitmap) -> Result<Option<String>, JsValue> {
    let (width, height, side) = (f64::from(bitmap.width()), f64::from(bitmap.height()), f64::from(SIDE));
    let cut = width.min(height);
    let canvas: HtmlCanvasElement = document().create_element("canvas")?.unchecked_into();
    canvas.set_width(SIDE);
    canvas.set_height(SIDE);
    let Some(context) = canvas.get_context("2d")? else { return Ok(None) };
    let context: CanvasRenderingContext2d = context.unchecked_into();
    context.set_fill_style_str("#fff"); // under transparent images
    context.fill_rect(0.0, 0.0, side, side);
    context.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
        bitmap, (width - cut) / 2.0, (height - cut) / 2.0, cut, cut, 0.0, 0.0, side, side,
    )?;
    for quality in [0.85, 0.7, 0.5] {
        let url = canvas.to_data_url_with_type_and_encoder_options("image/jpeg", &quality.into())?;
        if url.len() <= MAX_PICTURE_LENGTH && is_picture(&url) {
            return Ok(Some(url));
        }
    }
    Ok(None)
}

/// The picture as data URL: the copy on this device at once, then the newest.
fn shown(picture: &Picture) -> ArcRwSignal<Option<String>> {
    if let Some(known) = SHOWN.with(|s| s.borrow().get(&picture.id).cloned()) {
        return known;
    }
    let signal = ArcRwSignal::new(None);
    SHOWN.with(|s| s.borrow_mut().insert(picture.id.clone(), signal.clone()));
    let (picture, target) = (picture.clone(), signal.clone());
    spawn_local(async move {
        let copy = CACHE.get(&picture.id).await.ok().and_then(|v| v.as_string()).filter(|v| is_picture(v));
        if copy.is_some() {
            target.set(copy.clone());
        }
        let Some(token) = load_own_access() else { return };
        // Without a connection the copy stays.
        let Ok(newest) = read_picture(&*open_ticket_store(app(), &token), &WebCrypto, &picture).await else { return };
        if newest != copy {
            keep_copy(&picture, newest.as_deref()).await;
            target.set(newest);
        }
    });
    signal
}

async fn keep_copy(picture: &Picture, url: Option<&str>) {
    let _ = match url {
        Some(url) => CACHE.put(&picture.id, &url.into()).await,
        None => CACHE.delete(&picture.id).await,
    };
}

/// Makes the image this person's profile picture.
pub async fn set_picture(file: &web_sys::File) -> Result<(), Error> {
    let url = shrink(file).await?;
    let token = load_own_access().ok_or(Error::Access)?;
    let account = current().await?.ok_or(Error::Access)?;
    let picture = account.keyring.picture.clone().unwrap_or_else(|| Picture::new(&WebCrypto));
    write_picture(&*open_ticket_store(app(), &token), &WebCrypto, &picture, &url).await?;
    if account.keyring.picture.is_none() {
        keep_picture(Some(picture.clone())).await?;
    }
    keep_copy(&picture, Some(&url)).await;
    shown(&picture).set(Some(url));
    changes().update(|n| *n += 1);
    Ok(())
}

/// Removes this person's profile picture, for everyone.
pub async fn drop_picture() -> Result<(), Error> {
    let Some(picture) = current().await?.and_then(|a| a.keyring.picture) else { return Ok(()) };
    let token = load_own_access().ok_or(Error::Access)?;
    keep_picture(None).await?;
    changes().update(|n| *n += 1);
    shown(&picture).set(None);
    keep_copy(&picture, None).await;
    remove_picture(&*open_ticket_store(app(), &token), &picture).await
}

/// Someone's picture beside their name; the first letter of the name without one.
pub fn avatar(name: &str, picture: Option<&Picture>) -> impl IntoView + use<> {
    let letter = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let url = picture.map(shown);
    view! {
        <span class="avatar" aria-hidden="true">
            {move || match url.as_ref().and_then(|url| url.get()) {
                Some(url) => view! { <img src=url alt="" /> }.into_any(),
                None => letter.clone().into_any(),
            }}
        </span>
    }
}

/// The picture of whoever is signed in; follows when they choose another one.
pub fn own_avatar(name: &str) -> impl IntoView + use<> {
    let name = name.to_owned();
    let mine = RwSignal::new(cached_keyring().and_then(|k| k.picture));
    let changes = changes();
    Effect::new(move |_| {
        changes.track();
        spawn_local(async move {
            if let Ok(Some(account)) = current().await {
                mine.try_set(account.keyring.picture);
            }
        });
    });
    move || avatar(&name, mine.get().as_ref())
}

/// In the settings: this person's picture, to choose or remove.
#[component]
pub fn OwnPicture(#[prop(into)] name: Signal<String>) -> impl IntoView {
    let mine = RwSignal::new(cached_keyring().and_then(|k| k.picture));
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let read = move || {
        spawn_local(async move {
            if let Ok(Some(account)) = current().await {
                mine.try_set(account.keyring.picture);
            }
        });
    };
    read();
    let finish = move |result: Result<(), Error>| {
        error.try_set(result.err().map(|e| e.to_string()));
        busy.try_set(false);
        read();
    };
    let choose = move |ev: leptos::ev::Event| {
        let input: web_sys::HtmlInputElement = event_target(&ev);
        let file = input.files().and_then(|files| files.get(0));
        input.set_value("");
        let Some(file) = file.filter(|_| !busy.get_untracked()) else { return };
        busy.set(true);
        spawn_local(async move { finish(set_picture(&file).await) });
    };
    let remove = move |_| {
        if !busy.get_untracked() {
            busy.set(true);
            spawn_local(async move { finish(drop_picture().await) });
        }
    };
    view! {
        <div class="own-picture">
            {move || avatar(&name.get(), mine.get().as_ref())}
            <div class="button-row">
                <label class="button file-button" class:button--busy=move || busy.get()>
                    {move || match (busy.get(), mine.with(Option::is_some)) {
                        (true, _) => "Einen Moment …",
                        (false, true) => "Anderes Bild …",
                        (false, false) => "Bild wählen …",
                    }}
                    <input type="file" accept="image/*" class="visually-hidden" disabled=move || busy.get() on:change=choose />
                </label>
                <Show when=move || mine.with(Option::is_some)>
                    <button type="button" class="button button--ghost" disabled=move || busy.get() on:click=remove>"Bild entfernen"</button>
                </Show>
            </div>
        </div>
        <p class="muted">"Dein Bild sehen nur Leute, mit denen du etwas teilst. Es ist verschlüsselt gespeichert."</p>
        {move || error.get().map(|e| view! { <p class="banner banner--error" role="alert">{e}</p> })}
    }
}
