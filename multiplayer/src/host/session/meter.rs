//! Diagnostic read-ahead control. Timestamp complete decoded inputs independently
//! of simulation. Each reply still gates the next input's admission to the realm.
use super::{Link, wire};
use crate::host::{link::BrowserStream, stamp};
use anyhow::{Context, Result, ensure};
use futures_util::{SinkExt, StreamExt, stream::SplitSink};
use tokio::sync::mpsc;
use tokio_tungstenite::{WebSocketStream, tungstenite::Message};

type Socket = WebSocketStream<Box<dyn BrowserStream>>;
enum Writer {
    Native(quinn::Connection, quinn::SendStream),
    Web(SplitSink<Socket, Message>),
}
pub(super) struct Meter {
    writer: Writer,
    packets: mpsc::Receiver<(u64, wire::Request)>,
    reader: tokio::task::JoinHandle<Result<()>>,
}
impl Drop for Meter {
    fn drop(&mut self) {
        self.reader.abort();
    }
}

impl Meter {
    pub(super) fn start(link: Link) -> Self {
        let (tx, packets) = mpsc::channel(8);
        let (writer, reader) = match link {
            Link::Native(conn, send, mut recv) => {
                let reader = tokio::spawn(async move {
                    loop {
                        let packet = wire::receive(&mut recv, 1024).await?;
                        if tx.send((stamp(), packet)).await.is_err() {
                            return Ok(());
                        }
                    }
                });
                (Writer::Native(conn, send), reader)
            }
            Link::Web(socket) => {
                let (send, mut recv) = (*socket).split();
                let reader = tokio::spawn(async move {
                    while let Some(msg) = recv.next().await {
                        match msg? {
                            Message::Binary(bytes) => {
                                ensure!(bytes.len() <= 1024, "Frame too large");
                                let (packet, rest) = postcard::take_from_bytes(&bytes)?;
                                ensure!(rest.is_empty(), "Unexpected trailing frame bytes");
                                if tx.send((stamp(), packet)).await.is_err() {
                                    break;
                                }
                            }
                            Message::Ping(_) | Message::Pong(_) => continue,
                            _ => break,
                        }
                    }
                    Ok(())
                });
                (Writer::Web(send), reader)
            }
        };
        Self {
            writer,
            reader,
            packets,
        }
    }
    pub(super) async fn request(&mut self) -> Result<(u64, wire::Request)> {
        self.packets.recv().await.context("Diagnostic stream ended")
    }
    pub(super) async fn reply(&mut self, frame: wire::Frame, compact: bool) -> Result<()> {
        let scene = frame.scene();
        match &mut self.writer {
            Writer::Native(_connection, tx) => wire::send_packet(tx, &scene, compact).await,
            Writer::Web(tx) => {
                let bytes = postcard::to_allocvec(&scene)?;
                ensure!(bytes.len() <= wire::MAX_FRAME, "Frame too large");
                tx.send(Message::Binary(bytes.into())).await?;
                Ok(())
            }
        }
    }
}
