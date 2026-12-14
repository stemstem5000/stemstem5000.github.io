//! Reading and writing plan files in the browser. Nothing is ever uploaded:
//! files are read locally and written back to the user's device.
//!
//! - Chromium (Chrome, Edge): the opened file is overwritten in place
//!   (File System Access API, called through `Reflect` because it is not in web-sys' stable API).
//! - Other browsers: saving hands out a new file, via the share sheet on touch
//!   devices (phones, tablets) and as a download elsewhere.

use std::time::Duration;

use js_sys::{Array, Function, Promise, Reflect};
use serde_json::json;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Blob, BlobPropertyBag, File, FilePropertyBag, HtmlAnchorElement, Url};

use crate::browser::window;

const JSON_TYPE: &str = "application/json";

fn get(target: &JsValue, key: &str) -> JsValue {
    Reflect::get(target, &key.into()).unwrap_or(JsValue::UNDEFINED)
}

/// Calls `target.method(...args)` and awaits the result if it is a promise.
async fn call(target: &JsValue, method: &str, args: &[JsValue]) -> Result<JsValue, JsValue> {
    let function: Function = get(target, method)
        .dyn_into()
        .map_err(|_| JsValue::from_str(&format!("{method} wird von diesem Browser nicht unterstützt")))?;
    let result = function.apply(target, &args.iter().collect::<Array>())?;
    match result.dyn_into::<Promise>() {
        Ok(promise) => JsFuture::from(promise).await,
        Err(value) => Ok(value),
    }
}

fn picker_options(suggested_name: Option<&str>) -> JsValue {
    let mut options = json!({
        "types": [{ "description": "Finanzplan", "accept": { JSON_TYPE: [".json"] } }],
        "excludeAcceptAllOption": false,
    });
    if let Some(name) = suggested_name {
        options["suggestedName"] = json!(name);
    }
    js_sys::JSON::parse(&options.to_string()).expect("valid JSON")
}

/// True if the user cancelled a picker or the share sheet.
pub fn is_abort_error(error: &JsValue) -> bool {
    get(error, "name").as_string().as_deref() == Some("AbortError")
}

pub fn can_overwrite_files() -> bool {
    get(&window(), "showOpenFilePicker").is_function()
}

/// Where a document is saved to.
#[derive(Clone, Debug)]
pub enum FileTarget {
    /// A file opened or picked in Chromium: overwritten in place.
    Handle { handle: JsValue, file_name: String },
    /// Every save hands out a new file (share sheet or download).
    Delivery { file_name: String },
}

impl FileTarget {
    pub fn file_name(&self) -> &str {
        match self {
            FileTarget::Handle { file_name, .. } | FileTarget::Delivery { file_name } => file_name,
        }
    }

    /// True if the target overwrites the same file (and can be read back for conflict checks).
    pub fn overwrites_in_place(&self) -> bool {
        matches!(self, FileTarget::Handle { .. })
    }

    /// The current content on disk, if the target can be read back.
    pub async fn read(&self) -> Option<Result<String, JsValue>> {
        let FileTarget::Handle { handle, .. } = self else { return None };
        Some(read_handle(handle).await)
    }

    pub async fn write(&self, content: &str) -> Result<(), JsValue> {
        match self {
            FileTarget::Handle { handle, .. } => {
                let writable = call(handle, "createWritable", &[]).await?;
                call(&writable, "write", &[content.into()]).await?;
                call(&writable, "close", &[]).await?;
                Ok(())
            }
            FileTarget::Delivery { file_name } => deliver_file(file_name, content).await,
        }
    }
}

async fn read_handle(handle: &JsValue) -> Result<String, JsValue> {
    let file = call(handle, "getFile", &[]).await?;
    Ok(call(&file, "text", &[]).await?.as_string().unwrap_or_default())
}

fn handle_target(handle: JsValue) -> FileTarget {
    let file_name = get(&handle, "name").as_string().unwrap_or_default();
    FileTarget::Handle { handle, file_name }
}

pub struct OpenedFile {
    pub file_name: String,
    pub content: String,
    pub target: Option<FileTarget>,
}

fn is_touch_device() -> bool {
    window().match_media("(pointer: coarse)").ok().flatten().is_some_and(|query| query.matches())
}

fn download(file_name: &str, content: &str) -> Result<(), JsValue> {
    let options = BlobPropertyBag::new();
    options.set_type(JSON_TYPE);
    let blob = Blob::new_with_str_sequence_and_options(&Array::of1(&content.into()), &options)?;
    let url = Url::create_object_url_with_blob(&blob)?;
    let link: HtmlAnchorElement = window().document().expect("document").create_element("a")?.unchecked_into();
    link.set_href(&url);
    link.set_download(file_name);
    link.click();
    leptos::prelude::set_timeout(move || drop(Url::revoke_object_url(&url)), Duration::from_secs(1));
    Ok(())
}

/// Hands the file to the user: share sheet on phones, download otherwise.
pub async fn deliver_file(file_name: &str, content: &str) -> Result<(), JsValue> {
    let options = FilePropertyBag::new();
    options.set_type(JSON_TYPE);
    let file = File::new_with_str_sequence_and_options(&Array::of1(&content.into()), file_name, &options)?;
    let navigator: JsValue = window().navigator().into();
    let share_data: JsValue = js_sys::Object::new().into();
    Reflect::set(&share_data, &"files".into(), &Array::of1(&file))?;

    let can_share = is_touch_device()
        && get(&navigator, "canShare").is_function()
        && call(&navigator, "canShare", std::slice::from_ref(&share_data)).await?.is_truthy();
    if can_share {
        call(&navigator, "share", &[share_data]).await?;
        return Ok(());
    }
    download(file_name, content)
}

/// Opens a file with the system picker (Chromium only); None if cancelled.
pub async fn pick_file_to_open() -> Result<Option<OpenedFile>, JsValue> {
    let handles = match call(&window(), "showOpenFilePicker", &[picker_options(None)]).await {
        Err(error) if is_abort_error(&error) => return Ok(None),
        result => result?,
    };
    let handle = Array::from(&handles).get(0);
    if handle.is_undefined() {
        return Ok(None);
    }
    if get(&handle, "requestPermission").is_function() {
        let mode = js_sys::JSON::parse(r#"{"mode":"readwrite"}"#)?;
        call(&handle, "requestPermission", &[mode]).await?;
    }
    let content = read_handle(&handle).await?;
    let target = handle_target(handle);
    Ok(Some(OpenedFile { file_name: target.file_name().to_owned(), content, target: Some(target) }))
}

/// Reads a file chosen via `<input type="file">` (all browsers).
pub async fn read_chosen_file(file: File) -> Result<OpenedFile, JsValue> {
    let content = call(&file, "text", &[]).await?.as_string().unwrap_or_default();
    Ok(OpenedFile { file_name: file.name(), content, target: None })
}

/// Decides where a document without target is saved: a file picked by the user
/// (Chromium) or delivery via share sheet / download. None if cancelled.
pub async fn choose_save_target(suggested_name: &str) -> Result<Option<FileTarget>, JsValue> {
    if !get(&window(), "showSaveFilePicker").is_function() {
        return Ok(Some(FileTarget::Delivery { file_name: suggested_name.to_owned() }));
    }
    match call(&window(), "showSaveFilePicker", &[picker_options(Some(suggested_name))]).await {
        Ok(handle) => Ok(Some(handle_target(handle))),
        Err(error) if is_abort_error(&error) => Ok(None),
        Err(error) => Err(error),
    }
}
