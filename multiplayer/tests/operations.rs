use anyhow::Result;
use rustcraft_net::{
    Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use tempfile::tempdir;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn chat_grants_disconnect_and_permissions_survive_restart() -> Result<()> {
    let root = tempdir()?;
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Operators".into(),
        seed: "Public square".into(),
        folder: root.path().join("world"),
        import: None,
        capacity: 4,
        code: String::new(),
        lan: false,
    };
    let host = RunningHost::start(cfg.clone()).await?;
    let scout = root.path().join("scout");
    let miner = root.path().join("miner");
    let target = || Target::direct(host.address, String::new());
    let (mut a, _) = Client::connect(target(), "Miner", &miner).await?;
    let (mut b, _) = Client::connect(target(), "Scout", &scout).await?;
    let move_input = Input::default();
    a.exchange_chat(move_input, Some("Found a cave".into()))
        .await?;
    let frame = b.exchange(move_input).await?;
    assert!(frame.chat.iter().any(|s| s == "<Miner> Found a cave"));
    let denied = b
        .exchange_chat(move_input, Some("/give Scout 264 3".into()))
        .await?;
    assert!(
        denied
            .chat
            .iter()
            .any(|s| s.contains("permission required"))
    );
    host.console("op Miner").await?;
    a.exchange_chat(move_input, Some("/give Scout 264 3".into()))
        .await?;
    let pack = b.exchange(move_input).await?.explorer.pack.items;
    assert!(
        pack.belt
            .iter()
            .flatten()
            .any(|s| s.id == 264 && s.count == 3)
    );
    let (mut namesake, _) =
        Client::connect(target(), "Miner", &root.path().join("namesake")).await?;
    assert!(host.console("op Miner").await.is_err());
    assert!(
        namesake
            .exchange_chat(move_input, Some("/stop".into()))
            .await?
            .chat
            .iter()
            .any(|line| line.contains("permission required"))
    );
    host.console("kick Scout").await?;
    let (replacement, _) = Client::connect(target(), "Scout", &scout).await?;
    drop(b);
    b = replacement;
    assert!(b.exchange(move_input).await.is_ok());
    host.console("ban Scout").await?;
    assert!(b.exchange(move_input).await.is_err());
    drop(b);
    drop(a);
    host.shutdown().await?;
    let host = RunningHost::start(cfg).await?;
    let t = Target::direct(host.address, String::new());
    assert!(Client::connect(t, "Changed name", &scout).await.is_err());
    let key = rustcraft_net::identity::player_key(&scout)?.verifying_key();
    host.console(&format!("pardon {}", hex::encode(key.to_bytes())))
        .await?;
    let (mut b, _) =
        Client::connect(Target::direct(host.address, String::new()), "Scout", &scout).await?;
    assert!(
        b.exchange(move_input)
            .await?
            .explorer
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .any(|s| s.id == 264 && s.count == 3)
    );
    drop(b);
    host.shutdown().await
}
