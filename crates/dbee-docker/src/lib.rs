//! Docker of dbee: finds the CLI, tells whether its engine is running, and
//! creates and manages database containers.
//!
//! The CLI is run directly, without a shell. Only Docker is supported.

#![warn(missing_docs)]

mod cli;
mod containers;
mod engine;
mod locate;
mod password;
mod status;

use std::path::Path;

use dbee_core::{Error, ExecutionContext, Result};

pub use containers::{Container, Created, Docker, wait_until_ready};
pub use engine::Engine;
pub use password::{check_password, generate_password};
pub use status::Detection;

/// Detects Docker with the CLI at `saved`, or else with the one found on this
/// system. A `saved` path that stops working is not replaced by another, so
/// that the user's choice is never silently ignored.
///
/// # Errors
///
/// Returns [`Error::Cancelled`] or [`Error::Timeout`] if the CLI did not answer
/// within the limits of `context`.
pub async fn detect(saved: Option<&Path>, context: &ExecutionContext) -> Result<Detection> {
    match saved.map(Path::to_path_buf).or_else(locate::find) {
        Some(program) => probe(&program, context).await,
        None => Ok(Detection::NotFound),
    }
}

/// Detects Docker with a CLI path given by the user, to be saved if it is one.
///
/// # Errors
///
/// Returns [`Error::InvalidInput`] if `program` is not an absolute path to a
/// Docker CLI, and [`Error::Cancelled`] or [`Error::Timeout`] if it did not
/// answer within the limits of `context`.
pub async fn validate(program: &Path, context: &ExecutionContext) -> Result<Detection> {
    // A relative path would depend on where dbee was started from.
    if !program.is_absolute() {
        return Err(Error::InvalidInput {
            message: "the path of the Docker CLI must be absolute".into(),
        });
    }
    match probe(program, context).await? {
        Detection::NotFound => Err(Error::InvalidInput {
            message: "no Docker CLI answers at that path".into(),
        }),
        detection => Ok(detection),
    }
}

async fn probe(program: &Path, context: &ExecutionContext) -> Result<Detection> {
    let output = context
        .run(async {
            // The exit status is ignored: it is a failure when only the engine
            // is down, and the output still describes the CLI.
            let arguments = ["version", "--format", "{{json .}}"].map(String::from);
            Ok(cli::run(program, &arguments, &[]).await)
        })
        .await?;
    Ok(output.map_or(Detection::NotFound, |output| status::parse(&output.stdout)))
}
