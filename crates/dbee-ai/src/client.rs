//! Requests to the providers.

use std::{sync::Arc, time::Duration};

use dbee_core::{AiProvider, Error, ExecutionContext, Result, Usage};
use reqwest::{
    RequestBuilder, Response, StatusCode,
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderMap, HeaderValue, RETRY_AFTER},
    redirect::Policy,
};
use rustls::{ClientConfig, crypto::ring};
use rustls_platform_verifier::BuilderVerifierExt;
use secrecy::{ExposeSecret, SecretString};

use crate::{
    AiModel, models,
    sse::Events,
    wire::{self, Reply, Request},
};

const ANTHROPIC_VERSION: &str = "2026-10-21";

// The longest list, of a provider with hundreds of models, is far smaller.
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

// Where Groq puts a call of the model that it could not read.
const BAD_CALL: &str = "failed_generation";

// The same for an answer, where each word comes with an event around it.
const MAX_REPLY_BYTES: usize = 64 * 1024 * 1024;

/// Why there is no reply, and whether the same request can work later.
#[derive(Debug)]
pub(crate) struct Refusal {
    pub(crate) error: Error,
    pub(crate) retry: Retry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Retry {
    Never,
    /// At once: the model wrote a call that its provider could not read, which
    /// another try usually solves.
    Now,
    /// After this time, if the provider told it.
    Later(Option<Duration>),
}

impl From<Error> for Refusal {
    fn from(error: Error) -> Self {
        Self {
            error,
            retry: Retry::Never,
        }
    }
}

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
                let response = send(provider, request, key).await.map_err(|refusal| {
                    let error = refusal.error;
                    // There is nothing else in this request to be wrong.
                    let refused = provider == AiProvider::Gemini
                        && matches!(error, Error::AiFailed { status: Some(400) });
                    if refused { Error::AiKeyRejected } else { error }
                })?;
                models::read(provider, &body(response).await?)
            })
            .await
    }

    /// The next reply of a model, telling `on_text` its text as it arrives and
    /// leaving in `usage` the tokens that are known, also if it fails.
    pub(crate) async fn reply(
        &self,
        provider: AiProvider,
        key: &SecretString,
        request: &Request<'_>,
        context: &ExecutionContext,
        on_text: &mut (dyn FnMut(&str) -> Result<()> + Send),
        usage: &mut Usage,
    ) -> std::result::Result<Reply, Refusal> {
        *usage = Usage::UNKNOWN;
        let mut retry = Retry::Never;
        let (path, body, mut reader) = wire::encode(provider, request);
        let request = self
            .http
            .post(self.url(provider, path))
            .header(CONTENT_TYPE, "application/json")
            .body(body.to_string());
        context
            .run(async {
                let mut response = send(provider, request, key).await.map_err(|refusal| {
                    // What a provider rejects is free, but it can go on with
                    // what it received before the connection was lost.
                    if refusal.error != Error::AiUnreachable && refusal.retry != Retry::Now {
                        *usage = Usage::NONE;
                    }
                    retry = refusal.retry;
                    refusal.error
                })?;
                let mut events = Events::default();
                let mut received = 0;
                while let Some(chunk) = response.chunk().await.map_err(|_| Error::AiUnreachable)? {
                    received += chunk.len();
                    if received > MAX_REPLY_BYTES {
                        return Err(Error::AiFailed { status: None });
                    }
                    for data in events.push(&chunk)? {
                        // How the OpenAI-compatible ones say goodbye.
                        if data == b"[DONE]" {
                            continue;
                        }
                        let event: serde_json::Value = serde_json::from_slice(&data)
                            .map_err(|_| Error::AiFailed { status: None })?;
                        if !event["error"][BAD_CALL].is_null() {
                            retry = Retry::Now;
                        }
                        let read = reader.read(&event, on_text);
                        *usage = reader.usage().unwrap_or(*usage);
                        read?;
                    }
                }
                reader.finish()
            })
            .await
            .map_err(|error| Refusal { error, retry })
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
) -> std::result::Result<Response, Refusal> {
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
    let status = response.status();
    let Some(error) = failure(status) else {
        return Ok(response);
    };
    // Gemini does not tell a wrong key from a wrong request by the status.
    if provider == AiProvider::Gemini && status == StatusCode::BAD_REQUEST {
        let said = body(response).await?;
        if String::from_utf8_lossy(&said).contains("API key") {
            return Err(Error::AiKeyRejected.into());
        }
        return Err(error.into());
    }
    let retry = match status.as_u16() {
        // Too many requests or tokens in a minute, or too much work.
        429 | 503 | 529 => {
            let told = seconds(response.headers());
            let said = body(response).await.unwrap_or_default();
            retry(told, &String::from_utf8_lossy(&said))
        }
        400 if provider == AiProvider::Groq => {
            let said = body(response).await.unwrap_or_default();
            if String::from_utf8_lossy(&said).contains(BAD_CALL) {
                Retry::Now
            } else {
                Retry::Never
            }
        }
        _ => Retry::Never,
    };
    Err(Refusal { error, retry })
}

fn seconds(headers: &HeaderMap) -> Option<f64> {
    headers.get(RETRY_AFTER)?.to_str().ok()?.trim().parse().ok()
}

// Only these marks are read from what the provider says.
fn retry(told: Option<f64>, said: &str) -> Retry {
    // No credit, and the daily limit of Gemini: a minute changes nothing.
    if said.contains("insufficient_quota") || said.contains("PerDay") {
        return Retry::Never;
    }
    // Gemini tells the time in the body, such as `"retryDelay": "12s"`.
    let written = || {
        let (_, rest) = said.split_once("\"retryDelay\"")?;
        let rest = rest.trim_start_matches(|character: char| !character.is_ascii_digit());
        let end = rest.find(|character: char| !character.is_ascii_digit() && character != '.')?;
        rest[..end].parse().ok()
    };
    let wait = told.or_else(written);
    Retry::Later(wait.and_then(|wait| Duration::try_from_secs_f64(wait).ok()))
}

// What the provider says is left out: it can quote part of the key.
fn failure(status: StatusCode) -> Option<Error> {
    match status {
        _ if status.is_success() => None,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Some(Error::AiKeyRejected),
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
    use tokio::task::JoinHandle;

    use super::{Client, Retry, retry};
    use crate::{
        AiModel,
        testing::{Answer, serve},
    };

    async fn server(status: &str, extra: &str, body: &str) -> (Client, JoinHandle<Vec<String>>) {
        serve(vec![Answer {
            status: status.into(),
            extra: extra.into(),
            body: body.into(),
        }])
        .await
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
            let request = received.await.unwrap()[0].to_ascii_lowercase();
            assert!(request.starts_with("get /models http"), "{request}");
            assert!(request.contains("authorization: bearer sk-secret\r\n"));
            assert!(!request.contains("anthropic-version"));
        }
        let (client, received) = server("200 OK", "", empty).await;
        list(&client, AiProvider::Anthropic).await.unwrap();
        let request = received.await.unwrap()[0].to_ascii_lowercase();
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

    #[test]
    fn only_limits_that_pass_soon_are_retried() {
        let after = |seconds| Retry::Later(Some(Duration::from_secs(seconds)));
        let gemini = r#"[{"error":{"details":[{"retryDelay": "12s"}]}}]"#;
        for (told, said, expected) in [
            (Some(7.0), "", after(7)),
            (None, gemini, after(12)),
            (None, "{}", Retry::Later(None)),
            (Some(-1.0), "", Retry::Later(None)),
            (None, r#"{"retryDelay":"#, Retry::Later(None)),
            (Some(1.0), r#"{"code":"insufficient_quota"}"#, Retry::Never),
            (
                None,
                r#"{"quotaId":"RequestsPerDay","retryDelay":"9s"}"#,
                Retry::Never,
            ),
        ] {
            assert_eq!(retry(told, said), expected, "{told:?} {said}");
        }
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
