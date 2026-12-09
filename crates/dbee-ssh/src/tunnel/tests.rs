//! Tests against an SSH server running inside the test.

use std::{path::PathBuf, sync::Arc};

use dbee_core::{
    ConnectionParams, Dialer, Driver, Error, ExecutionContext, PageRequest, SqlDriver, SshParams,
    TlsMode,
};
use russh::{
    Channel,
    keys::{
        PrivateKey, encode_pkcs8_pem_encrypted, ssh_key::private::Ed25519Keypair,
        ssh_key::public::PublicKey,
    },
    server::{self, Auth, ChannelOpenHandle, Msg, Session, VerifiedPublicKey},
};
use secrecy::SecretString;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional},
    net::{TcpListener, TcpStream},
    task::{JoinHandle, JoinSet},
};

use super::SshTunnel;

fn key(seed: u8) -> PrivateKey {
    PrivateKey::from(Ed25519Keypair::from_seed(&[seed; 32]))
}

// Accepts the password "pw" and the client key, and forwards what is asked.
struct Server(PublicKey);

impl server::Handler for Server {
    type Error = russh::Error;

    async fn auth_password(&mut self, _: &str, password: &str) -> Result<Auth, Self::Error> {
        Ok(if password == "pw" {
            Auth::Accept
        } else {
            Auth::reject()
        })
    }

    async fn auth_publickey(
        &mut self,
        _: &str,
        key: VerifiedPublicKey<'_>,
    ) -> Result<Auth, Self::Error> {
        Ok(if key.public_key.key_data() == self.0.key_data() {
            Auth::Accept
        } else {
            Auth::reject()
        })
    }

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host: &str,
        port: u32,
        _: &str,
        _: u32,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> Result<(), Self::Error> {
        let target = (host.to_owned(), u16::try_from(port).unwrap());
        tokio::spawn(async move {
            let mut target = TcpStream::connect(target).await.unwrap();
            reply.accept().await;
            let _ = copy_bidirectional(&mut channel.into_stream(), &mut target).await;
        });
        Ok(())
    }
}

// Stops the server when the test ends, also if it fails.
struct Running(JoinHandle<()>);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.abort();
    }
}

// Starts a server inside this test with the host key of `seed`.
fn serve(seed: u8, listener: TcpListener) -> Running {
    let config = Arc::new(server::Config {
        keys: vec![key(seed)],
        auth_rejection_time: std::time::Duration::ZERO,
        ..server::Config::default()
    });
    Running(tokio::spawn(async move {
        // Its sessions end with it.
        let mut sessions = JoinSet::new();
        while let Ok((socket, _)) = listener.accept().await {
            let handler = Server(key(9).public_key().clone());
            let config = config.clone();
            sessions.spawn(async move {
                if let Ok(session) = server::run_stream(config, socket, handler).await {
                    let _ = session.await;
                }
            });
        }
    }))
}

async fn listener() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    (listener, port)
}

// A file that is removed when the test ends, also if it fails.
struct Temporary(PathBuf);

impl Drop for Temporary {
    fn drop(&mut self) {
        // It may never have been created.
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temporary(name: &str) -> Temporary {
    let path = std::env::temp_dir().join(format!("dbee-ssh-{name}-{}", std::process::id()));
    let _ = std::fs::remove_file(&path);
    Temporary(path)
}

fn params(port: u16, key: Option<PathBuf>) -> SshParams {
    SshParams {
        host: "127.0.0.1".into(),
        port,
        user: "tunnel".into(),
        key,
    }
}

async fn connect(
    params: &SshParams,
    secret: &str,
    known_hosts: &std::path::Path,
    approved: Option<&str>,
) -> dbee_core::Result<SshTunnel> {
    let secret = SecretString::from(secret);
    let context = ExecutionContext::default();
    SshTunnel::connect(params, Some(&secret), known_hosts, approved, &context).await
}

#[tokio::test]
async fn host_keys_must_be_approved_and_never_change() {
    let hosts_file = temporary("hosts");
    let hosts = hosts_file.0.clone();
    let (socket, port) = listener().await;
    let _server = serve(1, socket);
    let params = params(port, None);

    let Err(Error::UnknownHostKey { fingerprint, .. }) = connect(&params, "pw", &hosts, None).await
    else {
        panic!("an unknown server must not be trusted");
    };
    let other = connect(&params, "pw", &hosts, Some("SHA256:other")).await;
    assert!(matches!(other, Err(Error::UnknownHostKey { .. })));
    assert!(!hosts.exists());

    connect(&params, "pw", &hosts, Some(&fingerprint))
        .await
        .unwrap();
    connect(&params, "pw", &hosts, None).await.unwrap();
    let wrong = connect(&params, "nope", &hosts, None).await;
    assert!(matches!(wrong, Err(Error::Connection { .. })));

    // Another server now answers under the same name.
    let recorded = std::fs::read_to_string(&hosts).unwrap();
    let (socket, other_port) = listener().await;
    let _other = serve(2, socket);
    std::fs::write(
        &hosts,
        recorded.replace(&format!(":{port} "), &format!(":{other_port} ")),
    )
    .unwrap();
    let mut moved = params.clone();
    moved.port = other_port;
    let changed = connect(&moved, "pw", &hosts, Some(&fingerprint)).await;
    assert!(matches!(changed, Err(Error::HostKeyChanged { .. })));
}

#[tokio::test]
async fn encrypted_key_logs_in_and_forwards_bytes() {
    let (hosts_file, identity_file) = (temporary("key-hosts"), temporary("identity"));
    let (hosts, identity) = (hosts_file.0.clone(), identity_file.0.clone());
    let mut pem = Vec::new();
    encode_pkcs8_pem_encrypted(&key(9), b"phrase", 16, &mut pem).unwrap();
    std::fs::write(&identity, pem).unwrap();
    let (socket, port) = listener().await;
    let _server = serve(1, socket);
    let params = params(port, Some(identity.clone()));
    let fingerprint = key(1)
        .public_key()
        .fingerprint(Default::default())
        .to_string();

    let locked = connect(&params, "wrong", &hosts, Some(&fingerprint)).await;
    assert!(matches!(locked, Err(Error::Connection { .. })));
    let tunnel = connect(&params, "phrase", &hosts, Some(&fingerprint))
        .await
        .unwrap();

    let (echo, echo_port) = listener().await;
    tokio::spawn(async move {
        let (mut socket, _) = echo.accept().await.unwrap();
        let (mut read, mut write) = socket.split();
        let _ = tokio::io::copy(&mut read, &mut write).await;
    });
    let mut stream = Arc::new(tunnel)
        .dial("127.0.0.1".into(), echo_port)
        .await
        .unwrap();
    stream.write_all(b"ping").await.unwrap();
    let mut answer = [0; 4];
    stream.read_exact(&mut answer).await.unwrap();
    assert_eq!(&answer, b"ping");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs make db-up"]
async fn postgres_queries_and_cancels_through_a_tunnel() {
    let hosts_file = temporary("pg-hosts");
    let hosts = hosts_file.0.clone();
    let (socket, port) = listener().await;
    let _server = serve(1, socket);
    let fingerprint = key(1)
        .public_key()
        .fingerprint(Default::default())
        .to_string();
    let tunnel = connect(&params(port, None), "pw", &hosts, Some(&fingerprint))
        .await
        .unwrap();

    let database = ConnectionParams::Postgres {
        host: "localhost".into(),
        port: 55432,
        database: "postgres".into(),
        user: "postgres".into(),
        tls: TlsMode::VerifyFull,
        root_certificate: Some(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/dev-certs/ca.crt").into(),
        ),
    };
    let context = ExecutionContext::default();
    let driver = dbee_postgres::PostgresConnector::new(&database, Some(&"dbee".into()), false)
        .unwrap()
        .through(Arc::new(tunnel))
        .connect(&context)
        .await
        .unwrap();
    driver.ping(&context).await.unwrap();

    let short = ExecutionContext {
        timeout: std::time::Duration::from_millis(200),
        ..ExecutionContext::default()
    };
    let slow = driver
        .execute("SELECT pg_sleep(60)", &[], PageRequest::default(), &short)
        .await;
    assert_eq!(slow, Err(Error::Timeout));
    // Answers in time only if the server was told to stop.
    let patient = ExecutionContext {
        timeout: std::time::Duration::from_secs(5),
        ..ExecutionContext::default()
    };
    driver.ping(&patient).await.unwrap();
    driver.close().await.unwrap();
}

#[tokio::test]
#[ignore = "needs make db-up"]
async fn redis_connects_through_a_tunnel() {
    let hosts_file = temporary("redis-hosts");
    let (socket, port) = listener().await;
    let _server = serve(1, socket);
    let fingerprint = key(1)
        .public_key()
        .fingerprint(Default::default())
        .to_string();
    let tunnel = connect(&params(port, None), "pw", &hosts_file.0, Some(&fingerprint))
        .await
        .unwrap();

    let database = ConnectionParams::Redis {
        host: "localhost".into(),
        port: 56380,
        database: 1,
        user: None,
        tls: true,
        root_certificate: Some(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/dev-certs/ca.crt").into(),
        ),
    };
    let context = ExecutionContext::default();
    let driver = dbee_redis::RedisConnector::new(&database, Some(&"dbee".into()), false)
        .unwrap()
        .through(Arc::new(tunnel))
        .connect(&context)
        .await
        .unwrap();
    driver.ping(&context).await.unwrap();
    driver.close().await.unwrap();
}
