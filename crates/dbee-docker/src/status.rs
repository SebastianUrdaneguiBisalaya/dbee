//! What `docker version` says about the installation.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Whether Docker can be used.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum Detection {
    /// There is no Docker CLI, or the saved one stopped working.
    NotFound,
    /// The CLI works but its engine does not answer.
    NotRunning,
    /// Containers can be run.
    Ready {
        /// Version of the engine.
        version: String,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VersionOutput {
    // Only checked to exist: it tells a Docker CLI from another program.
    #[allow(dead_code)]
    client: Component,
    server: Option<Component>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Component {
    version: String,
}

/// Reads the output of `docker version --format '{{json .}}'`.
pub(crate) fn parse(output: &[u8]) -> Detection {
    match serde_json::from_slice::<VersionOutput>(output) {
        Ok(VersionOutput {
            server: Some(server),
            ..
        }) => Detection::Ready {
            version: server.version,
        },
        Ok(_) => Detection::NotRunning,
        Err(_) => Detection::NotFound,
    }
}

#[cfg(test)]
mod tests {
    use super::{Detection, parse};

    #[test]
    fn running_engine_is_ready() {
        let output = br#"{"Client":{"Version":"28.5.2"},"Server":{"Version":"28.4.0","Os":"linux"}}
"#;
        let version = "28.4.0".into();
        assert_eq!(parse(output), Detection::Ready { version });
    }

    #[test]
    fn missing_server_is_not_running() {
        let output = br#"{"Client":{"Version":"28.5.2"},"Server":null}"#;
        assert_eq!(parse(output), Detection::NotRunning);
    }

    #[test]
    fn other_output_is_not_docker() {
        for output in [&b""[..], b"docker 1.0", br#"{"Server":null}"#] {
            assert_eq!(parse(output), Detection::NotFound);
        }
    }
}
