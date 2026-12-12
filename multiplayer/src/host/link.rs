//! One authenticated game session, two transports. The dedicated host can
//! terminate WebSockets on a private interface behind a TLS reverse proxy.
use crate::wire::{self, MAX_FRAME, SKIN_BYTES};
use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt};
use serde::{Serialize, de::DeserializeOwned};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    WebSocketStream, accept_hdr_async_with_config,
    tungstenite::{
        Message,
        handshake::server::{Request, Response},
        http,
        protocol::WebSocketConfig,
    },
};

const MAX_HELLO: usize = 2048 + SKIN_BYTES;

pub(super) enum Link {
    Native(quinn::Connection, quinn::SendStream, quinn::RecvStream),
    Web(Box<WebSocketStream<TcpStream>>),
}

fn allowed(origin: &str) -> bool {
    if origin == "https://rustcraft.baileymiller.workers.dev" {
        return true;
    }
    origin.parse::<http::Uri>().is_ok_and(|url| {
        matches!(url.scheme_str(), Some("http" | "https"))
            && url.authority().is_some_and(|a| !a.as_str().contains('@'))
            && url.path() == "/"
            && url.query().is_none()
            && matches!(url.host(), Some("localhost" | "127.0.0.1" | "[::1]"))
    })
}

impl Link {
    pub(super) async fn browser(stream: TcpStream) -> Result<Self> {
        stream.set_nodelay(true)?;
        let config = WebSocketConfig::default()
            .max_frame_size(Some(MAX_HELLO))
            .max_message_size(Some(MAX_HELLO))
            .read_buffer_size(4096)
            .write_buffer_size(0);
        let socket = accept_hdr_async_with_config(
            stream,
            |request: &Request, response: Response| {
                if request
                    .headers()
                    .get("Origin")
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(allowed)
                {
                    Ok(response)
                } else {
                    Err(http::Response::builder()
                        .status(403)
                        .body(Some("Unknown game origin".into()))
                        .unwrap())
                }
            },
            Some(config),
        )
        .await?;
        Ok(Self::Web(Box::new(socket)))
    }

    pub(super) async fn send(&mut self, value: &impl Serialize) -> Result<()> {
        match self {
            Self::Native(_, tx, _) => wire::send(tx, value).await,
            Self::Web(socket) => {
                let bytes = postcard::to_allocvec(value)?;
                ensure!(bytes.len() <= MAX_FRAME, "Frame too large");
                socket.send(Message::Binary(bytes.into())).await?;
                Ok(())
            }
        }
    }
    pub(super) async fn hello(&mut self) -> Result<wire::Hello> {
        self.read(MAX_HELLO).await
    }

    pub(super) async fn read<T: DeserializeOwned>(&mut self, limit: usize) -> Result<T> {
        match self {
            Self::Native(_, _, rx) => wire::receive(rx, limit).await,
            Self::Web(socket) => loop {
                match socket.next().await.context("WebSocket closed")?? {
                    Message::Binary(data) => {
                        ensure!(data.len() <= limit, "Frame too large");
                        let (value, rest) = postcard::take_from_bytes(&data)?;
                        ensure!(rest.is_empty(), "Unexpected trailing frame bytes");
                        return Ok(value);
                    }
                    Message::Ping(_) | Message::Pong(_) => continue,
                    _ => bail!("Expected a binary game packet"),
                }
            },
        }
    }
}

#[test]
fn browser_origins_are_exact() {
    assert!(allowed("http://127.0.0.1:8793"));
    assert!(allowed("http://localhost:8080"));
    assert!(allowed("https://rustcraft.baileymiller.workers.dev"));
    assert!(!allowed("null"));
    assert!(!allowed("http://other@localhost:8765"));
    assert!(!allowed("https://localhost/not-an-origin"));
    assert!(!allowed("https://localhost.example.com"));
    assert!(!allowed(
        "https://rustcraft.baileymiller.workers.dev.example.com"
    ));
}
