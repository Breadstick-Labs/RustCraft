//! Native QUIC and browser WebSockets share the same authentication and world.
//! A browser listener uses either WS behind a proxy or WSS with its own key.
use crate::wire::{self, MAX_FRAME, SKIN_BYTES};
use anyhow::{Context, Result, bail, ensure};
use futures_util::{Sink, SinkExt, Stream, StreamExt, stream::SplitSink};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use serde::{Serialize, de::DeserializeOwned};
use std::{net::SocketAddr, path::Path, sync::Arc};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
    sync::mpsc,
};
use tokio_rustls::TlsAcceptor;
use tokio_tungstenite::{
    WebSocketStream, accept_hdr_async_with_config,
    tungstenite::{
        Error as WebError, Message,
        error::ProtocolError,
        handshake::server::{Request, Response},
        http,
        protocol::WebSocketConfig,
    },
};

const MAX_HELLO: usize = 2048 + SKIN_BYTES;

#[derive(Clone)]
pub struct BrowserConfig {
    pub(super) address: SocketAddr,
    tls: Option<TlsAcceptor>,
    extra_origins: Arc<[String]>,
}

impl BrowserConfig {
    pub fn new(address: SocketAddr) -> Self {
        Self {
            address,
            tls: None,
            extra_origins: Arc::default(),
        }
    }

    /// Load a browser-trusted certificate chain and matching private key once,
    /// before binding. The separate self-signed QUIC identity stays private.
    pub fn with_tls(mut self, cert: &Path, key: &Path) -> Result<Self> {
        let chain = CertificateDer::pem_file_iter(cert)
            .context("Opening the browser certificate chain")?
            .collect::<Result<Vec<_>, _>>()
            .context("Reading the browser certificate chain")?;
        ensure!(
            !chain.is_empty(),
            "Expected a PEM browser certificate chain"
        );
        let key = PrivateKeyDer::from_pem_file(key)
            .context("Reading the browser TLS private key (unencrypted PEM)")?;
        #[expect(
            deprecated,
            reason = "Use the same ring provider as the QUIC transport"
        )]
        let provider = rustls::crypto::ring::default_provider();
        let tls = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()?
            .with_no_client_auth()
            .with_single_cert(chain, key)
            .context("Checking the browser certificate and private key")?;
        self.tls = Some(TlsAcceptor::from(Arc::new(tls)));
        Ok(self)
    }

    /// Allow an additional self-hosted game frontend. A WebSocket Origin
    /// identifies the web *page*, independently of the server's WSS hostname.
    pub fn with_origins(mut self, mut origins: Vec<String>) -> Result<Self> {
        for origin in &mut origins {
            let url = origin.trim().trim_end_matches('/');
            let uri = url
                .parse::<http::Uri>()
                .context("Invalid browser game origin")?;
            ensure!(
                uri.scheme_str() == Some("https")
                    && uri.authority().is_some_and(|a| {
                        !a.as_str().contains(['@', '*'])
                            && !a.host().is_empty()
                            && !a.as_str().ends_with(':')
                    })
                    && uri.path() == "/"
                    && uri.query().is_none()
                    && !url.contains('#'),
                "Use an exact HTTPS origin such as https://play.example.org"
            );
            *origin = url.to_ascii_lowercase();
            if let Some(default_port) = origin.strip_suffix(":443") {
                *origin = default_port.to_owned();
            }
        }
        self.extra_origins = origins.into();
        Ok(self)
    }
}

pub(super) trait BrowserStream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> BrowserStream for T {}

pub(super) enum Link {
    Native(quinn::Connection, quinn::SendStream, quinn::RecvStream),
    Web(Box<WebSocketStream<Box<dyn BrowserStream>>>),
}

fn allowed(origin: &str) -> bool {
    if origin == "https://rustcraft.breadsticklabs.com" {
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
    pub(super) async fn browser(stream: TcpStream, browser: BrowserConfig) -> Result<Self> {
        stream.set_nodelay(true)?;
        let stream: Box<dyn BrowserStream> = match browser.tls {
            Some(acceptor) => Box::new(
                acceptor
                    .accept(stream)
                    .await
                    .context("Browser TLS handshake failed")?,
            ),
            None => Box::new(stream),
        };
        let config = WebSocketConfig::default()
            .max_frame_size(Some(MAX_HELLO))
            .max_message_size(Some(MAX_HELLO))
            .read_buffer_size(4096)
            .write_buffer_size(0);
        let socket = accept_hdr_async_with_config(
            stream,
            |request: &Request, response: Response| {
                let mut origins = request.headers().get_all("Origin").iter();
                if origins
                    .next()
                    .and_then(|v| v.to_str().ok())
                    .is_some_and(|v| allowed(v) || browser.extra_origins.iter().any(|o| o == v))
                    && origins.next().is_none()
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
            Self::Web(socket) => web_send(socket.as_mut(), value).await,
        }
    }
    pub(super) async fn hello(&mut self) -> Result<(wire::Hello, bool)> {
        let mut hello: wire::Hello = self.read(MAX_HELLO).await?;
        // Only an exact native match can request compact frames.
        let compact = matches!(self, Self::Native(..)) && hello.protocol == wire::COMPACT_PROTOCOL;
        if compact {
            hello.protocol = wire::PROTOCOL;
        }
        Ok((hello, compact))
    }

    pub(super) async fn read<T: DeserializeOwned>(&mut self, limit: usize) -> Result<T> {
        match self {
            Self::Native(_, _, rx) => wire::receive(rx, limit).await,
            Self::Web(socket) => web_read(socket, limit).await?.context(InputClosed),
        }
    }

    /// One reader per graphical connection, independent of simulation and
    /// writes. A full channel backpressures the transport. Never cancel and
    /// restart a partially decoded length-prefixed QUIC message.
    pub(super) fn split(self) -> (Frames, mpsc::Receiver<Packet>) {
        let (tx, rx) = mpsc::channel(wire::MAX_ACKNOWLEDGED.into());
        let (writer, reader) = match self {
            Self::Native(conn, send, mut recv) => {
                let reader = tokio::spawn(async move {
                    while let Ok(slot) = tx.reserve().await {
                        let request = wire::receive(&mut recv, 1024).await?;
                        slot.send(Packet::new(request));
                    }
                    Ok(())
                });
                (Writer::Native(conn, send), reader)
            }
            Self::Web(socket) => {
                let (send, mut recv) = (*socket).split();
                let reader = tokio::spawn(async move {
                    while let Ok(slot) = tx.reserve().await {
                        let Some(request) = web_read(&mut recv, 1024).await? else {
                            break;
                        };
                        slot.send(Packet::new(request));
                    }
                    Ok(())
                });
                (Writer::Web(send), reader)
            }
        };
        (Frames { writer, reader }, rx)
    }
}

async fn web_send(
    socket: &mut (impl Sink<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin),
    value: &impl Serialize,
) -> Result<()> {
    let bytes = postcard::to_allocvec(value)?;
    ensure!(bytes.len() <= MAX_FRAME, "Frame too large");
    socket.send(Message::Binary(bytes.into())).await?;
    Ok(())
}

async fn web_read<T: DeserializeOwned>(
    socket: &mut (impl Stream<Item = tokio_tungstenite::tungstenite::Result<Message>> + Unpin),
    limit: usize,
) -> Result<Option<T>> {
    loop {
        match socket.next().await.context("WebSocket closed")?? {
            Message::Close(_) => return Ok(None),
            Message::Binary(data) => {
                ensure!(data.len() <= limit, "Frame too large");
                let (value, rest) = postcard::take_from_bytes(&data)?;
                ensure!(rest.is_empty(), "Unexpected trailing frame bytes");
                return Ok(Some(value));
            }
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => bail!("Expected a binary game packet"),
        }
    }
}

#[derive(Debug)]
pub(super) struct InputClosed;

impl std::fmt::Display for InputClosed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Game stream ended")
    }
}

impl std::error::Error for InputClosed {}

pub(super) struct Packet {
    pub request: wire::Request,
    #[cfg(feature = "interaction-trace")]
    pub arrival: u64,
}

impl Packet {
    pub fn new(request: wire::Request) -> Self {
        Self {
            request,
            #[cfg(feature = "interaction-trace")]
            arrival: super::stamp(),
        }
    }
}

enum Writer {
    Native(quinn::Connection, quinn::SendStream),
    Web(SplitSink<WebSocketStream<Box<dyn BrowserStream>>, Message>),
}

pub(super) struct Frames {
    writer: Writer,
    reader: tokio::task::JoinHandle<Result<()>>,
}

impl Drop for Frames {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

impl Frames {
    pub async fn send(&mut self, frame: wire::Frame, compact: bool) -> Result<()> {
        match &mut self.writer {
            Writer::Native(_connection, tx) => wire::send_packet(tx, &frame.scene(), compact).await,
            Writer::Web(tx) => {
                ensure!(!self.reader.is_finished(), InputClosed);
                tx.send(Message::Binary(frame.web_packet()?.into())).await?;
                Ok(())
            }
        }
    }

    // A browser may close while a view is being built. Tungstenite
    // queues the close reply on read. Only a decoded Close (a clean
    // reader exit) may turn a closed stream into a normal departure.
    pub async fn finish(&mut self, result: Result<()>) -> Result<()> {
        let Writer::Web(tx) = &mut self.writer else {
            return result;
        };
        let Err(error) = result else { return Ok(()) };
        if !error.is::<InputClosed>()
            && !matches!(
                error.downcast_ref::<WebError>(),
                Some(WebError::Protocol(ProtocolError::SendAfterClosing))
            )
        {
            return Err(error);
        }
        (&mut self.reader).await??;
        tx.flush().await?;
        Ok(())
    }
}

#[cfg(test)]
#[tokio::test]
async fn browser_close_during_a_view_flushes_the_reply_without_hiding_bad_packets() -> Result<()> {
    use tokio_tungstenite::tungstenite::protocol::Role;
    let trial = async {
        for (message, writing) in [
            (Message::Close(None), false),
            (Message::Close(None), true),
            (Message::Text("bad input".into()), false),
        ] {
            let (local, remote) = tokio::io::duplex(4096);
            let local: Box<dyn BrowserStream> = Box::new(local);
            let server = WebSocketStream::from_raw_socket(local, Role::Server, None).await;
            let mut client = WebSocketStream::from_raw_socket(remote, Role::Client, None).await;
            let (mut frames, mut packets) = Link::Web(Box::new(server)).split();
            let closing = message.is_close();
            client.send(message).await?;
            assert!(packets.recv().await.is_none());
            let error = if writing {
                let Writer::Web(tx) = &mut frames.writer else {
                    unreachable!()
                };
                tx.send(Message::Binary(vec![1].into()))
                    .await
                    .unwrap_err()
                    .into()
            } else {
                anyhow::Error::new(InputClosed)
            };
            let result = frames.finish(Err(error)).await;
            if closing {
                result?;
                assert!(matches!(client.next().await, Some(Ok(Message::Close(_)))));
            } else {
                assert!(
                    result
                        .unwrap_err()
                        .to_string()
                        .contains("binary game packet")
                );
            }
        }
        anyhow::Ok(())
    };
    tokio::time::timeout(std::time::Duration::from_secs(3), trial).await?
}

#[test]
fn browser_origins_are_exact() {
    assert!(allowed("http://127.0.0.1:8793"));
    assert!(allowed("http://localhost:8080"));
    assert!(allowed("https://rustcraft.breadsticklabs.com"));
    assert!(!allowed("null"));
    assert!(!allowed("http://other@localhost:8765"));
    assert!(!allowed("https://localhost/not-an-origin"));
    assert!(!allowed("https://localhost.example.com"));
    assert!(allowed("https://[::1]:8793"));
    for origin in [
        "https://rustcraft.breadsticklabs.com.example.com",
        "https://play.rustcraft.breadsticklabs.com",
        "http://rustcraft.breadsticklabs.com",
        "wss://rustcraft.breadsticklabs.com",
        "https://rustcraft.breadsticklabs.com:8443",
        "https://rustcraft.breadsticklabs.com/play/",
        "https://rustcraft.breadsticklabs.com@localhost",
        "https://other.example.org",
    ] {
        assert!(!allowed(origin), "{origin}");
    }
    for forbidden in [
        "http://play.example.org",
        "https://*.example.org",
        "https://user@play.example.org",
        "https://play.example.org/game",
        "https://play.example.org?query",
        "https://play.example.org#fragment",
        "null",
    ] {
        let browser = BrowserConfig::new("127.0.0.1:0".parse().unwrap());
        assert!(
            browser.with_origins(vec![forbidden.into()]).is_err(),
            "{forbidden}"
        );
    }
}
