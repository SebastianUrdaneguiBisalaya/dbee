//! Against the real Docker: `cargo test -p dbee-docker -- --ignored`, with the
//! images of the presets already downloaded.

use std::time::Duration;

use dbee_core::{ConnectionParams, Driver, ExecutionContext, Result};
use dbee_docker::{Docker, Engine, wait_until_ready};
use dbee_mysql::MysqlConnector;
use dbee_postgres::PostgresConnector;
use dbee_redis::RedisConnector;
use secrecy::SecretString;

// Characters that a shell or a configuration file could take as their own.
const PASSWORD: &str = r#"p a"s'$s\ #;`x"#;
// Without what the MySQL image cannot take.
const MYSQL_PASSWORD: &str = "p a s$s #;`x";

fn password_of(engine: Engine) -> SecretString {
    match engine {
        Engine::Mysql => MYSQL_PASSWORD,
        _ => PASSWORD,
    }
    .into()
}

async fn ping(engine: Engine, params: ConnectionParams) -> Result<()> {
    let password = password_of(engine);
    let context = ExecutionContext::default();
    match params {
        ConnectionParams::Postgres { .. } => {
            let connector = PostgresConnector::new(&params, Some(&password), true)?;
            connector.connect(&context).await?.ping(&context).await
        }
        ConnectionParams::Mysql { .. } => {
            let connector = MysqlConnector::new(&params, Some(&password), true)?;
            connector.connect(&context).await?.ping(&context).await
        }
        _ => {
            let connector = RedisConnector::new(&params, Some(&password), true)?;
            connector.connect(&context).await?.ping(&context).await
        }
    }
}

async fn lives(engine: Engine, keep_data: bool) {
    let docker = Docker::find(None).unwrap();
    let context = ExecutionContext::with_timeout(Some(Duration::from_secs(180)));
    assert!(
        docker.has_image(engine, &context).await.unwrap(),
        "run: docker pull {}",
        engine.image()
    );
    let created = docker
        .create(engine, &password_of(engine), keep_data, &context)
        .await
        .unwrap();
    // Gathered so that the container is removed even if a step fails.
    let outcome = async {
        let ready = || ping(engine, engine.params(created.port));
        wait_until_ready(ready, &context).await?;
        docker.stop(&created.container, &context).await?;
        let stopped = docker.containers(&context).await?;
        docker.start(&created.container, &context).await?;
        wait_until_ready(ready, &context).await?;
        Ok::<_, dbee_core::Error>(stopped)
    }
    .await;
    let removed = docker
        .remove(&created.container, true, true, &context)
        .await;
    if removed.is_err() {
        docker.discard(&created).await;
    }
    let stopped = outcome.unwrap();
    removed.unwrap();
    assert!(
        stopped
            .iter()
            .any(|found| found.name == created.container && !found.running)
    );
    let left = docker.containers(&context).await.unwrap();
    assert!(left.iter().all(|found| found.name != created.container));
}

#[tokio::test]
#[ignore = "needs Docker"]
async fn postgres() {
    lives(Engine::Postgres, true).await;
}

#[tokio::test]
#[ignore = "needs Docker"]
async fn mysql() {
    lives(Engine::Mysql, true).await;
}

#[tokio::test]
#[ignore = "needs Docker"]
async fn redis() {
    lives(Engine::Redis, true).await;
}

#[tokio::test]
#[ignore = "needs Docker"]
async fn redis_that_throws_its_data_away() {
    lives(Engine::Redis, false).await;
}
