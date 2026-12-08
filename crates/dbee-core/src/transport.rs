//! How drivers reach a server that is not directly accessible.

use std::sync::Arc;

use async_trait::async_trait;
use tokio::io::{AsyncRead, AsyncWrite};

use crate::Result;

/// A byte stream to a server.
pub trait Transport: AsyncRead + AsyncWrite + Unpin + Send {}

impl<T: AsyncRead + AsyncWrite + Unpin + Send> Transport for T {}

/// Opens streams on behalf of a driver, such as through an SSH tunnel.
#[async_trait]
pub trait Dialer: Send + Sync {
    /// Connects to `host` and `port`, resolved on the far side.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`](crate::Error::Connection) if it cannot be
    /// reached.
    async fn dial(self: Arc<Self>, host: String, port: u16) -> Result<Box<dyn Transport>>;
}
