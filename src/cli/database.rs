use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use data_encoding::BASE32_DNSSEC;

use wie_backend::RecordId;
use wie_util::Result;

use super::filesystem::storage_error;

pub struct DatabaseRepository {
    base_path: PathBuf,
}

impl DatabaseRepository {
    pub fn new(data_dir: &Path) -> Self {
        Self {
            base_path: data_dir.to_owned(),
        }
    }

    // Lowercase Base32 keeps keys distinct on case-insensitive filesystems. The prefix avoids reserved filenames.
    fn get_path_for_database(&self, name: &str, app_id: &str) -> PathBuf {
        self.root(app_id).join(format!("_{}", BASE32_DNSSEC.encode(name.as_bytes())))
    }

    pub fn root(&self, app_id: &str) -> PathBuf {
        self.base_path
            .join("record-stores")
            .join(format!("_{}", BASE32_DNSSEC.encode(app_id.as_bytes())))
    }
}

#[async_trait::async_trait]
impl wie_backend::DatabaseRepository for DatabaseRepository {
    async fn create(&self, name: &str, app_id: &str) -> Result<()> {
        let path = self.get_path_for_database(name, app_id);
        tracing::trace!("Creating database at {path:?}");
        fs::create_dir_all(path).map_err(|error| storage_error("create record store", error))
    }

    async fn open(&self, name: &str, app_id: &str) -> Result<Box<dyn wie_backend::Database>> {
        Ok(Box::new(Database {
            base_path: self.get_path_for_database(name, app_id),
        }))
    }

    async fn list(&self, app_id: &str) -> Result<Vec<String>> {
        let entries = match fs::read_dir(self.root(app_id)) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(storage_error("list record stores", error)),
        };
        let mut names = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| storage_error("list record stores", error))?;
            let kind = entry.file_type().map_err(|error| storage_error("list record stores", error))?;
            let key = entry.file_name();
            if kind.is_dir()
                && let Some(key) = key.to_str().and_then(|name| name.strip_prefix('_'))
                && let Ok(bytes) = BASE32_DNSSEC.decode(key.as_bytes())
                && let Ok(name) = String::from_utf8(bytes)
            {
                names.push(name);
            }
        }
        Ok(names)
    }

    async fn exists(&self, name: &str, app_id: &str) -> Result<bool> {
        let path = self.get_path_for_database(name, app_id);

        path.try_exists().map_err(|error| storage_error("check record store", error))
    }

    async fn delete(&self, name: &str, app_id: &str) -> Result<bool> {
        let path = self.get_path_for_database(name, app_id);

        tracing::trace!("Delete database at {path:?}");

        match fs::remove_dir_all(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(storage_error("delete record store", error)),
        }
    }
}

pub struct Database {
    base_path: PathBuf,
}

impl Database {
    fn find_empty_record_id(&self) -> Result<RecordId> {
        let mut record_id = 1; // XXX midp requires first record to be 1

        loop {
            let path = self.base_path.join(record_id.to_string());

            if !path.try_exists().map_err(|error| storage_error("find record ID", error))? {
                return Ok(record_id);
            }

            record_id += 1;
        }
    }

    fn get_path_for_record(&self, id: RecordId) -> PathBuf {
        self.base_path.join(id.to_string())
    }
}

#[async_trait::async_trait]
impl wie_backend::Database for Database {
    async fn next_id(&self) -> Result<RecordId> {
        self.find_empty_record_id()
    }

    async fn add(&mut self, data: &[u8]) -> Result<RecordId> {
        let id = self.find_empty_record_id()?;

        tracing::trace!("Adding record {id} to database {:?}", &self.base_path);

        self.set(id, data).await?;
        Ok(id)
    }

    async fn get(&self, id: RecordId) -> Result<Option<Vec<u8>>> {
        let path = self.get_path_for_record(id);

        tracing::trace!("Read record {id} from database {:?}", &self.base_path);

        match fs::read(path) {
            Ok(data) => Ok(Some(data)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            Err(error) => Err(storage_error("read record", error)),
        }
    }

    async fn set(&mut self, id: RecordId, data: &[u8]) -> Result<()> {
        let path = self.get_path_for_record(id);

        tracing::trace!("Set record {id} to database {:?}", &self.base_path);

        fs::write(path, data).map_err(|error| storage_error("write record", error))
    }

    async fn delete(&mut self, id: RecordId) -> Result<bool> {
        let path = self.get_path_for_record(id);

        tracing::trace!("Delete record {id} from database {:?}", &self.base_path);

        match fs::remove_file(path) {
            Ok(()) => Ok(true),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
            Err(error) => Err(storage_error("delete record", error)),
        }
    }

    async fn get_record_ids(&self) -> Result<Vec<RecordId>> {
        let entries = fs::read_dir(&self.base_path).map_err(|error| storage_error("list records", error))?;
        let mut ids = Vec::new();
        for entry in entries {
            let entry = entry.map_err(|error| storage_error("list records", error))?;
            let kind = entry.file_type().map_err(|error| storage_error("list records", error))?;
            if kind.is_file()
                && let Some(id) = entry.file_name().to_str().and_then(|name| name.parse().ok())
            {
                ids.push(id);
            }
        }
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Result;
    use std::fs;

    use wie_backend::DatabaseRepository as _;

    use super::DatabaseRepository;

    #[futures_test::test]
    async fn database_creation_is_explicit_and_preserves_records() -> Result<()> {
        let root = tempfile::tempdir()?;
        let repo = DatabaseRepository::new(root.path());
        let mut database = repo.open("records", "app123").await?;
        assert_eq!(database.get(1).await?, None);
        assert!(!repo.exists("records", "app123").await?);
        repo.create("records", "app123").await?;
        assert!(repo.exists("records", "app123").await?);
        assert!(database.get_record_ids().await?.is_empty());
        database.set(1, &[7, 8]).await?;
        repo.create("records", "app123").await?;
        assert_eq!(database.get(1).await?, Some(vec![7, 8]));
        assert!(repo.delete("records", "app123").await?);
        assert_eq!(repo.open("records", "app123").await?.get(1).await?, None);
        assert!(!repo.exists("records", "app123").await?);
        Ok(())
    }

    #[futures_test::test]
    async fn record_stores_keep_exact_names_and_are_isolated_by_pid() -> Result<()> {
        let root = tempfile::tempdir()?;
        let repo = DatabaseRepository::new(root.path());
        assert!(repo.list("pid/app").await?.is_empty());

        for name in ["/save", "save", "Save", "data/save", "기록"] {
            repo.create(name, "pid/app").await?;
            assert!(repo.open(name, "pid/app").await?.get_record_ids().await?.is_empty());
        }
        repo.create("save", "pidapp").await?;
        repo.open("/save", "pid/app").await?.set(1, b"slash").await?;
        assert_eq!(repo.open("save", "pid/app").await?.get(1).await?, None);

        let mut names = repo.list("pid/app").await?;
        names.sort();
        assert_eq!(names, ["/save", "Save", "data/save", "save", "기록"]);
        assert_eq!(repo.list("pidapp").await?, ["save"]);

        assert!(repo.delete("save", "pid/app").await?);
        assert!(!repo.exists("save", "pid/app").await?);
        assert!(repo.exists("/save", "pid/app").await?);
        fs::remove_dir_all(repo.root("pid/app"))?;
        assert!(repo.list("pid/app").await?.is_empty());
        assert_eq!(repo.list("pidapp").await?, ["save"]);
        Ok(())
    }
}
