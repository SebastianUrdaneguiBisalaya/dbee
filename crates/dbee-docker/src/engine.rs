//! The databases that can be created, and how each one is run.

use dbee_core::{ConnectionParams, TlsMode};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Label of everything dbee creates: nothing without it is ever touched.
pub(crate) const MANAGED_LABEL: &str = "dev.dbee.managed=true";
/// Label that keeps the engine of a container.
pub(crate) const ENGINE_LABEL: &str = "dev.dbee.engine";

/// A database that can be created in a container.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Engine {
    /// PostgreSQL.
    Postgres,
    /// MySQL.
    Mysql,
    /// Redis.
    Redis,
}

// The official Redis image takes no password from the environment, and one in
// the arguments would show in the process list. The server reads it from its
// standard input instead.
const REDIS_SCRIPT: &str =
    "exec docker-entrypoint.sh redis-server - <<CONFIG\n$REDIS_CONFIG\nCONFIG";

impl Engine {
    /// The pinned image it runs.
    pub fn image(self) -> &'static str {
        match self {
            Self::Postgres => "postgres:18",
            Self::Mysql => "mysql:8.4",
            Self::Redis => "redis:8",
        }
    }

    /// Settings to connect to one published on `port` of this machine.
    pub fn params(self, port: u16) -> ConnectionParams {
        let host = "127.0.0.1".to_owned();
        match self {
            Self::Postgres => ConnectionParams::Postgres {
                host,
                port,
                database: "postgres".into(),
                user: "postgres".into(),
                tls: TlsMode::Prefer,
                root_certificate: None,
            },
            Self::Mysql => ConnectionParams::Mysql {
                host,
                port,
                database: String::new(),
                user: "root".into(),
                tls: TlsMode::Prefer,
                root_certificate: None,
            },
            Self::Redis => ConnectionParams::Redis {
                host,
                port,
                database: 0,
                user: None,
                tls: false,
                root_certificate: None,
            },
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::Redis => "redis",
        }
    }

    pub(crate) fn from_label(label: &str) -> Option<Self> {
        [Self::Postgres, Self::Mysql, Self::Redis]
            .into_iter()
            .find(|engine| engine.label() == label)
    }

    fn port(self) -> u16 {
        match self {
            Self::Postgres => 5432,
            Self::Mysql => 3306,
            Self::Redis => 6379,
        }
    }

    fn data_directory(self) -> &'static str {
        match self {
            // Since version 18 the image keeps each version in a subdirectory.
            Self::Postgres => "/var/lib/postgresql",
            Self::Mysql => "/var/lib/mysql",
            Self::Redis => "/data",
        }
    }

    /// The variable that gives the container its password, and its value.
    pub(crate) fn environment(self, password: &SecretString) -> (&'static str, SecretString) {
        let password = password.expose_secret();
        match self {
            Self::Postgres => ("POSTGRES_PASSWORD", password.into()),
            Self::Mysql => ("MYSQL_ROOT_PASSWORD", password.into()),
            Self::Redis => {
                // Every byte escaped, so no password can add another setting.
                let escaped: String = password
                    .bytes()
                    .map(|byte| format!("\\x{byte:02x}"))
                    .collect();
                ("REDIS_CONFIG", format!("requirepass \"{escaped}\"").into())
            }
        }
    }

    /// Arguments of `docker run` for a container called `name`. With `keep_data`
    /// the data goes to a volume of the same name, else it stays in memory.
    pub(crate) fn run_arguments(self, name: &str, port: u16, keep_data: bool) -> Vec<String> {
        let (variable, _) = self.environment(&SecretString::from(""));
        let directory = self.data_directory();
        let mut arguments: Vec<String> = [
            "run",
            "--detach",
            // Images are only downloaded after the user confirms it.
            "--pull",
            "never",
            "--name",
            name,
            "--label",
            MANAGED_LABEL,
            "--label",
        ]
        .map(String::from)
        .into();
        arguments.push(format!("{ENGINE_LABEL}={}", self.label()));
        arguments.push("--publish".into());
        arguments.push(format!("127.0.0.1:{port}:{}", self.port()));
        // Without a value, so it is taken from the environment of the CLI.
        arguments.extend(["--env".into(), variable.into()]);
        if keep_data {
            arguments.extend(["--volume".into(), format!("{name}:{directory}")]);
        } else {
            arguments.extend(["--tmpfs".into(), directory.into()]);
        }
        arguments.push(self.image().into());
        if self == Self::Redis {
            arguments.extend(["sh", "-c", REDIS_SCRIPT].map(String::from));
        }
        arguments
    }
}

#[cfg(test)]
mod tests {
    use secrecy::{ExposeSecret, SecretString};

    use super::Engine;

    #[test]
    fn containers_are_local_labeled_and_free_of_the_password() {
        let password = SecretString::from("hunter2");
        for engine in [Engine::Postgres, Engine::Mysql, Engine::Redis] {
            let line = engine.run_arguments("dbee-a", 5000, true).join(" ");
            assert!(line.contains("--publish 127.0.0.1:5000:"), "{line}");
            assert!(line.contains("--label dev.dbee.managed=true"), "{line}");
            assert!(line.contains("--pull never"), "{line}");
            assert!(line.contains("--volume dbee-a:/"), "{line}");
            assert!(!line.contains("hunter2"), "{line}");
            let (variable, value) = engine.environment(&password);
            assert!(line.contains(&format!("--env {variable} ")), "{line}");
            assert!(!value.expose_secret().is_empty());
        }
        let thrown_away = Engine::Mysql.run_arguments("dbee-a", 5000, false);
        assert!(thrown_away.join(" ").contains("--tmpfs /var/lib/mysql"));
        assert!(!thrown_away.contains(&"--volume".to_owned()));
    }

    #[test]
    fn a_redis_password_cannot_add_settings() {
        let password = SecretString::from("a\" b\\");
        let (_, value) = Engine::Redis.environment(&password);
        assert_eq!(
            value.expose_secret(),
            r#"requirepass "\x61\x22\x20\x62\x5c""#
        );
    }
}
