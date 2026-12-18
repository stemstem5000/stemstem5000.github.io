//! A tiny key-value store on IndexedDB: one database with one object store each.
//!
//! Database names and layouts are those the TypeScript app used, so a device
//! keeps its keys (and the meal planner its photo cache).

use js_sys::Promise;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{IdbDatabase, IdbObjectStoreParameters, IdbOpenDbRequest, IdbRequest, IdbTransactionMode};

use crate::browser::window;

/// Waits for an IndexedDB request to finish.
async fn finish(request: &IdbRequest) -> Result<JsValue, JsValue> {
    let promise = Promise::new(&mut |resolve, reject| {
        let target = request.clone();
        let on_success = Closure::once_into_js(move || {
            let _ = resolve.call1(&JsValue::NULL, &target.result().unwrap_or(JsValue::UNDEFINED));
        });
        let target = request.clone();
        let on_error = Closure::once_into_js(move || {
            let error = target.error().ok().flatten().map_or(JsValue::from_str("IndexedDB-Fehler"), JsValue::from);
            let _ = reject.call1(&JsValue::NULL, &error);
        });
        request.set_onsuccess(Some(on_success.unchecked_ref()));
        request.set_onerror(Some(on_error.unchecked_ref()));
    });
    JsFuture::from(promise).await
}

#[derive(Clone, Copy)]
pub struct KeyValueDb {
    pub name: &'static str,
    pub store: &'static str,
    /// Field of the stored object that is its key (in-line keys); `None` stores keys apart from the values.
    pub key_path: Option<&'static str>,
}

impl KeyValueDb {
    async fn open(self) -> Result<IdbDatabase, JsValue> {
        let factory = window().indexed_db()?.ok_or_else(|| JsValue::from_str("IndexedDB fehlt"))?;
        let request: IdbOpenDbRequest = factory.open_with_u32(self.name, 1)?;
        let (store, key_path) = (self.store, self.key_path);
        let target = request.clone();
        let on_upgrade = Closure::once_into_js(move || {
            if let Ok(db) = target.result().and_then(|r| r.dyn_into::<IdbDatabase>()) {
                let _ = match key_path {
                    Some(path) => {
                        let options = IdbObjectStoreParameters::new();
                        options.set_key_path(&path.into());
                        db.create_object_store_with_optional_parameters(store, &options)
                    }
                    None => db.create_object_store(store),
                };
            }
        });
        request.set_onupgradeneeded(Some(on_upgrade.unchecked_ref()));
        Ok(finish(&request).await?.unchecked_into())
    }

    async fn run(
        self,
        mode: IdbTransactionMode,
        action: impl FnOnce(&web_sys::IdbObjectStore) -> Result<IdbRequest, JsValue>,
    ) -> Result<JsValue, JsValue> {
        let db = self.open().await?;
        let result = async {
            let store = db.transaction_with_str_and_mode(self.store, mode)?.object_store(self.store)?;
            finish(&action(&store)?).await
        }
        .await;
        db.close();
        result
    }

    pub async fn get(self, key: &str) -> Result<JsValue, JsValue> {
        self.run(IdbTransactionMode::Readonly, |s| s.get(&key.into())).await
    }

    /// With a `key_path`, `value` must carry `key` in that field.
    pub async fn put(self, key: &str, value: &JsValue) -> Result<(), JsValue> {
        let in_line = self.key_path.is_some();
        self.run(
            IdbTransactionMode::Readwrite,
            |s| if in_line { s.put(value) } else { s.put_with_key(value, &key.into()) },
        )
        .await
        .map(drop)
    }

    pub async fn delete(self, key: &str) -> Result<(), JsValue> {
        self.run(IdbTransactionMode::Readwrite, |s| s.delete(&key.into())).await.map(drop)
    }
}
