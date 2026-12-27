//! Authenticated binary protocol shared by the integration and load tests.
use crate::{Frame, Hello, PROTOCOL, Request, Welcome, web_proof};
use anyhow::{Context, Result};
use ed25519_dalek::{Signer, SigningKey};
use futures_util::{SinkExt, StreamExt};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Bytes, Message, client::IntoClientRequest},
};

pub(crate) type Browser = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub(crate) async fn join(
    url: &str,
    key: &SigningKey,
    name: &str,
    code: &str,
) -> Result<(Browser, Welcome)> {
    let mut request = url.into_client_request()?;
    request
        .headers_mut()
        .insert("Origin", "https://rustcraft.breadsticklabs.com".parse()?);
    let (socket, _) = connect_async(request).await?;
    authenticate(socket, key, name, code).await
}

pub(crate) async fn authenticate<S: AsyncRead + AsyncWrite + Unpin>(
    socket: WebSocketStream<S>,
    key: &SigningKey,
    name: &str,
    code: &str,
) -> Result<(WebSocketStream<S>, Welcome)> {
    authenticate_version(socket, key, name, code, PROTOCOL).await
}

pub(crate) async fn authenticate_version<S: AsyncRead + AsyncWrite + Unpin>(
    socket: WebSocketStream<S>,
    key: &SigningKey,
    name: &str,
    code: &str,
    protocol: u32,
) -> Result<(WebSocketStream<S>, Welcome)> {
    authenticate_registry(
        socket,
        key,
        name,
        code,
        protocol,
        rustcraft_survival::wire_fingerprint().to_vec(),
    )
    .await
}

pub(crate) async fn authenticate_registry<S: AsyncRead + AsyncWrite + Unpin>(
    mut socket: WebSocketStream<S>,
    key: &SigningKey,
    name: &str,
    code: &str,
    protocol: u32,
    registry: Vec<u8>,
) -> Result<(WebSocketStream<S>, Welcome)> {
    let nonce = socket
        .next()
        .await
        .context("missing challenge")??
        .into_data();
    let hello = Hello {
        protocol,
        name: name.into(),
        key: key.verifying_key().to_bytes(),
        signature: key
            .sign(&web_proof(nonce.as_ref().try_into()?))
            .to_bytes()
            .to_vec(),
        registry,
        code: code.into(),
        skin: vec![],
    };
    socket
        .send(Message::Binary(postcard::to_allocvec(&hello)?.into()))
        .await?;
    let welcome = socket
        .next()
        .await
        .context("missing admission")??
        .into_data();
    Ok((socket, postcard::from_bytes(&welcome)?))
}

pub(crate) async fn exchange<S: AsyncRead + AsyncWrite + Unpin>(
    web: &mut WebSocketStream<S>,
    req: Request,
) -> Result<Frame> {
    Frame::from_web_packet(&exchange_packet(web, req).await?)
}

pub(crate) async fn exchange_packet<S: AsyncRead + AsyncWrite + Unpin>(
    web: &mut WebSocketStream<S>,
    req: Request,
) -> Result<Bytes> {
    web.send(Message::Binary(postcard::to_allocvec(&req)?.into()))
        .await?;
    let Message::Binary(data) = web.next().await.context("missing frame")?? else {
        anyhow::bail!("expected a binary game frame")
    };
    Ok(data)
}
