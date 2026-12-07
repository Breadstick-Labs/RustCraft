use anyhow::Result;
use rustcraft_net::{
    Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{creative, life::Command, progress::Mode};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn host_modes_persist_and_only_accept_creative_commands_in_creative_worlds() -> Result<()> {
    let root = tempfile::tempdir()?;
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Launch modes".into(),
        seed: "New world".into(),
        folder: root.path().join("world"),
        import: None,
        capacity: 4,
        code: String::new(),
        lan: false,
    };
    let identity = root.path().join("builder");
    assert!(
        RunningHost::start_with_rules(cfg.clone(), Mode::Hardcore, true)
            .await
            .is_err()
    );
    let host = RunningHost::start_with_rules(cfg.clone(), Mode::Creative, false).await?;
    let (mut client, arrival) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &identity,
    )
    .await?;
    assert_eq!(
        arrival.generator,
        rustcraft_voxel::Generator::LaunchWilderness
    );
    let packet = |command| Input {
        command: Some(command),
        ..Default::default()
    };
    client.exchange(packet(Command::Inventory)).await?;
    let frame = client.exchange(packet(Command::CreativeSlot(0))).await?;
    assert_eq!(frame.explorer.pack.items.belt[0], creative::stack(0));
    client.exchange(packet(Command::Close)).await?;
    let start = client
        .exchange(packet(Command::ToggleFlight))
        .await?
        .player
        .feet;
    let mut end = start;
    for _ in 0..10 {
        end = client
            .exchange(Input {
                jump: true,
                ..Default::default()
            })
            .await?
            .player
            .feet;
    }
    assert!(end[1] > start[1] + 2.);
    drop(client);
    host.shutdown().await?;
    let host = RunningHost::start(cfg).await?;
    let (mut client, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Builder",
        &identity,
    )
    .await?;
    let frame = client.exchange(Input::default()).await?;
    assert_eq!(frame.explorer.mode, Mode::Creative);
    assert!(frame.explorer.flying);
    assert_eq!(frame.explorer.pack.items.belt[0], creative::stack(0));
    drop(client);
    host.shutdown().await
}
