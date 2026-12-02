use alloc::{collections::BTreeMap, format, string::String, vec::Vec};

use bytemuck::{Pod, Zeroable, try_from_bytes};

use wie_backend::{System, normalize_guest_path};
use wie_util::{Result, WieError};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct QtpDatabaseHeader {
    magic: [u8; 5],
    record_width: [u8; 4],
    record_count: [u8; 4],
    unknown: [u8; 32],
}

#[derive(Default)]
struct DatabaseFiles {
    index: Vec<u8>,
    body: Vec<u8>,
}

#[derive(Default)]
pub struct PackagedDatabases {
    stores: BTreeMap<String, DatabaseFiles>,
}

impl PackagedDatabases {
    pub fn collect(&mut self, path: &str, data: &[u8]) {
        let Some((stem, extension @ ("idx" | "db"))) = path.rsplit_once('.') else {
            return;
        };
        let Some(name) = normalize_guest_path(stem) else {
            tracing::warn!(path, "Invalid packaged database name");
            return;
        };
        let files = self.stores.entry(name).or_default();
        if extension == "idx" {
            files.index = data.to_vec();
        } else {
            files.body = data.to_vec();
        }
    }

    pub async fn populate(self, system: &System) -> Result<()> {
        let platform = system.platform();
        let pid = system.pid();
        for (name, files) in self.stores {
            let Ok(header) = try_from_bytes::<QtpDatabaseHeader>(&files.index) else {
                tracing::warn!(name, "Missing or invalid packaged database index");
                continue;
            };
            let width = u32::from_be_bytes(header.record_width) as usize;
            let count = u32::from_be_bytes(header.record_count) as usize;
            if header.magic != *b"qtpdb" || width == 0 || width.checked_mul(count) != Some(files.body.len()) {
                tracing::warn!(name, "Invalid packaged database header or body length");
                continue;
            }
            if platform.database_repository().exists(&name, pid).await {
                continue;
            }
            platform.database_repository().create(&name, pid).await;
            if !platform.database_repository().exists(&name, pid).await {
                return Err(WieError::FatalError(format!("Failed to create packaged database {name}")));
            }
            let mut store = platform.database_repository().open(&name, pid).await;
            // WIPI Java translates zero-based slot numbers to one-based RMS record IDs.
            for (id, bytes) in (1u32..).zip(files.body.chunks_exact(width)) {
                if !store.set(id, bytes).await {
                    platform.database_repository().delete(&name, pid).await;
                    return Err(WieError::FatalError(format!("Failed to populate {name} record {id}")));
                }
            }
        }
        Ok(())
    }
}
