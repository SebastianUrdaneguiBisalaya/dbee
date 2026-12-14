//! Connections from `postgres://`, `mysql://` and `redis://` URLs.
//!
//! Errors never repeat the input, because it may contain a password.

use dbee_core::{ConnectionParams, Error, Result, TlsMode};
use percent_encoding::percent_decode_str;
use secrecy::SecretString;
use url::Url;

use crate::{ConnectionDraft, connections::default_query_timeout};

/// A connection read from a URL, with its password kept apart.
#[derive(Debug)]
pub struct ImportedConnection {
    /// Settings to save.
    pub draft: ConnectionDraft,
    /// Password to put in the credential store.
    pub password: Option<SecretString>,
}

/// Reads a `postgres`, `postgresql`, `mysql`, `redis` or `rediss` URL.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`] if the URL is malformed, has no host or uses
/// an unsupported scheme or option.
pub fn parse_connection_url(input: &str) -> Result<ImportedConnection> {
    let url = Url::parse(input.trim()).map_err(|error| invalid(&error.to_string()))?;
    let host = decode(url.host_str().unwrap_or_default())?;
    // IPv6 addresses are bracketed in URLs but not when connecting.
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let mut user = decode(url.username())?;
    let mut password = url.password().map(decode).transpose()?;
    let path = decode(url.path().trim_start_matches('/'))?;

    let params = match url.scheme() {
        "postgres" | "postgresql" => {
            let mut tls = TlsMode::default();
            let mut root_certificate = None;
            for (key, value) in url.query_pairs() {
                match key.as_ref() {
                    "sslmode" => tls = tls_mode(&value)?,
                    // `system` is libpq's name for the default authorities.
                    "sslrootcert" => root_certificate = Some(value.into_owned()),
                    "user" => user = value.into_owned(),
                    "password" => password = Some(value.into_owned()),
                    // Other libpq options have no setting in dbee.
                    _ => {}
                }
            }
            let root_certificate = match root_certificate.as_deref() {
                Some("system") => {
                    tls = TlsMode::VerifyFull;
                    None
                }
                Some(path) => {
                    // libpq also verifies when `require` comes with a certificate.
                    if tls == TlsMode::Require {
                        tls = TlsMode::VerifyFull;
                    }
                    Some(path.into())
                }
                None => None,
            };
            ConnectionParams::Postgres {
                host: host.clone(),
                port: url.port().unwrap_or(5432),
                database: if path.is_empty() { user.clone() } else { path },
                user,
                tls,
                root_certificate,
            }
        }
        "mysql" => {
            let mut tls = None;
            let mut root_certificate = None;
            for (key, value) in url.query_pairs() {
                match key.as_ref() {
                    "ssl-mode" | "sslmode" | "sslMode" => tls = Some(mysql_tls_mode(&value)?),
                    "ssl-ca" => root_certificate = Some(value.into_owned().into()),
                    "user" => user = value.into_owned(),
                    "password" => password = Some(value.into_owned()),
                    // Other client options have no setting in dbee.
                    _ => {}
                }
            }
            // MySQL clients also verify when a certificate comes without a mode.
            if root_certificate.is_some() && matches!(tls, None | Some(TlsMode::Require)) {
                tls = Some(TlsMode::VerifyFull);
            }
            ConnectionParams::Mysql {
                host: host.clone(),
                port: url.port().unwrap_or(3306),
                database: path,
                user,
                tls: tls.unwrap_or_default(),
                root_certificate,
            }
        }
        scheme @ ("redis" | "rediss") => ConnectionParams::Redis {
            host: host.clone(),
            port: url.port().unwrap_or(6379),
            database: if path.is_empty() {
                0
            } else {
                path.parse()
                    .map_err(|_| invalid("the Redis database must be a number"))?
            },
            user: (!user.is_empty()).then_some(user),
            tls: scheme == "rediss",
            root_certificate: None,
        },
        _ => return Err(invalid("use a postgres://, mysql:// or redis:// URL")),
    };
    params.validate()?;

    let name = match &params {
        ConnectionParams::Postgres { database, .. } | ConnectionParams::Mysql { database, .. }
            if !database.is_empty() =>
        {
            database.clone()
        }
        _ => host,
    };
    Ok(ImportedConnection {
        draft: ConnectionDraft {
            name,
            color: None,
            environment: None,
            read_only: false,
            params,
            ssh: None,
            query_timeout_seconds: default_query_timeout(),
        },
        password: password.filter(|p| !p.is_empty()).map(SecretString::from),
    })
}

fn tls_mode(value: &str) -> Result<TlsMode> {
    match value {
        "disable" => Ok(TlsMode::Disable),
        "allow" | "prefer" => Ok(TlsMode::Prefer),
        "require" => Ok(TlsMode::Require),
        // `verify-ca` is rounded up, never down, to full verification.
        "verify-ca" | "verify-full" => Ok(TlsMode::VerifyFull),
        _ => Err(invalid("unknown sslmode")),
    }
}

fn mysql_tls_mode(value: &str) -> Result<TlsMode> {
    match value.to_ascii_uppercase().as_str() {
        "DISABLED" => Ok(TlsMode::Disable),
        "PREFERRED" => Ok(TlsMode::Prefer),
        "REQUIRED" => Ok(TlsMode::Require),
        // `VERIFY_CA` is rounded up, never down, to full verification.
        "VERIFY_CA" | "VERIFY_IDENTITY" => Ok(TlsMode::VerifyFull),
        _ => Err(invalid("unknown ssl-mode")),
    }
}

fn decode(part: &str) -> Result<String> {
    percent_decode_str(part)
        .decode_utf8()
        .map(|text| text.into_owned())
        .map_err(|_| invalid("the URL is not valid UTF-8"))
}

fn invalid(message: &str) -> Error {
    Error::InvalidInput {
        message: message.into(),
    }
}

#[cfg(test)]
mod tests {
    use dbee_core::{ConnectionParams, TlsMode};
    use secrecy::ExposeSecret;

    use super::parse_connection_url;

    #[test]
    fn postgres_url_fills_settings_and_separates_the_password() {
        let imported = parse_connection_url(
            "postgresql://ana:p%40ss%3Aword@db.example.com/shop?sslmode=require&channel_binding=require",
        )
        .unwrap();
        assert_eq!(
            imported.draft.params,
            ConnectionParams::Postgres {
                host: "db.example.com".into(),
                port: 5432,
                database: "shop".into(),
                user: "ana".into(),
                tls: TlsMode::Require,
                root_certificate: None,
            }
        );
        assert_eq!(imported.password.unwrap().expose_secret(), "p@ss:word");
    }

    #[test]
    fn root_certificate_turns_on_verification() {
        let imported = parse_connection_url(
            "postgres://u@host/db?sslmode=require&sslrootcert=%2Fcerts%2Frds.pem",
        )
        .unwrap();
        assert!(matches!(
            imported.draft.params,
            ConnectionParams::Postgres {
                tls: TlsMode::VerifyFull,
                root_certificate: Some(path),
                ..
            } if path == std::path::Path::new("/certs/rds.pem")
        ));
        // Without verification the certificate would be silently ignored.
        assert!(parse_connection_url("postgres://u@host/db?sslrootcert=a.pem").is_err());
    }

    #[test]
    fn mysql_url_fills_settings_and_separates_the_password() {
        let imported =
            parse_connection_url("mysql://ana:p%40ss@db.example.com/shop?ssl-mode=REQUIRED")
                .unwrap();
        assert_eq!(imported.draft.name, "shop");
        assert_eq!(
            imported.draft.params,
            ConnectionParams::Mysql {
                host: "db.example.com".into(),
                port: 3306,
                database: "shop".into(),
                user: "ana".into(),
                tls: TlsMode::Require,
                root_certificate: None,
            }
        );
        assert!(!format!("{:?}", imported.draft).contains("p@ss"));
        assert_eq!(imported.password.unwrap().expose_secret(), "p@ss");

        let verified = parse_connection_url("mysql://u@host/?ssl-ca=a.pem").unwrap();
        assert!(matches!(
            verified.draft.params,
            ConnectionParams::Mysql {
                tls: TlsMode::VerifyFull,
                ..
            }
        ));
        assert!(parse_connection_url("mysql://u@host/?ssl-mode=PREFERRED&ssl-ca=a.pem").is_err());
    }

    #[test]
    fn redis_url_with_tls_and_ipv6() {
        let imported = parse_connection_url("rediss://:secret@[::1]:7000/2").unwrap();
        assert_eq!(
            imported.draft.params,
            ConnectionParams::Redis {
                host: "::1".into(),
                port: 7000,
                database: 2,
                user: None,
                tls: true,
                root_certificate: None,
            }
        );
    }

    #[test]
    fn rejections_do_not_echo_the_password() {
        for url in [
            "oracle://u:hunter2@host/db",
            "mysql://u:hunter2@host/db?ssl-mode=hunter2",
            "postgres://u:hunter2@host:99999/db",
            "postgres://u:hunter2@host/db?sslmode=hunter2",
            "redis://u:hunter2@host/x",
        ] {
            let error = parse_connection_url(url).unwrap_err();
            assert!(!format!("{error} {error:?}").contains("hunter2"), "{url}");
        }
    }
}
