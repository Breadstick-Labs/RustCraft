//! Authenticated binary protocol shared by the integration and load tests.
use crate::{Frame, Hello, Request, TIMBER_PROTOCOL, Welcome, web_proof};
use anyhow::{Context, Result};
use ed25519_dalek::{Signer, SigningKey};
use futures_util::{SinkExt, StreamExt};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpStream,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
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
    authenticate_version(socket, key, name, code, TIMBER_PROTOCOL).await
}

pub(crate) async fn authenticate_version<S: AsyncRead + AsyncWrite + Unpin>(
    mut socket: WebSocketStream<S>,
    key: &SigningKey,
    name: &str,
    code: &str,
    protocol: u32,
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
        ticket: vec![],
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
    exchange_version(web, req, TIMBER_PROTOCOL).await
}

pub(crate) async fn exchange_version<S: AsyncRead + AsyncWrite + Unpin>(
    web: &mut WebSocketStream<S>,
    req: Request,
    protocol: u32,
) -> Result<Frame> {
    web.send(Message::Binary(postcard::to_allocvec(&req)?.into()))
        .await?;
    let msg = web.next().await.context("missing frame")??;
    let data = msg.into_data();
    if protocol == TIMBER_PROTOCOL {
        let (frame, rest) = postcard::take_from_bytes(&data)?;
        anyhow::ensure!(rest.is_empty(), "unexpected extension after fish");
        let frame = Frame::with_fish(frame).context("Invalid aquatic world view")?;
        return Ok(frame.with_protocol(protocol));
    }
    let (frame, rest) = postcard::take_from_bytes(&data)?;
    anyhow::ensure!(rest.is_empty(), "unexpected extension for a horse client");
    let frame = Frame::with_horses(frame).context("Invalid world view")?;
    Ok(frame.with_protocol(protocol))
}

#[cfg(test)]
#[allow(dead_code)]
pub(crate) async fn exchange_emerald<S: AsyncRead + AsyncWrite + Unpin>(
    web: &mut WebSocketStream<S>,
    req: Request,
) -> Result<Frame> {
    web.send(Message::Binary(postcard::to_allocvec(&req)?.into()))
        .await?;
    let msg = web.next().await.context("missing frame")??;
    let data = msg.into_data();
    let (frame, rest) = postcard::take_from_bytes(&data)?;
    anyhow::ensure!(
        rest.is_empty(),
        "unexpected extension for an emerald client"
    );
    Frame::with_emeralds(frame).context("Invalid emerald world view")
}
