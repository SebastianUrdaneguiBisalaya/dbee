//! The containers dbee creates and manages.

use std::{
    future::Future,
    net::{Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    time::Duration,
};

use dbee_core::{Error, ExecutionContext, Result};
use secrecy::{ExposeSecret, SecretString};
use uuid::Uuid;

use crate::{
    Detection, Engine, cli,
    engine::{ENGINE_LABEL, MANAGED_LABEL},
    locate,
};

// Time between two attempts to reach a database that is starting.
const RETRY: Duration = Duration::from_secs(1);

/// The Docker CLI, ready to manage containers.
#[derive(Debug, Clone)]
pub struct Docker {
    program: PathBuf,
}

/// A container that was just created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    /// Name of the container.
    pub container: String,
    /// Volume with its data, unless it is thrown away.
    pub volume: Option<String>,
    /// Port of this machine where the database listens.
    pub port: u16,
}

/// A container dbee created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    /// Its name.
    pub name: String,
    /// What it runs.
    pub engine: Engine,
    /// Whether it is running.
    pub running: bool,
}

impl Docker {
    /// Uses the CLI at `saved`, or else the one found on this system.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DockerNotInstalled`] if there is none.
    pub fn find(saved: Option<&Path>) -> Result<Self> {
        saved
            .map(Path::to_path_buf)
            .or_else(locate::find)
            .map(|program| Self { program })
            .ok_or(Error::DockerNotInstalled)
    }

    /// Whether the image of `engine` is already on this machine.
    ///
    /// # Errors
    ///
    /// Returns [`Error::DockerNotRunning`] if the engine does not answer,
    /// [`Error::Docker`] if it fails, or [`Error::Cancelled`] or
    /// [`Error::Timeout`].
    pub async fn has_image(&self, engine: Engine, context: &ExecutionContext) -> Result<bool> {
        self.has_reference(engine.image(), context).await
    }

    /// Downloads the image of `engine`. Only call it once the user confirmed it.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn pull(&self, engine: Engine, context: &ExecutionContext) -> Result<()> {
        self.output(&["pull", "--quiet", engine.image()], &[], context)
            .await
            .map(drop)
    }

    /// Creates and starts a database on a free port of `127.0.0.1`. Nothing is
    /// left behind if it fails. It may not accept connections yet.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn create(
        &self,
        engine: Engine,
        password: &SecretString,
        keep_data: bool,
        context: &ExecutionContext,
    ) -> Result<Created> {
        let container = format!("dbee-{}", Uuid::new_v4().simple());
        // The port is fixed so that the saved connection survives a restart.
        let port = free_port()?;
        let created = Created {
            volume: keep_data.then(|| container.clone()),
            container,
            port,
        };
        let outcome = self.run(&created, engine, password, context).await;
        match outcome {
            Ok(()) => Ok(created),
            Err(error) => {
                self.discard(&created).await;
                Err(error)
            }
        }
    }

    async fn run(
        &self,
        created: &Created,
        engine: Engine,
        password: &SecretString,
        context: &ExecutionContext,
    ) -> Result<()> {
        if let Some(volume) = &created.volume {
            // Created apart so that it carries the label.
            let arguments = ["volume", "create", "--label", MANAGED_LABEL, volume];
            self.output(&arguments, &[], context).await?;
        }
        let arguments =
            engine.run_arguments(&created.container, created.port, created.volume.is_some());
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let (variable, value) = engine.environment(password);
        self.output(&arguments, &[(variable, &value)], context)
            .await
            .map(drop)
    }

    /// Removes a container that could not be used, and its data.
    pub async fn discard(&self, created: &Created) {
        // Its own limits: the operation may have been cancelled or timed out.
        let context = ExecutionContext::default();
        let arguments = ["rm", "--force", "--volumes", &created.container];
        // The failure that led here is the one worth reporting.
        let _ = self.output(&arguments, &[], &context).await;
        if let Some(volume) = &created.volume {
            let _ = self.output(&["volume", "rm", volume], &[], &context).await;
        }
    }

    /// The containers dbee created, running or not.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn containers(&self, context: &ExecutionContext) -> Result<Vec<Container>> {
        let label = format!("label={MANAGED_LABEL}");
        let format = format!("{{{{.Names}}}}\t{{{{.State}}}}\t{{{{.Label \"{ENGINE_LABEL}\"}}}}");
        let arguments = ["ps", "--all", "--filter", &label, "--format", &format];
        let output = self.output(&arguments, &[], context).await?;
        Ok(output.lines().filter_map(parse_container).collect())
    }

    /// Starts a container dbee created.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] if dbee did not create it, and otherwise
    /// the same as [`Docker::has_image`].
    pub async fn start(&self, name: &str, context: &ExecutionContext) -> Result<()> {
        self.require_managed(name, context).await?;
        self.output(&["start", name], &[], context).await.map(drop)
    }

    /// Stops a container dbee created.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::start`].
    pub async fn stop(&self, name: &str, context: &ExecutionContext) -> Result<()> {
        self.require_managed(name, context).await?;
        self.output(&["stop", name], &[], context).await.map(drop)
    }

    /// Removes a container dbee created, running or not. One that is already
    /// gone, or that dbee did not create, is left alone.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn remove_container(&self, name: &str, context: &ExecutionContext) -> Result<()> {
        if self.is_managed(name, context).await? {
            // `--volumes` only removes the anonymous ones.
            let arguments = ["rm", "--force", "--volumes", name];
            self.output(&arguments, &[], context).await?;
        }
        Ok(())
    }

    /// Whether dbee created a volume called `name` that is still there.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn has_volume(&self, name: &str, context: &ExecutionContext) -> Result<bool> {
        let label = format!("label={MANAGED_LABEL}");
        let arguments = ["volume", "ls", "--quiet", "--filter", &label];
        let volumes = self.output(&arguments, &[], context).await?;
        Ok(volumes.lines().any(|line| line == name))
    }

    /// Removes a volume dbee created, with its data. One that is already gone,
    /// or that dbee did not create, is left alone.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn remove_volume(&self, name: &str, context: &ExecutionContext) -> Result<()> {
        if self.has_volume(name, context).await? {
            self.output(&["volume", "rm", name], &[], context).await?;
        }
        Ok(())
    }

    /// Whether `image` is here and no container uses it, other than the one
    /// called `except`, which is about to be removed. Containers that dbee did
    /// not create count too.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn is_image_unused(
        &self,
        image: &str,
        except: Option<&str>,
        context: &ExecutionContext,
    ) -> Result<bool> {
        if !self.has_reference(image, context).await? {
            return Ok(false);
        }
        let filter = format!("ancestor={image}");
        let arguments = ["ps", "--all", "--filter", &filter, "--format", "{{.Names}}"];
        let users = self.output(&arguments, &[], context).await?;
        Ok(unused(&users, except))
    }

    /// Removes `image` if no container uses it. Returns whether it did. Only
    /// call it for an image dbee downloaded.
    ///
    /// # Errors
    ///
    /// Same as [`Docker::has_image`].
    pub async fn remove_unused_image(
        &self,
        image: &str,
        context: &ExecutionContext,
    ) -> Result<bool> {
        if !self.is_image_unused(image, None, context).await? {
            return Ok(false);
        }
        // Not forced, so Docker itself refuses if a container appears meanwhile.
        self.output(&["image", "rm", image], &[], context).await?;
        Ok(true)
    }

    async fn has_reference(&self, image: &str, context: &ExecutionContext) -> Result<bool> {
        // Listing succeeds with no result, unlike inspecting a missing image.
        let arguments = ["image", "ls", "--quiet", image];
        let found = self.output(&arguments, &[], context).await?;
        Ok(!found.trim().is_empty())
    }

    async fn is_managed(&self, name: &str, context: &ExecutionContext) -> Result<bool> {
        let containers = self.containers(context).await?;
        Ok(containers.iter().any(|container| container.name == name))
    }

    async fn require_managed(&self, name: &str, context: &ExecutionContext) -> Result<()> {
        if self.is_managed(name, context).await? {
            Ok(())
        } else {
            Err(not_managed())
        }
    }

    // Standard output of a command that must succeed.
    async fn output(
        &self,
        arguments: &[&str],
        environment: &[(&str, &SecretString)],
        context: &ExecutionContext,
    ) -> Result<String> {
        let arguments: Vec<String> = arguments.iter().map(|&text| text.to_owned()).collect();
        let output = context
            .run(async {
                cli::run(&self.program, &arguments, environment)
                    .await
                    .map_err(|error| Error::Docker {
                        message: error.to_string(),
                    })
            })
            .await?;
        if output.success {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        // Asked, because how the CLI words it changes between versions.
        if crate::probe(&self.program, context).await? == Detection::NotRunning {
            return Err(Error::DockerNotRunning);
        }
        let mut message = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        // Docker does not print them, but an error must never carry one.
        for (_, secret) in environment {
            message = message.replace(secret.expose_secret(), "***");
        }
        Err(Error::Docker { message })
    }
}

/// Tries `ping` until it succeeds, within the limits of `context`.
///
/// # Errors
///
/// Returns [`Error::Cancelled`], or [`Error::Timeout`] if it never succeeds.
pub async fn wait_until_ready<F>(
    mut ping: impl FnMut() -> F,
    context: &ExecutionContext,
) -> Result<()>
where
    F: Future<Output = Result<()>>,
{
    context
        .run(async {
            // Failures are expected while the server initializes.
            while ping().await.is_err() {
                tokio::time::sleep(RETRY).await;
            }
            Ok(())
        })
        .await
}

fn parse_container(line: &str) -> Option<Container> {
    let mut fields = line.split('\t');
    let (name, state, engine) = (fields.next()?, fields.next()?, fields.next()?);
    Some(Container {
        name: name.into(),
        engine: Engine::from_label(engine)?,
        running: state == "running",
    })
}

// `users` are the names of the containers of an image, one per line.
fn unused(users: &str, except: Option<&str>) -> bool {
    users.lines().all(|name| Some(name) == except)
}

fn not_managed() -> Error {
    Error::InvalidInput {
        message: "dbee did not create a database with that name".into(),
    }
}

fn free_port() -> Result<u16> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .map_err(|error| Error::Connection {
            message: format!("no free port: {error}"),
        })
}

#[cfg(test)]
mod tests {
    use dbee_core::{Error, ExecutionContext};

    use super::{Container, parse_container, unused, wait_until_ready};
    use crate::Engine;

    #[test]
    fn an_image_is_in_use_by_any_other_container() {
        assert!(unused("", None));
        assert!(unused("dbee-a\n", Some("dbee-a")));
        assert!(!unused("dbee-a\n", None));
        assert!(!unused("dbee-a\nsomeone-elses\n", Some("dbee-a")));
    }

    #[test]
    fn reads_the_listed_containers() {
        let container = Container {
            name: "dbee-a".into(),
            engine: Engine::Mysql,
            running: false,
        };
        assert_eq!(parse_container("dbee-a\texited\tmysql"), Some(container));
        assert_eq!(parse_container("dbee-a\trunning\tother"), None);
    }

    #[tokio::test(start_paused = true)]
    async fn waiting_retries_until_the_ping_or_the_time_limit() {
        let mut attempts = 0;
        let ping = || {
            attempts += 1;
            let ready = attempts == 3;
            async move { if ready { Ok(()) } else { Err(Error::Timeout) } }
        };
        let outcome = wait_until_ready(ping, &ExecutionContext::default()).await;
        assert_eq!((outcome, attempts), (Ok(()), 3));

        let never = || async { Err(Error::Cancelled) };
        let outcome = wait_until_ready(never, &ExecutionContext::default()).await;
        assert_eq!(outcome, Err(Error::Timeout));
    }
}
