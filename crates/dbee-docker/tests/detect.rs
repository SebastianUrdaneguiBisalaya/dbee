//! Detection against scripts that answer like the Docker CLI.
#![cfg(unix)]

use std::{path::PathBuf, time::Duration};

use dbee_core::{Error, ExecutionContext};
use dbee_docker::{Detection, detect, validate};

// Committed rather than written by the test: running a file that was just
// written can fail while another thread is spawning a process.
fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

#[tokio::test]
async fn detects_the_three_states() {
    let version = "28.4.0".into();
    for (name, expected) in [
        ("ready", Detection::Ready { version }),
        ("stopped", Detection::NotRunning),
        ("missing", Detection::NotFound),
    ] {
        let outcome = detect(Some(&fixture(name)), &ExecutionContext::default()).await;
        assert_eq!(outcome, Ok(expected), "{name}");
    }
}

#[tokio::test]
async fn rejects_paths_that_are_not_a_docker_cli() {
    for program in [fixture("missing"), PathBuf::from("docker")] {
        let outcome = validate(&program, &ExecutionContext::default()).await;
        assert!(matches!(outcome, Err(Error::InvalidInput { .. })));
    }
}

#[tokio::test]
async fn a_hung_cli_times_out_and_can_be_cancelled() {
    let limit = ExecutionContext::with_timeout(Some(Duration::from_millis(100)));
    let outcome = detect(Some(&fixture("hung")), &limit).await;
    assert_eq!(outcome, Err(Error::Timeout));

    let context = ExecutionContext::default();
    context.cancellation.cancel();
    let outcome = detect(Some(&fixture("hung")), &context).await;
    assert_eq!(outcome, Err(Error::Cancelled));
}
