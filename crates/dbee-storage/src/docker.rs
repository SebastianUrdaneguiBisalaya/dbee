//! What dbee created in Docker, so that it can later be removed.

use dbee_core::Result;
use rusqlite::params;

use crate::{ConnectionId, Store, store::storage_error};

/// The resources created for one database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockerDatabase {
    /// Connection saved for it.
    pub connection: ConnectionId,
    /// Name of its container.
    pub container: String,
    /// Volume with its data, if it is kept.
    pub volume: Option<String>,
    /// Its image, only if dbee downloaded it.
    pub image: Option<String>,
}

impl Store {
    /// Remembers that dbee downloaded `image`, so that any database using it
    /// records it as removable.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be written.
    pub fn record_pulled_image(&self, image: &str) -> Result<()> {
        self.database()
            .execute(
                "INSERT OR IGNORE INTO pulled_images (name) VALUES (?1)",
                [image],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    /// Records a created database. `image` is the one it runs, which is kept
    /// only if dbee downloaded it.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be written.
    pub fn record_docker_database(
        &self,
        connection: &ConnectionId,
        container: &str,
        volume: Option<&str>,
        image: &str,
    ) -> Result<()> {
        self.database()
            .execute(
                "INSERT INTO docker_databases (container, connection_id, volume, image)
                 VALUES (?1, ?2, ?3, (SELECT name FROM pulled_images WHERE name = ?4))",
                params![container, connection.0, volume, image],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    /// Forgets that dbee downloaded `image`, once it has been removed: one
    /// downloaded again later may be the user's.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be written.
    pub fn forget_pulled_image(&self, image: &str) -> Result<()> {
        self.database()
            .execute("DELETE FROM pulled_images WHERE name = ?1", [image])
            .map_err(storage_error)?;
        Ok(())
    }

    /// Forgets the resources of a database, once they have been removed.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be written.
    pub fn forget_docker_database(&self, connection: &ConnectionId) -> Result<()> {
        self.database()
            .execute(
                "DELETE FROM docker_databases WHERE connection_id = ?1",
                [&connection.0],
            )
            .map_err(storage_error)?;
        Ok(())
    }

    /// Everything recorded, ordered by container.
    ///
    /// # Errors
    ///
    /// Returns [`dbee_core::Error::Storage`] if it cannot be read.
    pub fn docker_databases(&self) -> Result<Vec<DockerDatabase>> {
        let database = self.database();
        let mut statement = database
            .prepare(
                "SELECT connection_id, container, volume, image
                 FROM docker_databases ORDER BY container",
            )
            .map_err(storage_error)?;
        let rows = statement
            .query_map([], |row| {
                Ok(DockerDatabase {
                    connection: ConnectionId(row.get(0)?),
                    container: row.get(1)?,
                    volume: row.get(2)?,
                    image: row.get(3)?,
                })
            })
            .map_err(storage_error)?;
        rows.map(|row| row.map_err(storage_error)).collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::{ConnectionId, Store};

    #[test]
    fn records_an_image_only_if_dbee_downloaded_it() {
        let store = Store::open_in_memory().unwrap();
        let connection = ConnectionId("c".into());
        store.record_pulled_image("redis:8").unwrap();
        store.record_pulled_image("redis:8").unwrap();
        store
            .record_docker_database(&connection, "a", Some("a"), "postgres:18")
            .unwrap();
        store
            .record_docker_database(&connection, "b", None, "redis:8")
            .unwrap();
        let recorded = store.docker_databases().unwrap();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0].volume.as_deref(), Some("a"));
        assert_eq!(recorded[0].image, None);
        assert_eq!(recorded[1].image.as_deref(), Some("redis:8"));

        store.forget_docker_database(&connection).unwrap();
        assert!(store.docker_databases().unwrap().is_empty());
        store.forget_pulled_image("redis:8").unwrap();
        store
            .record_docker_database(&connection, "c", None, "redis:8")
            .unwrap();
        assert_eq!(store.docker_databases().unwrap()[0].image, None);
    }
}
