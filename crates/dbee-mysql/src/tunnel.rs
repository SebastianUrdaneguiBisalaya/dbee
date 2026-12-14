//! A temporary local port in front of a dialer, because the client can only
//! connect to an address.

use std::{net::Ipv4Addr, sync::Arc};

use dbee_core::{Dialer, Error, Result};
use tokio::{net::TcpListener, task::JoinHandle};

/// One forwarded connection. The port is closed as soon as it is accepted, and
/// everything closes when this is dropped.
pub(crate) struct Forward {
    port: u16,
    task: JoinHandle<()>,
}

impl Forward {
    /// Dials the server, then listens on the loopback for the client.
    pub(crate) async fn open(dialer: Arc<dyn Dialer>, host: String, port: u16) -> Result<Self> {
        // Dialed first, so its errors are reported and the port lives shortly.
        let mut remote = dialer.dial(host, port).await?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(failed)?;
        let port = listener.local_addr().map_err(failed)?.port();
        let task = tokio::spawn(async move {
            let accepted = listener.accept().await;
            // Closed before any byte is forwarded: never a second connection.
            drop(listener);
            if let Ok((mut local, _)) = accepted {
                // A broken link also surfaces in the client.
                let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
            }
        });
        Ok(Self { port, task })
    }

    pub(crate) fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Forward {
    fn drop(&mut self) {
        // Drops the listener too if nothing connected.
        self.task.abort();
    }
}

fn failed(error: std::io::Error) -> Error {
    Error::Connection {
        message: format!("cannot forward the SSH tunnel: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use std::{net::Ipv4Addr, sync::Arc, time::Duration};

    use async_trait::async_trait;
    use dbee_core::{Dialer, Result, Transport};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
    };

    use super::Forward;

    // Answers every byte with itself.
    struct Echo;

    #[async_trait]
    impl Dialer for Echo {
        async fn dial(self: Arc<Self>, _: String, _: u16) -> Result<Box<dyn Transport>> {
            let (near, far) = tokio::io::duplex(64);
            tokio::spawn(async move {
                let (mut read, mut write) = tokio::io::split(far);
                let _ = tokio::io::copy(&mut read, &mut write).await;
            });
            Ok(Box::new(near))
        }
    }

    async fn closed(port: u16) -> bool {
        for _ in 0..100 {
            if TcpStream::connect((Ipv4Addr::LOCALHOST, port))
                .await
                .is_err()
            {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        false
    }

    #[tokio::test]
    async fn the_port_takes_one_connection_and_closes() {
        let forward = Forward::open(Arc::new(Echo), "db".into(), 3306)
            .await
            .unwrap();
        let mut client = TcpStream::connect((Ipv4Addr::LOCALHOST, forward.port()))
            .await
            .unwrap();
        client.write_all(b"hi").await.unwrap();
        let mut answer = [0; 2];
        client.read_exact(&mut answer).await.unwrap();
        assert_eq!(&answer, b"hi");
        assert!(closed(forward.port()).await);
    }

    #[tokio::test]
    async fn dropping_an_unused_forward_closes_the_port() {
        let forward = Forward::open(Arc::new(Echo), "db".into(), 3306)
            .await
            .unwrap();
        let port = forward.port();
        drop(forward);
        assert!(closed(port).await);
    }
}
