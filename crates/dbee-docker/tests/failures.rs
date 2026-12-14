//! How a failed command is reported, against scripts that fail.
#![cfg(unix)]

use std::path::PathBuf;

use dbee_core::{Error, ExecutionContext};
use dbee_docker::Docker;

#[tokio::test]
async fn a_stopped_engine_is_told_apart_from_other_failures() {
    let context = ExecutionContext::default();
    let listing = async |script: &str| {
        let program = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(script);
        let docker = Docker::find(Some(&program)).unwrap();
        docker.containers(&context).await
    };
    assert_eq!(listing("unreachable").await, Err(Error::DockerNotRunning));
    let message = "no space left on device".into();
    assert_eq!(listing("failing").await, Err(Error::Docker { message }));
}
