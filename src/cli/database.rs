use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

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

    fn get_path_for_database(&self, name: &str, app_id: &str) -> PathBuf {
        let sanitized_app_id: String = app_id.chars().filter(|c| !matches!(c, '/' | '\\' | '\0')).collect();
        let app_id = if sanitized_app_id.is_empty() || sanitized_app_id == "." || sanitized_app_id == ".." {
            "_"
        } else {
            &sanitized_app_id
        };

        let name: String = name.chars().map(|c| if matches!(c, '\\' | '\0') { '_' } else { c }).collect();
        let mut normalized_name = PathBuf::new();
        for segment in name.trim_start_matches('/').split('/') {
            match segment {
                "" | "." => {}
                ".." => normalized_name.push("_"),
                segment => normalized_name.push(segment),
            }
        }
        if normalized_name.as_os_str().is_empty() {
            normalized_name.push("_");
        }

        self.base_path.join(app_id).join("db").join(normalized_name)
    }

    pub fn root(&self, app_id: &str) -> PathBuf {
        self.get_path_for_database("_", app_id).parent().unwrap().to_owned()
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
    use std::path::{Path, PathBuf};

    use wie_backend::DatabaseRepository as _;

    use super::DatabaseRepository;

    #[futures_test::test]
    async fn database_creation_is_explicit_and_preserves_records() -> Result<()> {
        let root = tempfile::tempdir()?;
        let repo = DatabaseRepository::new(root.path());
        let path = repo.get_path_for_database("records", "app123");
        assert_eq!(path, root.path().join("app123/db/records"));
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

    #[test]
    fn database_path_strips_guest_leading_slash() {
        let repo = DatabaseRepository::new(Path::new("/tmp/wie_test"));
        let path = repo.get_path_for_database("/save0.dat", "PD140106");
        assert_eq!(path, PathBuf::from("/tmp/wie_test/PD140106/db/save0.dat"));
    }

    #[test]
    fn database_path_does_not_escape_app_scope() {
        let repo = DatabaseRepository::new(Path::new("/tmp/wie_test"));
        let path = repo.get_path_for_database("/../save0.dat", "PD140106");
        assert!(path.starts_with(PathBuf::from("/tmp/wie_test/PD140106/db")));
    }
}
