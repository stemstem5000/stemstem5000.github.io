//! Photos in the browser: shrinking a chosen picture, a cache on this device
//! and where each storage mode keeps them. The same for Kochen and Backen, which
//! say once at start how their photo files are named ([`configure`]). Components only see a [`PhotoSource`].

use spaces_core::lang::tr;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use futures_util::StreamExt;
use leptos::prelude::*;
use leptos::task::spawn_local;
use recipes::photos::{PhotoFormat, Photos, is_photo_data_url};
use serde_json::Value;
use spaces_core::{Crypto, Space};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{CanvasRenderingContext2d, CryptoKey, HtmlCanvasElement, ImageBitmap};

use spaces_web::browser::{describe_js_error, document, window};
use spaces_web::idb::KeyValueDb;
use spaces_web::store::Store;
use spaces_web::web_crypto::WebCrypto;

// Shrinking: phone photos are several MB; a recipe needs far less.

const MAX_SIDE: f64 = 1200.0;
/// Keeps one photo well below the 1 MB GitHub returns in one piece, even after encryption.
const MAX_DATA_URL_LENGTH: usize = 450_000;
/// A photographed page stays sharp enough to read; encrypted it still fits into that 1 MB.
const MAX_PAGE_SIDE: f64 = 2000.0;
const MAX_PAGE_DATA_URL_LENGTH: usize = 700_000;

pub async fn shrink_image(file: &web_sys::File) -> Result<String, String> {
    shrink(file, MAX_SIDE, MAX_DATA_URL_LENGTH).await
}

/// For a photo of text, e.g. a page of a cookbook.
pub async fn shrink_page(file: &web_sys::File) -> Result<String, String> {
    shrink(file, MAX_PAGE_SIDE, MAX_PAGE_DATA_URL_LENGTH).await
}

async fn shrink(file: &web_sys::File, max_side: f64, max_length: usize) -> Result<String, String> {
    let unreadable = || {
        tr(
            "Das Bild konnte nicht gelesen werden. Versuche ein JPEG oder PNG.",
            "The picture could not be read. Try a JPEG or PNG.",
        )
        .to_owned()
    };
    let promise = window().create_image_bitmap_with_blob(file).map_err(|_| unreadable())?;
    let bitmap: ImageBitmap = JsFuture::from(promise).await.map_err(|_| unreadable())?.unchecked_into();
    let result = draw(&bitmap, max_side, max_length);
    bitmap.close();
    result
}

fn draw(bitmap: &ImageBitmap, max_side: f64, max_length: usize) -> Result<String, String> {
    let unsupported = |_| {
        tr("Bilder werden in diesem Browser nicht unterstützt.", "This browser does not support pictures.").to_owned()
    };
    let (width, height) = (f64::from(bitmap.width()), f64::from(bitmap.height()));
    let (mut side, mut quality) = (max_side, 0.82_f64);
    loop {
        let scale = (side / width.max(height)).min(1.0);
        let canvas: HtmlCanvasElement = document().create_element("canvas").map_err(unsupported)?.unchecked_into();
        canvas.set_width((width * scale).round().max(1.0) as u32);
        canvas.set_height((height * scale).round().max(1.0) as u32);
        let context: CanvasRenderingContext2d =
            canvas.get_context("2d").map_err(unsupported)?.ok_or_else(|| unsupported(JsValue::NULL))?.unchecked_into();
        let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
        context.set_fill_style_str("#fff"); // transparent PNGs get a white background in the JPEG
        context.fill_rect(0.0, 0.0, w, h);
        context.draw_image_with_image_bitmap_and_dw_and_dh(bitmap, 0.0, 0.0, w, h).map_err(unsupported)?;
        let data_url =
            canvas.to_data_url_with_type_and_encoder_options("image/jpeg", &quality.into()).map_err(unsupported)?;
        if data_url.len() <= max_length || side < 300.0 {
            return Ok(data_url);
        }
        side = (side * 0.8).round();
        quality = (quality - 0.06).max(0.6);
    }
}

// Cache on this device (IndexedDB): photos open quickly and the local mode keeps its photos here while a file is open.

/// How an app keeps its photos.
#[derive(Clone, Copy)]
pub struct PhotoApp {
    pub format: &'static PhotoFormat,
    /// The database on this device. It exists on many devices: never rename it.
    pub cache: &'static str,
}

thread_local! {
    static APP: Cell<Option<PhotoApp>> = const { Cell::new(None) };
}

/// Call once at start, before any photo is shown.
pub fn configure(app: PhotoApp) {
    APP.with(|a| a.set(Some(app)));
}

fn app() -> PhotoApp {
    APP.with(Cell::get).expect("recipe_web::photos::configure was called")
}

fn cache() -> KeyValueDb {
    KeyValueDb { name: app().cache, store: "photos", key_path: None }
}

pub async fn cached_photo(photo_id: &str) -> Option<String> {
    cache().get(photo_id).await.ok()?.as_string().filter(|v| is_photo_data_url(v))
}

pub async fn cache_photo(photo_id: &str, data_url: &str) {
    let _ = cache().put(photo_id, &data_url.into()).await;
}

/// The photos with these ids that are on this device.
pub async fn cached_photos(photo_ids: &[String]) -> Photos {
    let mut photos = Photos::new();
    for id in photo_ids {
        if let Some(data_url) = cached_photo(id).await {
            photos.insert(id.clone(), Value::from(data_url));
        }
    }
    photos
}

pub async fn cache_photos(photos: Option<&Photos>) {
    for (id, value) in photos.into_iter().flatten() {
        if let Some(data_url) = value.as_str() {
            cache_photo(id, data_url).await;
        }
    }
}

// The two storage modes.

#[derive(Clone)]
pub enum PhotoSource {
    /// Local mode: photos stay on this device until the file is saved, which writes them into it.
    Local,
    /// Shared mode: encrypted files in the data repository, cached on the device.
    Shared { store: Rc<Store>, space: Space<CryptoKey> },
}

impl PhotoSource {
    /// The photo as data URL; None if it no longer exists.
    pub async fn load(&self, photo_id: &str) -> Result<Option<String>, String> {
        if let Some(cached) = cached_photo(photo_id).await {
            return Ok(Some(cached));
        }
        let PhotoSource::Shared { store, space } = self else { return Ok(None) };
        // A photo of the space, or else of a published recipe it took over.
        // Looking in the wrong place first costs two more requests.
        let public = PUBLIC.with(|p| p.borrow().contains(photo_id));
        let mut data_url = None;
        for look_public in [public, !public] {
            data_url = if look_public {
                app().format.read_public(&**store, photo_id).await
            } else {
                app().format.read(&**store, &WebCrypto, &space.key, &space.id, photo_id).await
            }
            .map_err(|e| e.to_string())?;
            if data_url.is_some() {
                break;
            }
        }
        if let Some(url) = &data_url {
            cache_photo(photo_id, url).await;
        }
        Ok(data_url)
    }

    /// Stores a new photo and returns its id.
    pub async fn add(&self, data_url: &str) -> Result<String, String> {
        match self {
            PhotoSource::Local => {
                let id = WebCrypto.random_hex(8);
                // Must not fail silently: the photo exists nowhere else yet.
                cache().put(&id, &data_url.into()).await.map_err(|e| describe_js_error(&e))?;
                Ok(id)
            }
            PhotoSource::Shared { store, space } => {
                let id = app()
                    .format
                    .write(&**store, &WebCrypto, &space.key, &space.id, data_url)
                    .await
                    .map_err(|e| e.to_string())?;
                cache_photo(&id, data_url).await;
                Ok(id)
            }
        }
    }
}

/// All photos with these ids, e.g. for a downloaded copy; missing ones are left out.
pub async fn collect_photos(source: &PhotoSource, photo_ids: &[String]) -> Photos {
    let loads = photo_ids.iter().map(|id| async move { (id.clone(), source.load(id).await.ok().flatten()) });
    futures_util::future::join_all(loads)
        .await
        .into_iter()
        .filter_map(|(id, url)| Some((id, Value::from(url?))))
        .collect()
}

/// The photo source of the open space or file, for components.
pub type PhotoContext = StoredValue<PhotoSource, LocalStorage>;

pub fn use_photo_source() -> PhotoSource {
    use_context::<PhotoContext>().map_or(PhotoSource::Local, |c| c.get_value())
}

#[derive(Clone, Debug, PartialEq)]
pub enum PhotoState {
    None,
    Loading,
    Ready(String),
    Missing,
}

thread_local! {
    /// Loaded photos for this page, so lists and dialogs do not ask twice.
    static MEMORY: RefCell<HashMap<String, ArcRwSignal<PhotoState>>> = RefCell::new(HashMap::new());
    /// Photos known to belong to published recipes.
    static PUBLIC: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
}

/// These photos belong to published recipes: [`PhotoSource::load`] looks for them there first.
pub fn mark_public(photo_ids: impl IntoIterator<Item = String>) {
    PUBLIC.with(|p| p.borrow_mut().extend(photo_ids));
}

/// The state of a photo, loaded once per page.
pub fn photo_state(photo_id: &str, source: PhotoSource) -> ArcRwSignal<PhotoState> {
    if let Some(state) = MEMORY.with(|m| m.borrow().get(photo_id).cloned()) {
        return state;
    }
    let state = announce(photo_id);
    let (id, target) = (photo_id.to_owned(), state.clone());
    spawn_local(async move { load_into(&source, &id, target).await });
    state
}

/// From now on, everyone asking for the photo waits for this one signal.
fn announce(photo_id: &str) -> ArcRwSignal<PhotoState> {
    let state = ArcRwSignal::new(PhotoState::Loading);
    MEMORY.with(|m| m.borrow_mut().insert(photo_id.to_owned(), state.clone()));
    state
}

async fn load_into(source: &PhotoSource, photo_id: &str, target: ArcRwSignal<PhotoState>) {
    match source.load(photo_id).await.ok().flatten() {
        Some(url) => target.set(PhotoState::Ready(display_url(url).await)),
        None => {
            // A failed load (e.g. offline) is tried again next time.
            MEMORY.with(|m| m.borrow_mut().remove(photo_id));
            target.set(PhotoState::Missing);
        }
    }
}

/// How many photos are loaded ahead at the same time; those on the screen do not wait for them.
const PREFETCH_AT_ONCE: usize = 4;

/// Loads these photos in the background, onto this device and into this
/// page's memory, so they show at once. Skips those loaded or loading already.
pub fn prefetch_photos(source: PhotoSource, photo_ids: Vec<String>) {
    spawn_local(async move {
        let source = &source;
        let loads = photo_ids.into_iter().map(|id| async move {
            if MEMORY.with(|m| !m.borrow().contains_key(&id)) {
                load_into(source, &id, announce(&id)).await;
            }
        });
        futures_util::stream::iter(loads).buffer_unordered(PREFETCH_AT_ONCE).collect::<Vec<()>>().await;
    });
}

/// Reads the photos with these ids from this device's cache into this page's
/// memory, so they show at once when a list or dialog asks for them.
/// Photos not on the device are left for [`photo_state`] to load.
pub fn warm_cached_photos(photo_ids: Vec<String>) {
    let ready = |id: &String| {
        MEMORY.with(|m| m.borrow().get(id).is_some_and(|s| matches!(s.get_untracked(), PhotoState::Ready(_))))
    };
    let missing: Vec<String> = photo_ids.into_iter().filter(|id| !ready(id)).collect();
    if missing.is_empty() {
        return;
    }
    // All at once, each set as soon as it is ready to paint.
    let loads = missing.into_iter().map(|id| async move {
        let Some(url) = cached_photo(&id).await else { return };
        let shown = display_url(url).await;
        // A list already waiting on this photo gets it through its own signal.
        let waiting = MEMORY.with(|m| m.borrow().get(&id).cloned());
        match waiting {
            Some(state) => {
                if !matches!(state.get_untracked(), PhotoState::Ready(_)) {
                    state.set(PhotoState::Ready(shown));
                }
            }
            None => remember_photo(&id, &shown),
        }
    });
    spawn_local(async move {
        futures_util::future::join_all(loads).await;
    });
}

/// What an `<img>` shows for a photo: a short `blob:` address instead of the
/// long data URL, already decoded by the browser so it paints at once instead
/// of after the rest of the page. Falls back to the data URL.
async fn display_url(data_url: String) -> String {
    let Some(blob_url) = blob_url(&data_url) else { return data_url };
    if let Ok(image) = web_sys::HtmlImageElement::new() {
        image.set_src(&blob_url);
        // Decoding fails only for a broken picture; the <img> then shows what it can.
        let _ = JsFuture::from(image.decode()).await;
    }
    blob_url
}

fn blob_url(data_url: &str) -> Option<String> {
    use base64::Engine as _;
    let (mime, data) = data_url.strip_prefix("data:")?.split_once(";base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes.as_slice()));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
    web_sys::Url::create_object_url_with_blob(&blob).ok()
}

/// Remembers a photo just added, so it shows at once.
pub fn remember_photo(photo_id: &str, data_url: &str) {
    MEMORY
        .with(|m| m.borrow_mut().insert(photo_id.to_owned(), ArcRwSignal::new(PhotoState::Ready(data_url.to_owned()))));
}
