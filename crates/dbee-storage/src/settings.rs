//! Preferences of the user. Not for secrets.

use std::path::{Path, PathBuf};

use dbee_core::Result;
use rusqlite::{OptionalExtension, params};

use crate::{Store, store::storage_error};

const DOCKER_PATH: &str = "docker_path";

impl Store {
    /// Path of the Docker CLI given by the user, if any.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be read.
    pub fn docker_path(&self) -> Result<Option<PathBuf>> {
        let value: Option<String> = self
            .database()
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [DOCKER_PATH],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage_error)?;
        Ok(value.map(PathBuf::from))
    }

    /// Remembers `path` as the Docker CLI, replacing any other.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if the path is not valid Unicode or
    /// cannot be written.
    pub fn set_docker_path(&self, path: &Path) -> Result<()> {
        let path = path
            .to_str()
            .ok_or_else(|| storage_error("the path is not valid Unicode"))?;
        self.database()
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                params![DOCKER_PATH, path],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    /// Forgets the path of the Docker CLI, so that it is searched for again.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be removed.
    pub fn clear_docker_path(&self) -> Result<()> {
        self.database()
            .execute("DELETE FROM settings WHERE key = ?1", [DOCKER_PATH])
            .map_err(storage_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use crate::Store;

    #[test]
    fn keeps_the_last_docker_path_until_cleared() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.docker_path().unwrap(), None);
        store.set_docker_path(Path::new("/a/docker")).unwrap();
        store.set_docker_path(Path::new("/b/docker")).unwrap();
        assert_eq!(
            store.docker_path().unwrap(),
            Some(PathBuf::from("/b/docker"))
        );
        store.clear_docker_path().unwrap();
        assert_eq!(store.docker_path().unwrap(), None);
    }
}
