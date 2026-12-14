//! What is refused without dbee's label, against a script that lists nothing.
#![cfg(unix)]

use std::path::PathBuf;

use dbee_core::{Error, ExecutionContext};
use dbee_docker::Docker;

#[tokio::test]
async fn containers_of_others_and_unconfirmed_removals_are_refused() {
    let empty = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty");
    let docker = Docker::find(Some(&empty)).unwrap();
    let context = ExecutionContext::default();
    let outcomes = [
        docker.start("other", &context).await,
        docker.stop("other", &context).await,
        docker.remove("other", true, true, &context).await,
        docker.remove("dbee-a", true, false, &context).await,
    ];
    for outcome in outcomes {
        assert!(
            matches!(outcome, Err(Error::InvalidInput { .. })),
            "{outcome:?}"
        );
    }
}
