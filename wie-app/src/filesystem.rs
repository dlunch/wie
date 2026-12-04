use rusqlite::{MAIN_DB, OptionalExtension, params};

use wie_backend::Filesystem;
use wie_util::{Result, StorageError};

use crate::store::{Store, storage_error};

pub(crate) struct SqliteFilesystem {
    pub(crate) store: Store,
}

#[async_trait::async_trait]
impl Filesystem for SqliteFilesystem {
    async fn create_directory(&self, pid: &str, path: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO files (pid, path, data, is_directory) VALUES (?1, ?2, X'', 1) ON CONFLICT DO NOTHING",
                params![pid, path],
            )
            .map(|count| count != 0)
            .map_err(|error| storage_error("create directory", error))
    }

    async fn is_directory(&self, pid: &str, path: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM files WHERE pid = ?1
                 AND (path = ?2 AND is_directory OR substr(path, 1, length(?2) + 1) = ?2 || '/'))",
                params![pid, path],
                |row| row.get(0),
            )
            .map_err(|error| storage_error("check directory existence", error))
    }

    async fn list(&self, pid: &str, path: &str) -> Result<Vec<String>> {
        let prefix = if path.is_empty() { String::new() } else { format!("{path}/") };
        let result = (|| -> rusqlite::Result<Vec<String>> {
            let connection = self.store.lock().unwrap();
            // The first segment after the prefix names the child, whether the row is the child or lies deeper.
            let mut statement = connection.prepare(
                "SELECT DISTINCT CASE instr(tail, '/') WHEN 0 THEN tail ELSE substr(tail, 1, instr(tail, '/') - 1) END
                 FROM (SELECT substr(path, length(?2) + 1) AS tail FROM files
                       WHERE pid = ?1 AND substr(path, 1, length(?2)) = ?2)",
            )?;
            statement.query_map(params![pid, prefix], |row| row.get(0))?.collect()
        })();
        result.map_err(|error| storage_error("list directory", error))
    }

    async fn remove_directory(&self, pid: &str, path: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .execute("DELETE FROM files WHERE pid = ?1 AND path = ?2 AND is_directory", params![pid, path])
            .map(|count| count != 0)
            .map_err(|error| storage_error("remove directory", error))
    }

    async fn remove(&self, pid: &str, path: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .execute("DELETE FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory", params![pid, path])
            .map(|count| count != 0)
            .map_err(|error| storage_error("remove file", error))
    }

    async fn rename(&self, pid: &str, from: &str, to: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .execute(
                "UPDATE files SET path = ?3 WHERE pid = ?1 AND path = ?2 AND NOT is_directory
                 AND NOT EXISTS (SELECT 1 FROM files WHERE pid = ?1 AND path = ?3)",
                params![pid, from, to],
            )
            .map(|count| count != 0)
            .map_err(|error| storage_error("rename file", error))
    }

    async fn usage(&self, pid: &str) -> Result<u64> {
        self.store
            .lock()
            .unwrap()
            .query_row("SELECT COALESCE(SUM(length(data)), 0) FROM files WHERE pid = ?1", [pid], |row| row.get(0))
            .map_err(|error| storage_error("read filesystem usage", error))
    }

    async fn exists(&self, pid: &str, path: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory)",
                params![pid, path],
                |row| row.get(0),
            )
            .map_err(|error| storage_error("check file existence", error))
    }

    async fn size(&self, pid: &str, path: &str) -> Result<Option<usize>> {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT length(data) FROM files WHERE pid = ?1 AND path = ?2 AND NOT is_directory",
                params![pid, path],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| storage_error("read file size", error))
    }

    async fn read(&self, pid: &str, path: &str, offset: usize, count: usize, buf: &mut [u8]) -> Result<Option<usize>> {
        let result = (|| -> rusqlite::Result<Option<usize>> {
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
        result.map_err(|error| storage_error("read file", error))
    }

    async fn write(&self, pid: &str, path: &str, offset: usize, data: &[u8]) -> Result<usize> {
        let length = offset.checked_add(data.len()).ok_or_else(|| StorageError {
            operation: "write file".into(),
            name: "InvalidOffset".into(),
            message: "File write offset overflow".into(),
        })?;
        let result = (|| -> rusqlite::Result<()> {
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
        result.map(|()| data.len()).map_err(|error| storage_error("write file", error))
    }

    async fn truncate(&self, pid: &str, path: &str, len: usize) -> Result<bool> {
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
            .map_err(|error| storage_error("truncate file", error))
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use tempfile::tempdir;

    use wie_backend::Filesystem;

    use super::SqliteFilesystem;
    use crate::store;

    #[test]
    fn sparse_writes_and_reads_at_offsets() -> Result<()> {
        let root = tempdir()?;
        tauri::async_runtime::block_on(async {
            let fs = SqliteFilesystem {
                store: store::open(root.path())?,
            };
            assert_eq!(fs.write("app", "save", 2, b"record").await?, 6);
            assert_eq!(fs.write("app", "save", 3, &[0xff, 0]).await?, 2);
            assert!(fs.rename("app", "save", "moved").await?);
            assert!(!fs.exists("app", "save").await?);
            let mut bytes = [0; 8];
            assert_eq!(fs.read("app", "moved", 0, 8, &mut bytes).await?, Some(8));
            assert_eq!(&bytes, b"\0\0r\xff\0ord");
            assert_eq!(fs.read("app", "moved", 7, 8, &mut bytes).await?, Some(1));
            assert_eq!(&bytes, b"d\0r\xff\0ord");
            assert_eq!(fs.read("app", "moved", 8, 8, &mut bytes).await?, Some(0));
            assert_eq!(&bytes, b"d\0r\xff\0ord");
            assert_eq!(fs.read("app", "missing", 0, 8, &mut bytes).await?, None);
            Ok(())
        })
    }

    #[test]
    fn directories_are_per_app_and_reject_file_operations() -> Result<()> {
        let root = tempdir()?;
        tauri::async_runtime::block_on(async {
            let fs = SqliteFilesystem {
                store: store::open(root.path())?,
            };
            assert_eq!(fs.write("app", "save", 0, b"record").await?, 6);
            assert!(fs.create_directory("app", "empty").await?);
            assert!(fs.is_directory("app", "empty").await?);
            assert!(!fs.is_directory("other", "empty").await?);
            assert_eq!(fs.write("app", "legacy/save", 0, b"data").await?, 4);
            assert!(fs.is_directory("app", "legacy").await?);
            assert!(!fs.is_directory("app", "leg").await?);
            assert!(!fs.create_directory("app", "save").await?);
            assert!(fs.write("app", "empty", 0, b"data").await.is_err());
            assert!(!fs.truncate("app", "empty", 8).await?);
            assert_eq!(fs.usage("app").await?, 10);
            assert!(!fs.rename("app", "save", "empty").await?);

            let mut names = fs.list("app", "").await?;
            names.sort();
            assert_eq!(names, ["empty", "legacy", "save"]);
            assert_eq!(fs.list("app", "legacy").await?, ["save"]);
            assert!(fs.list("app", "empty").await?.is_empty());
            assert!(fs.list("other", "").await?.is_empty());
            assert!(!fs.remove_directory("app", "save").await?);
            assert!(!fs.remove_directory("other", "empty").await?);
            assert!(fs.remove_directory("app", "empty").await?);
            assert!(!fs.is_directory("app", "empty").await?);
            Ok(())
        })
    }

    #[test]
    fn truncation_and_empty_writes_set_file_length() -> Result<()> {
        let root = tempdir()?;
        tauri::async_runtime::block_on(async {
            let fs = SqliteFilesystem {
                store: store::open(root.path())?,
            };
            fs.write("app", "save", 0, b"record").await?;
            fs.truncate("app", "save", 3).await?;
            fs.truncate("app", "save", 6).await?;
            let mut bytes = [0; 8];
            assert_eq!(fs.read("app", "save", 0, 8, &mut bytes).await?, Some(6));
            assert_eq!(&bytes[..6], b"rec\0\0\0");
            assert_eq!(fs.write("app", "empty", 5, &[]).await?, 0);
            assert_eq!(fs.size("app", "empty").await?, Some(5));
            fs.truncate("app", "empty", 0).await?;
            assert_eq!(fs.read("app", "empty", 0, 1, &mut bytes).await?, Some(0));
            fs.truncate("app", "new", 0).await?;
            assert!(fs.exists("app", "new").await?);
            assert_eq!(fs.size("app", "new").await?, Some(0));
            Ok(())
        })
    }
}
