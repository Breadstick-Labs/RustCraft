//! Exercise browser and native transports against one real authority.
use anyhow::{Context, Result};
use ed25519_dalek::{Signer, SigningKey};
use futures_util::{SinkExt, StreamExt};
use rustcraft_net::{
    Frame, Hello, Input, PROTOCOL, Request, Welcome,
    client::{Client, Target},
    host::{Config, RunningHost},
    web_proof,
};
use tokio::net::TcpStream;
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

type Browser = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn join(url: &str, key: &SigningKey, code: &str) -> Result<(Browser, Welcome)> {
    let mut request = url.into_client_request()?;
    request.headers_mut().insert(
        "Origin",
        "https://rustcraft.baileymiller.workers.dev".parse()?,
    );
    let (mut socket, _) = connect_async(request).await?;
    let nonce = socket
        .next()
        .await
        .context("missing challenge")??
        .into_data();
    let hello = Hello {
        protocol: PROTOCOL,
        name: "Browser".into(),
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

async fn frame(web: &mut Browser, text: &str) -> Result<Frame> {
    let req = Request {
        input: Input::default(),
        chat: Some(text.into()),
    };
    web.send(Message::Binary(postcard::to_allocvec(&req)?.into()))
        .await?;
    let msg = web.next().await.context("missing frame")??;
    Ok(postcard::from_bytes(&msg.into_data())?)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_world_shares_invites_chat_permissions_and_players() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Bridge".into(),
        seed: "64".into(),
        folder: dir.path().join("save"),
        import: None,
        capacity: 2,
        code: "private-demo".into(),
        lan: false,
    };
    let host = RunningHost::start_with_web(
        cfg,
        Default::default(),
        true,
        Default::default(),
        Some("127.0.0.1:0".parse()?),
    )
    .await?;
    let url = format!("ws://{}", host.web_address.unwrap());
    assert!(connect_async(&url).await.is_err());
    let key = SigningKey::from_bytes(&[4; 32]);
    assert!(matches!(
        join(&url, &key, "").await?.1,
        Welcome::Rejected(_)
    ));
    let (mut native, arrival) = Client::connect(
        Target::direct(host.address, "private-demo".into()),
        "Desktop",
        &dir.path().join("user"),
    )
    .await?;
    let (mut web, welcome) = join(&url, &key, "private-demo").await?;
    let Welcome::Ready(spawn) = welcome else {
        panic!("web client rejected")
    };
    assert_eq!(spawn.seed, arrival.seed);
    let browser = frame(&mut web, "hello from the browser").await?;
    assert_eq!(browser.peers[0].name, "Desktop");
    let desktop = native
        .exchange_chat(Input::default(), Some("hello from desktop".into()))
        .await?;
    assert_eq!(desktop.peers[0].name, "Browser");
    assert!(
        desktop
            .chat
            .iter()
            .any(|line| line.contains("hello from the browser"))
    );
    let chat = frame(&mut web, "/stop").await?.chat;
    assert!(chat.iter().any(|line| line.contains("hello from desktop")));
    assert!(chat.iter().any(|line| line.contains("permission required")));
    host.console("kick Browser").await?;
    let (mut replacement, welcome) = join(&url, &key, "private-demo").await?;
    assert!(matches!(welcome, Welcome::Ready(_)));
    assert!(frame(&mut web, "old session").await.is_err());
    assert_eq!(frame(&mut replacement, "new session").await?.peers.len(), 1);
    host.shutdown().await
}
