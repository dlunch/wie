use alloc::{borrow::ToOwned, format, string::String, vec::Vec};

use js_sys::{Array, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;

use wie_util::{Result as WieResult, StorageError};

use crate::util::run_js_future;

#[wasm_bindgen(module = "/src/ts/indexed_db_store.ts")]
extern "C" {
    type IndexedDBStore;

    #[wasm_bindgen(static_method_of = IndexedDBStore, catch)]
    async fn open(db_name: &str, store_name: &str) -> Result<IndexedDBStore, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn get_all_keys(this: &IndexedDBStore) -> Result<js_sys::Array, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn get(this: &IndexedDBStore, key: &JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn set(this: &IndexedDBStore, key: &JsValue, data: Uint8Array) -> Result<(), JsValue>;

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

    #[wasm_bindgen(method, catch)]
    async fn delete(this: &IndexedDBStore, key: &JsValue) -> Result<(), JsValue>;

    #[wasm_bindgen(method, catch)]
    async fn delete_matching(this: &IndexedDBStore, matches: &JsValue) -> Result<bool, JsValue>;
}

#[wasm_bindgen(module = "/src/ts/filesystem_store.ts")]
extern "C" {
    #[wasm_bindgen(js_name = openFilesystemStore, catch)]
    async fn open_filesystem_store() -> Result<IndexedDBStore, JsValue>;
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
    fn from_js_value(key: JsValue) -> Option<Self> {
        if let Some(key) = key.as_string() {
            return Some(Self::String(key));
        }
        if !Array::is_array(&key) {
            return None;
        }
        let pair = Array::from(&key);
        if pair.length() != 2 {
            return None;
        }
        Some(Self::Pair(pair.get(0).as_string()?, pair.get(1).as_string()?))
    }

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

pub fn storage_error(operation: &str, error: JsValue) -> StorageError {
    let name = Reflect::get(&error, &JsValue::from_str("name"))
        .ok()
        .and_then(|value| value.as_string())
        .unwrap_or_else(|| "Error".to_owned());
    let message = Reflect::get(&error, &JsValue::from_str("message"))
        .ok()
        .and_then(|value| value.as_string())
        .or_else(|| error.as_string())
        .unwrap_or_else(|| format!("{error:?}"));
    tracing::warn!(operation, %name, %message, "Browser storage operation failed");
    StorageError {
        operation: operation.to_owned(),

        name,
        message,
    }
}

impl Store {
    pub async fn open(db_name: &str, store_name: &str) -> WieResult<Self> {
        let db_name = db_name.to_owned();
        let store_name = store_name.to_owned();
        run_js_future(async move {
            let js = IndexedDBStore::open(&db_name, &store_name)
                .await
                .map_err(|error| storage_error("open record storage", error))?;
            Ok(Self { js })
        })
        .await
    }

    pub async fn open_filesystem() -> WieResult<Self> {
        run_js_future(async {
            let js = open_filesystem_store().await.map_err(|error| storage_error("open filesystem", error))?;
            Ok(Self { js })
        })
        .await
    }

    pub async fn get_all_keys(&self) -> WieResult<Vec<StoreKey>> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            let keys = js.get_all_keys().await.map_err(|error| storage_error("list stored keys", error))?;
            Ok(keys.iter().filter_map(StoreKey::from_js_value).collect())
        })
        .await
    }

    pub async fn get(&self, key: StoreKey) -> WieResult<Option<Vec<u8>>> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            let data = js
                .get(&key.into_js_value())
                .await
                .map_err(|error| storage_error("read stored value", error))?;
            if data.is_null() || data.is_undefined() {
                Ok(None)
            } else {
                Ok(Some(Uint8Array::from(data).to_vec()))
            }
        })
        .await
    }

    pub async fn set(&self, key: StoreKey, data: &[u8]) -> WieResult<()> {
        let js: IndexedDBStore = self.js.clone().into();
        let data = data.to_vec();
        run_js_future(async move {
            let array = Uint8Array::from(data.as_slice());
            js.set(&key.into_js_value(), array)
                .await
                .map_err(|error| storage_error("write record", error).into())
        })
        .await
    }

    pub async fn create_directory(&self, key: StoreKey) -> WieResult<bool> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.create_directory(&key.into_js_value())
                .await
                .map(|()| true)
                .map_err(|error| storage_error("create directory", error).into())
        })
        .await
    }

    pub async fn is_directory(&self, key: StoreKey) -> WieResult<bool> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.is_directory(&key.into_js_value())
                .await
                .map_err(|error| storage_error("check directory", error).into())
        })
        .await
    }

    pub async fn list(&self, key: StoreKey) -> WieResult<Vec<String>> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.list(&key.into_js_value())
                .await
                .map(|names| names.iter().filter_map(|name| name.as_string()).collect())
                .map_err(|error| storage_error("list directory", error).into())
        })
        .await
    }

    pub async fn remove_directory(&self, key: StoreKey) -> WieResult<bool> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.remove_directory(&key.into_js_value())
                .await
                .map_err(|error| storage_error("remove directory", error).into())
        })
        .await
    }

    pub async fn update_file(&self, key: StoreKey, offset: usize, data: Option<&[u8]>) -> WieResult<bool> {
        let js: IndexedDBStore = self.js.clone().into();
        let data = data.map(|bytes| bytes.to_vec());
        run_js_future(async move {
            js.update_file(&key.into_js_value(), offset, data.as_deref().map(Uint8Array::from))
                .await
                .map_err(|error| storage_error("update file", error).into())
        })
        .await
    }

    pub async fn rename(&self, from: StoreKey, to: StoreKey) -> WieResult<bool> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.rename(&from.into_js_value(), &to.into_js_value())
                .await
                .map_err(|error| storage_error("rename file", error).into())
        })
        .await
    }

    pub async fn delete(&self, key: StoreKey) -> WieResult<()> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            js.delete(&key.into_js_value())
                .await
                .map_err(|error| storage_error("delete stored value", error).into())
        })
        .await
    }

    pub async fn delete_matching(&self, matches: impl Fn(&StoreKey) -> bool + 'static) -> WieResult<bool> {
        let js: IndexedDBStore = self.js.clone().into();
        run_js_future(async move {
            let predicate = Closure::<dyn Fn(JsValue) -> bool>::new(move |key| StoreKey::from_js_value(key).is_some_and(|key| matches(&key)));
            js.delete_matching(predicate.as_js_value())
                .await
                .map_err(|error| storage_error("delete matching keys", error).into())
        })
        .await
    }
}
