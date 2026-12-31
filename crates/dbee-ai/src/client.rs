//! Requests to the providers.

use std::sync::Arc;

use dbee_core::{AiProvider, Error, ExecutionContext, Result};
use reqwest::{
    RequestBuilder, Response, StatusCode,
    header::{AUTHORIZATION, HeaderValue},
    redirect::Policy,
};
use rustls::{ClientConfig, crypto::ring};
use rustls_platform_verifier::BuilderVerifierExt;
use secrecy::{ExposeSecret, SecretString};

use crate::{AiModel, models};

const ANTHROPIC_VERSION: &str = "2026-10-21";

// The longest list, of a provider with hundreds of models, is far smaller.
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

/// Talks to the providers over HTTPS.
pub struct Client {
    http: reqwest::Client,
    // Replaces the address of every provider in tests.
    base: Option<String>,
}

impl Client {
    /// Prepares the client without connecting.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Connection`] if the certificates of the system cannot
    /// be used.
    pub fn new() -> Result<Self> {
        Self::build(None)
    }

    #[cfg(test)]
    pub(crate) fn with_base(base: String) -> Result<Self> {
        Self::build(Some(base))
    }

    fn build(base: Option<String>) -> Result<Self> {
        let setup = |message: String| Error::Connection {
            message: format!("TLS setup failed: {message}"),
        };
        // The same choice as the database drivers.
        #[allow(deprecated)]
        let provider = Arc::new(ring::default_provider());
        let tls = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .and_then(|builder| builder.with_platform_verifier())
            .map_err(|error| setup(error.to_string()))?
            .with_no_client_auth();
        let http = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            // Another address must never receive the key.
            .redirect(Policy::none())
            .https_only(base.is_none())
            .build()
            .map_err(|error| setup(error.to_string()))?;
        Ok(Self { http, base })
    }

    /// The models `key` can chat with, the recommended ones first. It also
    /// tells whether the key works.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidInput`] for a key that cannot be sent,
    /// [`Error::AiKeyRejected`], [`Error::AiLimited`], [`Error::AiUnreachable`]
    /// or [`Error::AiFailed`]. None of them holds the key.
    pub async fn models(
        &self,
        provider: AiProvider,
        key: &SecretString,
        context: &ExecutionContext,
    ) -> Result<Vec<AiModel>> {
        let path = match provider {
            // The most a page can hold.
            AiProvider::Anthropic => "/models?limit=1000",
            _ => "/models",
        };
        let request = self.http.get(self.url(provider, path));
        context
            .run(async {
                let response = send(provider, request, key).await?;
                models::read(provider, &body(response).await?)
            })
            .await
    }

    fn url(&self, provider: AiProvider, path: &str) -> String {
        let base = self.base.as_deref().unwrap_or(match provider {
            AiProvider::Openai => "https://api.openai.com/v1",
            AiProvider::Groq => "https://api.groq.com/openai/v1",
            AiProvider::Anthropic => "https://api.anthropic.com/v1",
            AiProvider::Gemini => "https://generativelanguage.googleapis.com/v1beta/openai",
        });
        format!("{base}{path}")
    }
}

async fn send(
    provider: AiProvider,
    request: RequestBuilder,
    key: &SecretString,
) -> Result<Response> {
    let mut authorization = HeaderValue::from_str(&format!("Bearer {}", key.expose_secret()))
        .map_err(|_| Error::InvalidInput {
            message: "the API key has characters that cannot be sent".into(),
        })?;
    // Kept out of any debug output.
    authorization.set_sensitive(true);
    let mut request = request.header(AUTHORIZATION, authorization);
    if provider == AiProvider::Anthropic {
        request = request.header("anthropic-version", ANTHROPIC_VERSION);
    }
    let response = request.send().await.map_err(|_| Error::AiUnreachable)?;
    match failure(provider, response.status()) {
        Some(error) => Err(error),
        None => Ok(response),
    }
}

// What the provider says is left out: it can quote part of the key.
fn failure(provider: AiProvider, status: StatusCode) -> Option<Error> {
    match status {
        _ if status.is_success() => None,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Some(Error::AiKeyRejected),
        // How Gemini answers to a key that does not exist.
        StatusCode::BAD_REQUEST if provider == AiProvider::Gemini => Some(Error::AiKeyRejected),
        StatusCode::PAYMENT_REQUIRED | StatusCode::TOO_MANY_REQUESTS => Some(Error::AiLimited),
        _ => Some(Error::AiFailed {
            status: Some(status.as_u16()),
        }),
    }
}

async fn body(mut response: Response) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Error::AiUnreachable)? {
        if bytes.len() + chunk.len() > MAX_RESPONSE_BYTES {
            return Err(Error::AiFailed { status: None });
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use dbee_core::{AiProvider, Error, ExecutionContext, Result};
    use secrecy::SecretString;
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
        task::JoinHandle,
    };

    use super::Client;
    use crate::AiModel;

    // Answers one request and returns it as it was received.
    async fn server(status: &str, extra: &str, body: &str) -> (Client, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let client = Client::with_base(format!("http://{}", listener.local_addr().unwrap()));
        let answer = format!(
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n{extra}\r\n{body}",
            body.len()
        );
        let received = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(stream.read_u8().await.unwrap());
            }
            stream.write_all(answer.as_bytes()).await.unwrap();
            String::from_utf8(request).unwrap().to_ascii_lowercase()
        });
        (client.unwrap(), received)
    }

    async fn list(client: &Client, provider: AiProvider) -> Result<Vec<AiModel>> {
        let key = SecretString::from("sk-secret");
        let context = ExecutionContext::with_timeout(Some(Duration::from_secs(5)));
        client.models(provider, &key, &context).await
    }

    #[tokio::test]
    async fn each_adapter_identifies_itself() {
        let empty = r#"{"data":[]}"#;
        for provider in [AiProvider::Openai, AiProvider::Groq, AiProvider::Gemini] {
            let (client, received) = server("200 OK", "", empty).await;
            assert_eq!(list(&client, provider).await, Ok(vec![]));
            let request = received.await.unwrap();
            assert!(request.starts_with("get /models http"), "{request}");
            assert!(request.contains("authorization: bearer sk-secret\r\n"));
            assert!(!request.contains("anthropic-version"));
        }
        let (client, received) = server("200 OK", "", empty).await;
        list(&client, AiProvider::Anthropic).await.unwrap();
        let request = received.await.unwrap();
        assert!(request.starts_with("get /models?limit=1000 http"));
        assert!(request.contains("authorization: bearer sk-secret\r\n"));
        assert!(request.contains("anthropic-version: 2026-10-21\r\n"));
    }

    #[tokio::test]
    async fn failures_are_told_apart_without_the_key() {
        let quoted = r#"{"error":{"message":"Incorrect API key provided: sk-secret"}}"#;
        let cases = [
            ("401 Unauthorized", Error::AiKeyRejected),
            ("403 Forbidden", Error::AiKeyRejected),
            ("402 Payment Required", Error::AiLimited),
            ("429 Too Many Requests", Error::AiLimited),
            ("400 Bad Request", Error::AiFailed { status: Some(400) }),
            ("529 Overloaded", Error::AiFailed { status: Some(529) }),
        ];
        for (status, expected) in cases {
            let (client, _) = server(status, "", quoted).await;
            let error = list(&client, AiProvider::Openai).await.unwrap_err();
            assert!(!format!("{error} {error:?}").contains("sk-"), "{status}");
            assert_eq!(error, expected, "{status}");
        }
        let (client, _) = server("400 Bad Request", "", quoted).await;
        let outcome = list(&client, AiProvider::Gemini).await;
        assert_eq!(outcome, Err(Error::AiKeyRejected));
        let (client, _) = server("200 OK", "", "<html>").await;
        let outcome = list(&client, AiProvider::Groq).await;
        assert_eq!(outcome, Err(Error::AiFailed { status: None }));
        let client = Client::with_base("http://127.0.0.1:1".into()).unwrap();
        let outcome = list(&client, AiProvider::Openai).await;
        assert_eq!(outcome, Err(Error::AiUnreachable));
    }

    #[tokio::test]
    async fn the_key_never_follows_a_redirect() {
        let (other, received) = server("200 OK", "", r#"{"data":[]}"#).await;
        let location = format!("location: {}/models\r\n", other.base.unwrap());
        let (client, _) = server("302 Found", &location, "").await;
        let outcome = list(&client, AiProvider::Openai).await;
        assert_eq!(outcome, Err(Error::AiFailed { status: Some(302) }));
        assert!(!received.is_finished());
        received.abort();
    }

    #[tokio::test]
    async fn a_key_that_cannot_be_sent_is_refused() {
        let client = Client::new().unwrap();
        let key = SecretString::from("sk-secret\r\nx: y");
        let context = ExecutionContext::default();
        let error = client.models(AiProvider::Openai, &key, &context).await;
        assert!(matches!(&error, Err(Error::InvalidInput { message }) if !message.contains("sk-")));
    }
}
