//! Runs the Docker CLI.

use std::{io, path::Path, process::Stdio};

use secrecy::{ExposeSecret, SecretString};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::Command,
};

// Far more than what is read from the CLI, so that neither a long pull nor a
// wrong program can fill the memory.
const MAX_OUTPUT: usize = 64 * 1024;

/// What a finished run of the CLI left.
pub(crate) struct Output {
    pub(crate) success: bool,
    pub(crate) stdout: Vec<u8>,
    pub(crate) stderr: Vec<u8>,
}

/// Runs `program`, adding `environment` to the variables it inherits: secrets
/// go there because arguments are visible to other processes. Dropping the
/// future kills the process, so the caller's limits also stop it.
pub(crate) async fn run(
    program: &Path,
    arguments: &[String],
    environment: &[(&str, &SecretString)],
) -> io::Result<Output> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for (name, value) in environment {
        command.env(name, value.expose_secret());
    }
    // CREATE_NO_WINDOW: no console flashes over the app.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn()?;
    let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
    // Together, or a full pipe would block the CLI.
    let (stdout, stderr) = tokio::join!(drain(stdout), drain(stderr));
    let status = child.wait().await?;
    Ok(Output {
        success: status.success(),
        stdout: stdout?,
        stderr: stderr?,
    })
}

// Reads to the end, keeping only the start.
async fn drain(pipe: Option<impl AsyncRead + Unpin>) -> io::Result<Vec<u8>> {
    let mut kept = Vec::new();
    let Some(mut pipe) = pipe else {
        return Ok(kept);
    };
    let mut chunk = [0; 4096];
    loop {
        let read = pipe.read(&mut chunk).await?;
        if read == 0 {
            return Ok(kept);
        }
        let room = MAX_OUTPUT - kept.len();
        kept.extend(chunk.iter().take(read.min(room)));
    }
}
