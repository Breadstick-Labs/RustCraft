use anyhow::Result;
use rustcraft_net::{
    Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::life::Command;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dedicated_server_owns_draw_time_and_keeps_arrow_cost_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let identity = dir.path().join("archer");
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Range".into(),
        seed: "Birch".into(),
        folder: dir.path().join("world"),
        import: None,
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    let server = RunningHost::start(config.clone()).await?;
    let (mut client, _) = Client::connect(
        Target::direct(server.address, String::new()),
        "Archer",
        &identity,
    )
    .await?;
    server.console("give Archer 261 1").await?;
    server.console("give Archer 262 2").await?;
    let pack = client.exchange(Input::default()).await?.explorer.pack.items;
    let slot = pack
        .belt
        .iter()
        .position(|entry| entry.is_some_and(|s| s.id == 261))
        .unwrap() as u8;
    let aiming = Input {
        slot,
        pitch: 1.2,
        ..Default::default()
    };
    let pressed = client
        .exchange(Input {
            command: Some(Command::Use),
            ..aiming
        })
        .await?
        .tick;
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(45)).await;
        if client.exchange(aiming).await?.tick >= pressed + 22 {
            break;
        }
    }
    client
        .exchange(Input {
            command: Some(Command::ReleaseWeapon),
            ..aiming
        })
        .await?;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(4);
    loop {
        let pack = client.exchange(aiming).await?.explorer.pack.items;
        if pack.belt[slot as usize].unwrap().damage() == 1 {
            break;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the server never fired the released bow"
        );
        tokio::time::sleep(std::time::Duration::from_millis(45)).await;
    }
    drop(client);
    server.shutdown().await?;
    let server = RunningHost::start(config).await?;
    let (mut client, _) = Client::connect(
        Target::direct(server.address, String::new()),
        "Archer",
        &identity,
    )
    .await?;
    let pack = client
        .exchange(Input {
            command: Some(Command::ReleaseWeapon),
            ..aiming
        })
        .await?
        .explorer
        .pack
        .items;
    assert_eq!(pack.belt[slot as usize].unwrap().damage(), 1);
    assert_eq!(
        pack.belt
            .iter()
            .chain(&pack.bag)
            .flatten()
            .filter(|s| s.id == 262)
            .map(|s| s.count)
            .sum::<u8>(),
        1
    );
    drop(client);
    server.shutdown().await
}
