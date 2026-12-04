use rusqlite::{OptionalExtension, Result as SqliteResult, params};

use wie_backend::{Database, DatabaseRepository as BackendDatabaseRepository, RecordId};
use wie_util::Result;

use crate::store::{Store, storage_error};

pub(crate) struct DatabaseRepository {
    pub(crate) store: Store,
}

#[async_trait::async_trait]
impl BackendDatabaseRepository for DatabaseRepository {
    async fn create(&self, name: &str, app_id: &str) -> Result<()> {
        self.store
            .lock()
            .unwrap()
            .execute(
                "INSERT INTO record_stores (pid, name) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
                params![app_id, name],
            )
            .map(|_| ())
            .map_err(|error| storage_error("create record store", error))
    }

    async fn open(&self, name: &str, app_id: &str) -> Result<Box<dyn Database>> {
        Ok(Box::new(SqliteDatabase {
            store: self.store.clone(),
            pid: app_id.to_owned(),
            name: name.to_owned(),
        }))
    }

    async fn list(&self, app_id: &str) -> Result<Vec<String>> {
        let result = (|| -> SqliteResult<Vec<String>> {
            let connection = self.store.lock().unwrap();
            let mut statement = connection.prepare("SELECT name FROM record_stores WHERE pid = ?1 ORDER BY name")?;
            statement.query_map([app_id], |row| row.get(0))?.collect()
        })();
        result.map_err(|error| storage_error("list record stores", error))
    }

    async fn exists(&self, name: &str, app_id: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM record_stores WHERE pid = ?1 AND name = ?2)",
                params![app_id, name],
                |row| row.get(0),
            )
            .map_err(|error| storage_error("check database existence", error))
    }

    async fn delete(&self, name: &str, app_id: &str) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .execute("DELETE FROM record_stores WHERE pid = ?1 AND name = ?2", params![app_id, name])
            .map(|count| count != 0)
            .map_err(|error| storage_error("delete database", error))
    }
}

struct SqliteDatabase {
    store: Store,
    pid: String,
    name: String,
}

#[async_trait::async_trait]
impl Database for SqliteDatabase {
    async fn next_id(&self) -> Result<RecordId> {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT next_id FROM record_stores WHERE pid = ?1 AND name = ?2 AND next_id <= ?3",
                params![self.pid, self.name, i32::MAX],
                |row| row.get(0),
            )
            .map_err(|error| storage_error("read next record ID", error))
    }

    async fn add(&mut self, data: &[u8]) -> Result<RecordId> {
        let result = (|| -> SqliteResult<RecordId> {
            let mut connection = self.store.lock().unwrap();
            let transaction = connection.transaction()?;
            let id = transaction.query_row(
                "UPDATE record_stores SET next_id = next_id + 1
                 WHERE pid = ?1 AND name = ?2 AND next_id <= ?3 RETURNING next_id - 1",
                params![self.pid, self.name, i32::MAX],
                |row| row.get::<_, RecordId>(0),
            )?;
            transaction.execute(
                "INSERT INTO records (pid, name, id, data) VALUES (?1, ?2, ?3, ?4)",
                params![self.pid, self.name, id, data],
            )?;
            transaction.commit()?;
            Ok(id)
        })();
        result.map_err(|error| storage_error("add record", error))
    }

    async fn get(&self, id: RecordId) -> Result<Option<Vec<u8>>> {
        self.store
            .lock()
            .unwrap()
            .query_row(
                "SELECT data FROM records WHERE pid = ?1 AND name = ?2 AND id = ?3",
                params![self.pid, self.name, id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| storage_error("read record", error))
    }

    async fn set(&mut self, id: RecordId, data: &[u8]) -> Result<()> {
        let result = (|| -> SqliteResult<()> {
            let mut connection = self.store.lock().unwrap();
            let transaction = connection.transaction()?;
            transaction.execute(
                "INSERT INTO records (pid, name, id, data) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT (pid, name, id) DO UPDATE SET data = excluded.data",
                params![self.pid, self.name, id, data],
            )?;
            transaction.execute(
                "UPDATE record_stores SET next_id = MAX(next_id, ?3 + 1) WHERE pid = ?1 AND name = ?2",
                params![self.pid, self.name, id],
            )?;
            transaction.commit()
        })();
        result.map_err(|error| storage_error("write record", error))
    }

    async fn delete(&mut self, id: RecordId) -> Result<bool> {
        self.store
            .lock()
            .unwrap()
            .execute(
                "DELETE FROM records WHERE pid = ?1 AND name = ?2 AND id = ?3",
                params![self.pid, self.name, id],
            )
            .map(|count| count != 0)
            .map_err(|error| storage_error("delete record", error))
    }

    async fn get_record_ids(&self) -> Result<Vec<RecordId>> {
        let result = (|| -> SqliteResult<Vec<RecordId>> {
            let connection = self.store.lock().unwrap();
            let mut statement = connection.prepare("SELECT id FROM records WHERE pid = ?1 AND name = ?2 ORDER BY id")?;
            statement.query_map(params![self.pid, self.name], |row| row.get(0))?.collect()
        })();
        result.map_err(|error| storage_error("list records", error))
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use tempfile::tempdir;

    use wie_backend::DatabaseRepository as _;

    use super::DatabaseRepository;
    use crate::store;

    #[test]
    fn record_ids_persist_until_the_store_is_deleted() -> Result<()> {
        let root = tempdir()?;
        tauri::async_runtime::block_on(async {
            {
                let repository = DatabaseRepository {
                    store: store::open(root.path())?,
                };
                assert!(!repository.exists("save", "app").await?);
                let mut db = repository.open("save", "app").await?;
                assert_eq!(db.get(1).await?, None);
                assert!(!repository.exists("save", "app").await?);
                repository.create("save", "app").await?;
                assert!(repository.exists("save", "app").await?);
                db.set(1, b"first").await?;
                repository.create("save", "app").await?;
                assert_eq!(db.get(1).await?.as_deref(), Some(b"first".as_slice()));
                assert_eq!(db.next_id().await?, 2);
                assert_eq!(db.add(b"second").await?, 2);
                db.set(1, b"updated").await?;
                assert_eq!(db.next_id().await?, 3);
                assert!(db.delete(1).await?);
                let mut reopened = repository.open("save", "app").await?;
                assert_eq!(reopened.next_id().await?, 3);
                assert_eq!(reopened.add(b"third").await?, 3);
                assert_eq!(db.next_id().await?, 4);
                assert!(db.delete(3).await?);
                assert!(db.delete(2).await?);
            }

            let repository = DatabaseRepository {
                store: store::open(root.path())?,
            };
            assert!(repository.exists("save", "app").await?);
            let mut db = repository.open("save", "app").await?;
            assert!(db.get_record_ids().await?.is_empty());
            assert_eq!(db.next_id().await?, 4);
            assert_eq!(db.add(b"fourth").await?, 4);
            assert_eq!(db.get_record_ids().await?, [4]);
            assert!(repository.delete("save", "app").await?);
            assert!(!repository.exists("save", "app").await?);
            repository.create("save", "app").await?;
            let mut reset = repository.open("save", "app").await?;
            assert!(reset.get_record_ids().await?.is_empty());
            assert_eq!(reset.add(b"reset").await?, 1);
            assert_eq!(reset.get_record_ids().await?, [1]);
            Ok(())
        })
    }

    #[test]
    fn record_stores_are_isolated_by_pid_and_name() -> Result<()> {
        let root = tempdir()?;
        tauri::async_runtime::block_on(async {
            let repository = DatabaseRepository {
                store: store::open(root.path())?,
            };
            let stores = [
                ("pid/./app", "save:1"),
                ("pid/./app", "save_1"),
                ("pid/app", "save:1"),
                ("pid/app", "save_1"),
            ];
            for (pid, name) in stores {
                repository.create(name, pid).await?;
                assert_eq!(repository.open(name, pid).await?.add(format!("{pid}:{name}").as_bytes()).await?, 1);
            }
            repository.create("/empty", "pid/./app").await?;
            assert!(repository.delete("save:1", "pid/./app").await?);
            assert_eq!(repository.list("pid/./app").await?, ["/empty", "save_1"]);
            assert_eq!(repository.list("pid/app").await?, ["save:1", "save_1"]);
            for &(pid, name) in &stores[1..] {
                assert_eq!(
                    repository.open(name, pid).await?.get(1).await?.as_deref(),
                    Some(format!("{pid}:{name}").as_bytes())
                );
            }
            Ok(())
        })
    }
}
