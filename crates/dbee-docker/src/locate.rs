//! Where the Docker CLI is installed.

use std::{env, path::PathBuf};

const PROGRAM: &str = if cfg!(windows) {
    "docker.exe"
} else {
    "docker"
};

/// The first Docker CLI on `PATH` or in the usual install locations.
pub(crate) fn find() -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    first(env::split_paths(&path).chain(install_directories()))
}

fn first(directories: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    directories
        // A relative entry would run whatever is in the current directory.
        .filter(|directory| directory.is_absolute())
        .map(|directory| directory.join(PROGRAM))
        .find(|program| program.is_file())
}

// Apps opened from the desktop do not inherit the `PATH` of the shell.
#[cfg(target_os = "macos")]
fn install_directories() -> impl Iterator<Item = PathBuf> {
    [
        Some("/usr/local/bin".into()),
        Some("/opt/homebrew/bin".into()),
        under("HOME", ".docker/bin"),
        Some("/Applications/Docker.app/Contents/Resources/bin".into()),
    ]
    .into_iter()
    .flatten()
}

#[cfg(windows)]
fn install_directories() -> impl Iterator<Item = PathBuf> {
    [
        under("ProgramFiles", r"Docker\Docker\resources\bin"),
        under("ProgramData", r"DockerDesktop\version-bin"),
        under("LOCALAPPDATA", r"Programs\DockerDesktop\resources\bin"),
    ]
    .into_iter()
    .flatten()
}

#[cfg(not(any(target_os = "macos", windows)))]
fn install_directories() -> impl Iterator<Item = PathBuf> {
    [
        Some("/usr/bin".into()),
        Some("/usr/local/bin".into()),
        Some("/snap/bin".into()),
        // Rootless installs.
        under("HOME", "bin"),
        under("HOME", ".docker/bin"),
    ]
    .into_iter()
    .flatten()
}

fn under(variable: &str, rest: &str) -> Option<PathBuf> {
    env::var_os(variable).map(|base| PathBuf::from(base).join(rest))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{PROGRAM, first};

    #[test]
    fn takes_the_first_absolute_directory_with_the_cli() {
        let root = std::env::temp_dir().join(format!("dbee-docker-{}", std::process::id()));
        let (empty, installed) = (root.join("empty"), root.join("installed"));
        std::fs::create_dir_all(&empty).unwrap();
        std::fs::create_dir_all(&installed).unwrap();
        std::fs::write(installed.join(PROGRAM), "").unwrap();
        let found = first([PathBuf::from("."), empty, installed.clone()].into_iter());
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, Some(installed.join(PROGRAM)));
    }
}
