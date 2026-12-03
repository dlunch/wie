use anyhow::{Context, Result};
use rusqlite::{MAIN_DB, OptionalExtension, params};

use wie_backend::Filesystem;

use crate::store::Store;

pub(crate) struct SqliteFilesystem {
    pub(crate) store: Store,
}

#[async_trait::async_trait]
impl Filesystem for SqliteFilesystem {
    async fn create_directory(&self, pid: &str, path: &str) -> bool {
        self.store
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO files (pid, path, data, is_directory) VALUES (?1, ?2, X'', 1) ON CONFLICT DO NOTHING",
                params![pid, path],
            )
            .map(|count| count != 0)
            .unwrap_or_else(|error| {
                tracing::warn!(pid, path, %error, "Failed to create directory");
                false
            })
    }

    async fn is_directory(&self, pid: &str, path: &str) -> bool {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM files WHERE pid = ?1
                 AND (path = ?2 AND is_directory OR substr(path, 1, length(?2) + 1) = ?2 || '/'))",
                params![pid, path],
                |row| row.get(0),
            )
            .unwrap_or_else(|error| {
                tracing::warn!(pid, path, %error, "Failed to check directory existence");
                false
            })
    }

    async fn list(&self, pid: &str, path: &str) -> Vec<String> {
        let prefix = if path.is_empty() { String::new() } else { format!("{path}/") };
        let result = (|| -> Result<Vec<String>> {
            let connection = self.store.lock().unwrap();
            // The first segment after the prefix names the child, whether the row is the child or lies deeper.
            let mut statement = connection.prepare(
                "SELECT DISTINCT CASE instr(tail, '/') WHEN 0 THEN tail ELSE substr(tail, 1, instr(tail, '/') - 1) END
                 FROM (SELECT substr(path, length(?2) + 1) AS tail FROM files
                       WHERE pid = ?1 AND substr(path, 1, length(?2)) = ?2)",
            )?;
            Ok(statement.query_map(params![pid, prefix], |row| row.get(0))?.collect::<Result<_, _>>()?)
        })();
        result.unwrap_or_else(|error| {
            tracing::warn!(pid, path, %error, "Failed to list directory");
            Vec::new()
        })
    }

    async fn remove_directory(&self, pid: &str, path: &str) -> bool {
        self.store
            .lock()
            .unwrap()
            .execute("DELETE FROM files WHERE pid = ?1 AND path = ?2 AND is_directory", params![pid, path])
            .map(|count| count != 0)
            .unwrap_or_else(|error| {
                tracing::warn!(pid, path, %error, "Failed to remove directory");
                false
            })
    }

    async fn remove(&self, pid: &str, path: &str) -> bool {
        self.store
            .lock()
            .unwrap()
            .execute("DELETE FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory", params![pid, path])
            .map(|count| count != 0)
            .unwrap_or_else(|error| {
                tracing::warn!(pid, path, %error, "Failed to remove file");
                false
            })
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> bool {
        self.store
            .lock()
            .unwrap()
            .execute(
                "UPDATE files SET path = ?3 WHERE pid = ?1 AND path = ?2 AND NOT is_directory",
                params![pid, from, to],
            )
            .map(|count| count != 0)
            .unwrap_or_else(|error| {
                tracing::warn!(pid, from, to, %error, "Failed to rename file");
                false
            })
    }

    async fn usage(&self, pid: &str) -> u64 {
        self.store
            .lock()
            .unwrap()
            .query_row("SELECT COALESCE(SUM(length(data)), 0) FROM files WHERE pid = ?1", [pid], |row| row.get(0))
            .unwrap_or_else(|error| {
                tracing::warn!(pid, %error, "Failed to read filesystem usage");
                0
            })
    }

    async fn exists(&self, pid: &str, path: &str) -> bool {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory)",
                params![pid, path],
                |row| row.get(0),
            )
            .unwrap_or_else(|error| {
                tracing::warn!(pid, path, %error, "Failed to check file existence");
                false
            })
    }

    async fn size(&self, pid: &str, path: &str) -> Option<usize> {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT length(data) FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory",
                params![pid, path],
                |row| row.get(0),
            )
            .optional()
            .unwrap_or_else(|error| {
                tracing::warn!(pid, path, %error, "Failed to read file size");
                None
            })
    }

    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Option<usize> {
        let result = (|| -> Result<Option<usize>> {
            let connection = self.store.lock().unwrap();
            let rowid: Option<i64> = connection
                .query_row(
                    "SELECT rowid FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory",
                    params![pid, path],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(rowid) = rowid else {
                return Ok(None);
            };
            let blob = connection.blob_open(MAIN_DB, "files", "data", rowid, true)?;
            Ok(Some(blob.read_at(&mut buf[..count], offset)?))
        })();
        result.unwrap_or_else(|error| {
            tracing::warn!(pid, path, %error, "Failed to read file");
            None
        })
    }

    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> usize {
        let result = (|| -> Result<()> {
            let length = offset.checked_add(data.len()).context("File write offset overflow")?;
            let mut connection = self.store.lock().unwrap();
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO files (pid, path, data) VALUES (?1, ?2, X'') ON CONFLICT DO NOTHING",
                params![pid, path],
            )?;
            transaction.execute(
                "UPDATE files SET data = CAST(data || zeroblob(?3 - length(data)) AS BLOB)
                 WHERE pid = ?1 AND path = ?2 AND NOT is_directory AND length(data) < ?3",
                params![pid, path, length],
            )?;
            let rowid = transaction.query_row(
                "SELECT rowid FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory",
                params![pid, path],
                |row| row.get(0),
            )?;
            let mut blob = transaction.blob_open(MAIN_DB, "files", "data", rowid, false)?;
            blob.write_at(data, offset)?;
            blob.close()?;
            transaction.commit()?;
            Ok(())
        })();
        match result {
            Ok(()) => data.len(),
            Err(error) => {
                tracing::warn!(pid, path, %error, "Failed to write file");
                0
            }
        }
    }

    async fn truncate(&self, pid: &str, path: &str, len: usize) -> bool {
        self.store
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO files (pid, path, data) VALUES (?1, ?2, zeroblob(?3))
                 ON CONFLICT (pid, path) DO UPDATE SET data =
                     CASE WHEN ?3 < length(data) THEN substr(data, 1, ?3)
                          WHEN ?3 > length(data) THEN CAST(data || zeroblob(?3 - length(data)) AS BLOB)
                          ELSE data END
                 WHERE NOT is_directory",
                params![pid, path, len],
            )
            .map(|count| count != 0)
            .unwrap_or_else(|error| {
                tracing::warn!(pid, path, %error, "Failed to truncate file");
                false
            })
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use wie_backend::Filesystem;

    use super::SqliteFilesystem;
    use crate::store;

    #[test]
    fn sparse_writes_and_reads_at_offsets() {
        let root = tempdir().unwrap();
        tauri::async_runtime::block_on(async {
            let fs = SqliteFilesystem {
                store: store::open(root.path()).unwrap(),
            };
            assert_eq!(fs.write("app", "save", 2, b"record").await, 6);
            assert_eq!(fs.write("app", "save", 3, &[0xff, 0]).await, 2);
            assert!(fs.rename("app", "save", "moved").await);
            assert!(!fs.exists("app", "save").await);
            let mut bytes = [0; 8];
            assert_eq!(fs.read("app", "moved", 0, 8, &mut bytes).await, Some(8));
            assert_eq!(&bytes, b"\0\0r\xff\0ord");
            assert_eq!(fs.read("app", "moved", 7, 8, &mut bytes).await, Some(1));
            assert_eq!(&bytes, b"d\0r\xff\0ord");
            assert_eq!(fs.read("app", "moved", 8, 8, &mut bytes).await, Some(0));
            assert_eq!(&bytes, b"d\0r\xff\0ord");
            assert_eq!(fs.read("app", "missing", 0, 8, &mut bytes).await, None);
        });
    }

    #[test]
    fn directories_are_per_app_and_reject_file_operations() {
        let root = tempdir().unwrap();
        tauri::async_runtime::block_on(async {
            let fs = SqliteFilesystem {
                store: store::open(root.path()).unwrap(),
            };
            assert_eq!(fs.write("app", "save", 0, b"record").await, 6);
            assert!(fs.create_directory("app", "empty").await);
            assert!(fs.is_directory("app", "empty").await);
            assert!(!fs.is_directory("other", "empty").await);
            assert_eq!(fs.write("app", "legacy/save", 0, b"data").await, 4);
            assert!(fs.is_directory("app", "legacy").await);
            assert!(!fs.is_directory("app", "leg").await);
            assert!(!fs.create_directory("app", "save").await);
            assert_eq!(fs.write("app", "empty", 0, b"data").await, 0);
            assert!(!fs.truncate("app", "empty", 8).await);
            assert_eq!(fs.usage("app").await, 10);
            assert!(!fs.rename("app", "save", "empty").await);

            let mut names = fs.list("app", "").await;
            names.sort();
            assert_eq!(names, ["empty", "legacy", "save"]);
            assert_eq!(fs.list("app", "legacy").await, ["save"]);
            assert!(fs.list("app", "empty").await.is_empty());
            assert!(fs.list("other", "").await.is_empty());
            assert!(!fs.remove_directory("app", "save").await);
            assert!(!fs.remove_directory("other", "empty").await);
            assert!(fs.remove_directory("app", "empty").await);
            assert!(!fs.is_directory("app", "empty").await);
        });
    }

    #[test]
    fn truncation_and_empty_writes_set_file_length() {
        let root = tempdir().unwrap();
        tauri::async_runtime::block_on(async {
            let fs = SqliteFilesystem {
                store: store::open(root.path()).unwrap(),
            };
            fs.write("app", "save", 0, b"record").await;
            fs.truncate("app", "save", 3).await;
            fs.truncate("app", "save", 6).await;
            let mut bytes = [0; 8];
            assert_eq!(fs.read("app", "save", 0, 8, &mut bytes).await, Some(6));
            assert_eq!(&bytes[..6], b"rec\0\0\0");
            assert_eq!(fs.write("app", "empty", 5, &[]).await, 0);
            assert_eq!(fs.size("app", "empty").await, Some(5));
            fs.truncate("app", "empty", 0).await;
            assert_eq!(fs.read("app", "empty", 0, 1, &mut bytes).await, Some(0));
            fs.truncate("app", "new", 0).await;
            assert!(fs.exists("app", "new").await);
            assert_eq!(fs.size("app", "new").await, Some(0));
        });
    }
}
