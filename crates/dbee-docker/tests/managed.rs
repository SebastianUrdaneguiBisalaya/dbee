//! What is refused or skipped without dbee's label, against a script that lists nothing.
#![cfg(unix)]

use std::path::PathBuf;

use dbee_core::{Error, ExecutionContext};
use dbee_docker::Docker;

#[tokio::test]
async fn containers_of_others_are_left_alone() {
    let empty = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty");
    let docker = Docker::find(Some(&empty)).unwrap();
    let context = ExecutionContext::default();
    let outcomes = [
        docker.start("other", &context).await,
        docker.stop("other", &context).await,
    ];
    for outcome in outcomes {
        assert!(
            matches!(outcome, Err(Error::InvalidInput { .. })),
            "{outcome:?}"
        );
    }
    // The script fails no command, so only being skipped keeps these `Ok`.
    assert_eq!(docker.remove_container("other", &context).await, Ok(()));
    assert_eq!(docker.remove_volume("other", &context).await, Ok(()));
}
