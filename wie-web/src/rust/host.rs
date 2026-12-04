use alloc::{
    boxed::Box,
    string::{String, ToString},
    vec::Vec,
};
use core::future::Future;

use js_sys::JSON;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

use wie_backend::{Database, DatabaseRepository, Filesystem, RecordId, StorageRequest as BackendStorageRequest};
use wie_util::{Result as WieResult, StorageError};

use crate::{indexed_db_store::storage_error, util::run_js_future};

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    #[wasm_bindgen(typescript_type = "import('../src/ts/backend/tauri-host').EmulatorHost")]
    pub type WasmHost;

    #[wasm_bindgen(method, structural, catch)]
    async fn storage(this: &WasmHost, request: &JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(method, structural)]
    pub fn now(this: &WasmHost) -> f64;

    #[wasm_bindgen(method, structural)]
    pub fn vibrate(this: &WasmHost, duration_ms: f64, intensity: u8);
}

// The Wasm runtime and its JavaScript host run on one thread.
unsafe impl Send for WasmHost {}
unsafe impl Sync for WasmHost {}

type StorageRequest<'a> = BackendStorageRequest<&'a str, &'a [u8]>;

impl WasmHost {
    fn request<T: DeserializeOwned + 'static>(&self, request: StorageRequest<'_>) -> impl Future<Output = WieResult<T>> + Send + use<T> {
        let host = self.clone();
        // Own the payload before yielding; guest buffers may change while IPC is pending.
        let request = serde_json::to_string(&request);
        run_js_future(async move {
            let result: Result<Result<T, StorageError>, JsValue> = async {
                let json = request.map_err(|error| JsValue::from_str(&error.to_string()))?;
                let request = JSON::parse(&json)?;
                let response = host.storage(&request).await?;
                let json = String::from(JSON::stringify(&response)?);
                serde_json::from_str(&json).map_err(|error| JsValue::from_str(&error.to_string()))
            }
            .await;

            result.map_err(|error| storage_error("host storage request", error))?.map_err(Into::into)
        })
    }
}

#[async_trait::async_trait]
impl DatabaseRepository for WasmHost {
    async fn create(&self, name: &str, app_id: &str) -> WieResult<()> {
        self.request(StorageRequest::DbCreate { pid: app_id, name }).await
    }

    async fn open(&self, name: &str, app_id: &str) -> WieResult<Box<dyn Database>> {
        Ok(Box::new(HostDatabase {
            host: self.clone(),
            pid: app_id.to_string(),
            name: name.to_string(),
        }))
    }

    async fn list(&self, app_id: &str) -> WieResult<Vec<String>> {
        self.request(StorageRequest::DbList { pid: app_id }).await
    }

    async fn exists(&self, name: &str, app_id: &str) -> WieResult<bool> {
        self.request(StorageRequest::DbExists { pid: app_id, name }).await
    }

    async fn delete(&self, name: &str, app_id: &str) -> WieResult<bool> {
        self.request(StorageRequest::DbDelete { pid: app_id, name }).await
    }
}

struct HostDatabase {
    host: WasmHost,
    pid: String,
    name: String,
}

#[async_trait::async_trait]
impl Database for HostDatabase {
    async fn next_id(&self) -> WieResult<RecordId> {
        self.host
            .request(StorageRequest::RecordNextId {
                pid: &self.pid,
                name: &self.name,
            })
            .await
    }

    async fn add(&mut self, data: &[u8]) -> WieResult<RecordId> {
        self.host
            .request(StorageRequest::RecordAdd {
                pid: &self.pid,
                name: &self.name,
                data,
            })
            .await
    }

    async fn get(&self, id: RecordId) -> WieResult<Option<Vec<u8>>> {
        self.host
            .request(StorageRequest::RecordGet {
                pid: &self.pid,
                name: &self.name,
                id,
            })
            .await
    }

    async fn set(&mut self, id: RecordId, data: &[u8]) -> WieResult<()> {
        self.host
            .request(StorageRequest::RecordSet {
                pid: &self.pid,
                name: &self.name,
                id,
                data,
            })
            .await
    }

    async fn delete(&mut self, id: RecordId) -> WieResult<bool> {
        self.host
            .request(StorageRequest::RecordDelete {
                pid: &self.pid,
                name: &self.name,
                id,
            })
            .await
    }

    async fn get_record_ids(&self) -> WieResult<Vec<RecordId>> {
        self.host
            .request(StorageRequest::RecordIds {
                pid: &self.pid,
                name: &self.name,
            })
            .await
    }
}

#[async_trait::async_trait]
impl Filesystem for WasmHost {
    async fn create_directory(&self, pid: &str, path: &str) -> WieResult<bool> {
        self.request(StorageRequest::FileCreateDirectory { pid, path }).await
    }

    async fn is_directory(&self, pid: &str, path: &str) -> WieResult<bool> {
        self.request(StorageRequest::FileIsDirectory { pid, path }).await
    }

    async fn list(&self, pid: &str, path: &str) -> WieResult<Vec<String>> {
        self.request(StorageRequest::FileList { pid, path }).await
    }

    async fn remove_directory(&self, pid: &str, path: &str) -> WieResult<bool> {
        self.request(StorageRequest::FileRemoveDirectory { pid, path }).await
    }

    async fn remove(&self, pid: &str, path: &str) -> WieResult<bool> {
        self.request(StorageRequest::FileRemove { pid, path }).await
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> WieResult<bool> {
        self.request(StorageRequest::FileRename { pid, from, to }).await
    }

    async fn usage(&self, pid: &str) -> WieResult<u64> {
        self.request(StorageRequest::FileUsage { pid }).await
    }

    async fn exists(&self, pid: &str, path: &str) -> WieResult<bool> {
        self.request(StorageRequest::FileExists { pid, path }).await
    }

    async fn size(&self, pid: &str, path: &str) -> WieResult<Option<usize>> {
        self.request(StorageRequest::FileSize { pid, path }).await
    }

    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> WieResult<Option<usize>> {
        let Some(data): Option<Vec<u8>> = self.request(StorageRequest::FileRead { pid, path, offset, count }).await? else {
            return Ok(None);
        };
        let len = data.len().min(count);
        buf[..len].copy_from_slice(&data[..len]);
        Ok(Some(len))
    }

    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> WieResult<usize> {
        self.request(StorageRequest::FileWrite { pid, path, offset, data }).await
    }

    async fn truncate(&self, pid: &str, path: &str, length: usize) -> WieResult<bool> {
        self.request(StorageRequest::FileTruncate { pid, path, length }).await
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json, to_value};

    use super::{BackendStorageRequest, StorageRequest};

    #[test]
    fn storage_requests_preserve_namespaces_offsets_and_empty_data() {
        let requests = [
            (StorageRequest::FileUsage { pid: "app" }, json!({"op":"fileUsage","pid":"app"})),
            (
                StorageRequest::FileRemove { pid: "app", path: "save" },
                json!({"op":"fileRemove","pid":"app","path":"save"}),
            ),
            (
                StorageRequest::FileExists { pid: "app", path: "save" },
                json!({"op": "fileExists", "pid": "app", "path": "save"}),
            ),
            (
                StorageRequest::FileSize { pid: "app", path: "save" },
                json!({"op": "fileSize", "pid": "app", "path": "save"}),
            ),
            (
                StorageRequest::FileRead {
                    pid: "app",
                    path: "save",
                    offset: 2,
                    count: 4,
                },
                json!({"op": "fileRead", "pid": "app", "path": "save", "offset": 2, "count": 4}),
            ),
            (
                StorageRequest::FileWrite {
                    pid: "app",
                    path: "save",
                    offset: 3,
                    data: &[0, 255],
                },
                json!({"op": "fileWrite", "pid": "app", "path": "save", "offset": 3, "data": [0, 255]}),
            ),
            (
                StorageRequest::FileTruncate {
                    pid: "app",
                    path: "save",
                    length: 0,
                },
                json!({"op": "fileTruncate", "pid": "app", "path": "save", "length": 0}),
            ),
            (
                StorageRequest::DbCreate {
                    pid: "owner",
                    name: "records",
                },
                json!({"op": "dbCreate", "pid": "owner", "name": "records"}),
            ),
            (StorageRequest::DbList { pid: "owner" }, json!({"op": "dbList", "pid": "owner"})),
            (
                StorageRequest::DbExists {
                    pid: "owner",
                    name: "records",
                },
                json!({"op": "dbExists", "pid": "owner", "name": "records"}),
            ),
            (
                StorageRequest::DbDelete {
                    pid: "owner",
                    name: "records",
                },
                json!({"op": "dbDelete", "pid": "owner", "name": "records"}),
            ),
            (
                StorageRequest::RecordNextId {
                    pid: "owner",
                    name: "records",
                },
                json!({"op": "recordNextId", "pid": "owner", "name": "records"}),
            ),
            (
                StorageRequest::RecordIds {
                    pid: "owner",
                    name: "records",
                },
                json!({"op": "recordIds", "pid": "owner", "name": "records"}),
            ),
            (
                StorageRequest::RecordGet {
                    pid: "owner",
                    name: "records",
                    id: 7,
                },
                json!({"op": "recordGet", "pid": "owner", "name": "records", "id": 7}),
            ),
            (
                StorageRequest::RecordDelete {
                    pid: "owner",
                    name: "records",
                    id: 7,
                },
                json!({"op": "recordDelete", "pid": "owner", "name": "records", "id": 7}),
            ),
            (
                StorageRequest::RecordAdd {
                    pid: "owner",
                    name: "records",
                    data: &[],
                },
                json!({"op": "recordAdd", "pid": "owner", "name": "records", "data": []}),
            ),
            (
                StorageRequest::RecordSet {
                    pid: "owner",
                    name: "records",
                    id: 7,
                    data: &[],
                },
                json!({"op": "recordSet", "pid": "owner", "name": "records", "id": 7, "data": []}),
            ),
        ];

        for (request, expected) in requests {
            let owned: BackendStorageRequest = from_value(to_value(request).unwrap()).unwrap();
            assert_eq!(to_value(owned).unwrap(), expected);
        }
    }
}
