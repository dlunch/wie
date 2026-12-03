use alloc::{borrow::ToOwned, string::String, vec::Vec};

use js_sys::{Array, Uint8Array};
use wasm_bindgen::prelude::*;

use crate::util::run_js_future;

#[wasm_bindgen(module = "/src/ts/indexed_db_store.ts")]
extern "C" {
    type IndexedDBStore;

    #[wasm_bindgen(static_method_of = IndexedDBStore)]
    async fn open(db_name: &str, store_name: &str) -> IndexedDBStore;

    #[wasm_bindgen(method)]
    async fn get_all_keys(this: &IndexedDBStore) -> js_sys::Array;

    #[wasm_bindgen(method)]
    async fn get(this: &IndexedDBStore, key: &JsValue) -> JsValue;

    #[wasm_bindgen(method)]
    async fn set(this: &IndexedDBStore, key: &JsValue, data: Uint8Array);

    #[wasm_bindgen(method, catch)]
    async fn create_directory(this: &IndexedDBStore, key: &JsValue) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn is_directory(this: &IndexedDBStore, key: &JsValue) -> Result<bool, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn list(this: &IndexedDBStore, key: &JsValue) -> Result<Array, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn remove_directory(this: &IndexedDBStore, key: &JsValue) -> Result<bool, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn update_file(this: &IndexedDBStore, key: &JsValue, offset: usize, data: Option<Uint8Array>) -> Result<bool, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn rename(this: &IndexedDBStore, from: &JsValue, to: &JsValue) -> Result<bool, JsValue>;

    #[wasm_bindgen(method)]
    async fn delete(this: &IndexedDBStore, key: &JsValue);
}

#[wasm_bindgen(module = "/src/ts/filesystem_store.ts")]
extern "C" {
    #[wasm_bindgen(js_name = openFilesystemStore)]
    async fn open_filesystem_store() -> IndexedDBStore;
}

unsafe impl Sync for IndexedDBStore {}
unsafe impl Send for IndexedDBStore {}

pub struct Store {
    js: IndexedDBStore,
}

#[derive(Clone)]
pub enum StoreKey {
    String(String),
    Pair(String, String),
}

impl StoreKey {
    fn into_js_value(self) -> JsValue {
        match self {
            Self::String(value) => JsValue::from_str(&value),
            Self::Pair(first, second) => Array::of2(&JsValue::from_str(&first), &JsValue::from_str(&second)).into(),
        }
    }
}

impl Clone for Store {
    fn clone(&self) -> Self {
        Self { js: self.js.clone().into() }
    }
}

impl Store {
    pub async fn open(db_name: &str, store_name: &str) -> Self {
        let db_name = db_name.to_owned();
        let store_name = store_name.to_owned();
        let js = run_js_future(async move { IndexedDBStore::open(&db_name, &store_name).await }).await;
        Self { js }
    }

    pub async fn open_filesystem() -> Self {
        let js = run_js_future(async { open_filesystem_store().await }).await;
        Self { js }
    }

    pub async fn get_all_keys(&self) -> Vec<StoreKey> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.get_all_keys()
                .await
                .iter()
                .filter_map(|key| {
                    if let Some(key) = key.as_string() {
                        Some(StoreKey::String(key))
                    } else if Array::is_array(&key) {
                        let pair = Array::from(&key);
                        Some(StoreKey::Pair(pair.get(0).as_string()?, pair.get(1).as_string()?))
                    } else {
                        None
                    }
                })
                .collect()
        })
        .await
    }

    pub async fn get(&self, key: StoreKey) -> Option<Vec<u8>> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            let data = js.get(&key.into_js_value()).await;
            if data.is_null() || data.is_undefined() {
                None
            } else {
                Some(Uint8Array::from(data).to_vec())
            }
        })
        .await
    }

    pub async fn set(&self, key: StoreKey, data: &[u8]) {
        let js: IndexedDBStore = self.js.clone().into();
        let data = data.to_vec();
        run_js_future(async move {
            let array = Uint8Array::from(data.as_slice());
            js.set(&key.into_js_value(), array).await;
        })
        .await;
    }

    pub async fn create_directory(&self, key: StoreKey) -> bool {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move { js.create_directory(&key.into_js_value()).await.is_ok() }).await
    }

    pub async fn is_directory(&self, key: StoreKey) -> bool {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move { js.is_directory(&key.into_js_value()).await.unwrap_or(false) }).await
    }

    pub async fn list(&self, key: StoreKey) -> Vec<String> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.list(&key.into_js_value())
                .await
                .map(|names| names.iter().filter_map(|name| name.as_string()).collect())
                .unwrap_or_default()
        })
        .await
    }

    pub async fn remove_directory(&self, key: StoreKey) -> bool {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move { js.remove_directory(&key.into_js_value()).await.unwrap_or(false) }).await
    }

    pub async fn update_file(&self, key: StoreKey, offset: usize, data: Option<&[u8]>) -> bool {
        let js: IndexedDBStore = self.js.clone().into();
        let data = data.map(|bytes| bytes.to_vec());
        run_js_future(async move {
            js.update_file(&key.into_js_value(), offset, data.as_deref().map(Uint8Array::from))
                .await
                .unwrap_or(false)
        })
        .await
    }

    pub async fn rename(&self, from: StoreKey, to: StoreKey) -> bool {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move { js.rename(&from.into_js_value(), &to.into_js_value()).await.unwrap_or(false) }).await
    }

    pub async fn delete(&self, key: StoreKey) {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move { js.delete(&key.into_js_value()).await }).await;
    }
}
