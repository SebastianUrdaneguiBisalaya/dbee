//! Runs the Docker CLI.

use std::{io, path::Path, process::Stdio};

use tokio::{io::AsyncReadExt, process::Command};

// Far more than the CLI prints, so a wrong program cannot fill the memory.
const MAX_OUTPUT: u64 = 64 * 1024;

/// Standard output of `program`, whatever its exit status. Dropping the future
/// kills the process, so the caller's limits also stop it.
pub(crate) async fn output(program: &Path, arguments: &[&str]) -> io::Result<Vec<u8>> {
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    // CREATE_NO_WINDOW: no console flashes over the app.
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    let mut child = command.spawn()?;
    let mut output = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        stdout.take(MAX_OUTPUT).read_to_end(&mut output).await?;
    }
    child.wait().await?;
    Ok(output)
}
