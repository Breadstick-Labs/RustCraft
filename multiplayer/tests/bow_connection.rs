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

mod range;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_new_client_cannot_inherit_a_departed_players_draw() -> Result<()> {
    use rustcraft_survival::life::{BOW_DRAW_TICKS, MobSignal};
    let folder = tempfile::tempdir()?;
    let config = range::skeleton(folder.path()).await?;
    let host = RunningHost::start(config.clone()).await?;
    let (mut first, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "First",
        &folder.path().join("a"),
    )
    .await?;
    let mut partial = false;
    for _ in 0..17 {
        let f = first.exchange(Input::default()).await?;
        assert!(range::shot(&f).is_none());
        if matches!(range::archer(&f).mob_signal(), MobSignal::Draw(9..=17)) {
            partial = true;
            break;
        }
    }
    assert!(partial);
    drop(first);
    host.shutdown().await?;

    let host = RunningHost::start(config).await?;
    let (mut next, entered) = Client::connect(
        Target::direct(host.address, String::new()),
        "Next",
        &folder.path().join("b"),
    )
    .await?;
    let mut draw = None;
    let mut shot = None;
    for _ in 0..37 {
        let f = next.exchange(Input::default()).await?;
        let signal = range::archer(&f).mob_signal();
        if let MobSignal::Draw(n) = signal {
            let start = f.tick - u64::from(n);
            assert!(start >= entered.tick);
            assert_eq!(start, *draw.get_or_insert(start));
        }
        if let Some(e) = range::shot(&f) {
            let (_, age) = e.arrow_sample().unwrap();
            assert_eq!(
                f.tick - u64::from(age),
                draw.unwrap() + u64::from(BOW_DRAW_TICKS)
            );
            assert_eq!(*shot.get_or_insert(e.id), e.id);
        }
        if shot.is_none() {
            assert_eq!(f.explorer.vitals.health, 20);
        }
    }
    assert!(shot.is_some());
    drop(next);
    host.shutdown().await
}
