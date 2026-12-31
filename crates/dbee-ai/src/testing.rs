//! A fake provider on this computer.

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
};

use crate::Client;

/// What the provider answers to one request.
pub(crate) struct Answer {
    pub(crate) status: String,
    /// Headers, each with its line break.
    pub(crate) extra: String,
    pub(crate) body: String,
}

impl Answer {
    /// A stream with `events` as its data.
    pub(crate) fn stream(events: &[serde_json::Value]) -> Self {
        Self {
            status: "200 OK".into(),
            extra: "content-type: text/event-stream\r\n".into(),
            body: events
                .iter()
                .map(|event| format!("data: {event}\n\n"))
                .collect(),
        }
    }
}

/// Gives each of `answers` to one request, in order, and returns the requests
/// as they were received.
pub(crate) async fn serve(answers: Vec<Answer>) -> (Client, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = Client::with_base(format!("http://{}", listener.local_addr().unwrap()));
    let received = tokio::spawn(async move {
        let mut requests = Vec::new();
        for answer in answers {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            while !request.ends_with(b"\r\n\r\n") {
                request.push(stream.read_u8().await.unwrap());
            }
            let head = String::from_utf8(request.clone()).unwrap().to_lowercase();
            let length = head
                .lines()
                .find_map(|line| line.strip_prefix("content-length: "))
                .map_or(0, |length| length.parse().unwrap());
            let mut body = vec![0; length];
            stream.read_exact(&mut body).await.unwrap();
            request.extend(body);
            requests.push(String::from_utf8(request).unwrap());
            let head = format!(
                "HTTP/1.1 {}\r\ncontent-length: {}\r\nconnection: close\r\n{}\r\n",
                answer.status,
                answer.body.len(),
                answer.extra,
            );
            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(answer.body.as_bytes()).await.unwrap();
        }
        requests
    });
    (client.unwrap(), received)
}
