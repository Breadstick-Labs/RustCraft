//! A native owner and remote guest share one server-folder checkpoint.
use anyhow::Result;
use rustcraft_net::{
    Input, SlotState, backup_world,
    client::{Client, Target},
    host::{Config, RunningHost},
    identity::player_key,
    restore_world,
};
use rustcraft_survival::{
    Slot::{Belt, CraftResult, Grid},
    Stack,
    life::{Command, Life},
};
use rustcraft_voxel::World;
use std::collections::BTreeMap;

#[tokio::test]
async fn owner_and_remote_share_time_permissions_and_one_restorable_inventory() -> Result<()> {
    let root = tempfile::tempdir()?;
    let dir = root.path();
    let profile = player_key(&dir.join("local"))?;
    let key = hex::encode(profile.verifying_key().to_bytes());
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Owner test".into(),
        seed: "Owner".into(),
        folder: dir.join("host"),
        import: None,
        capacity: 2,
        code: "private-123".into(),
        lan: false,
    };
    let host = RunningHost::start(cfg.clone()).await?;
    host.console(&format!("op {key}")).await?;
    let (first, _) = host.local_owner(&profile, "Local".into(), vec![]).await?;
    let guest = player_key(&dir.join("remote"))?;
    assert!(
        host.local_owner(&guest, "Second".into(), vec![])
            .await
            .is_err()
    );
    drop(first);
    let (mut owner, mut initial) = host.local_owner(&profile, "Local".into(), vec![]).await?;
    let target = Target::direct(host.address, cfg.code.clone());
    assert!(
        Client::connect(target.clone(), "Duplicate", &dir.join("local"))
            .await
            .is_err()
    );
    let (mut other, remote) = Client::connect(target, "Guest", &dir.join("remote")).await?;
    assert_eq!(initial.seed, remote.seed);
    let now = owner
        .exchange(Input::default(), Some("/time set night".into()))
        .await?;
    assert!(now.chat.iter().any(|v| v.contains("13000")));
    assert_eq!(now.peers[0].name, "Guest");
    assert!((13000..13100).contains(&now.clock));
    let denied = other
        .exchange_chat(Input::default(), Some("/time set day".into()))
        .await?;
    assert_eq!(
        denied.clock - now.clock,
        denied.simulation_clock - now.simulation_clock
    );
    assert!(
        denied
            .chat
            .iter()
            .any(|s| s.contains("permission required"))
    );
    host.console("deop Local").await?;
    let revoked = owner
        .exchange(Input::default(), Some("/time set day".into()))
        .await?;
    assert!(
        revoked
            .chat
            .iter()
            .any(|s| s == rustcraft_net::commands::REVOKED)
    );
    assert!(
        revoked
            .chat
            .iter()
            .any(|s| s.contains("permission required"))
    );
    assert_eq!(
        revoked.clock - now.clock,
        revoked.simulation_clock - now.simulation_clock
    );
    host.console("op Local").await?;
    let (mut local, peer) = tokio::try_join!(
        owner.exchange(Input::default(), Some("/give Local 264 3".into())),
        other.exchange(Input::default())
    )?;
    assert_eq!(peer.peers[0].name, "Local");
    assert!(local.chat.iter().any(|v| v.contains("Gave 3 of item 264")));
    // All three transports start with identical items. Cross both LAN
    // boundaries mid-recipe and compare every cursor, grid and belt change.
    host.console("give Local 17 1").await?;
    host.console("give Guest 264 3").await?;
    host.console("give Guest 17 1").await?;
    let mut slot = SlotState {
        player: &mut initial.player,
        explorer: &mut local.explorer,
        world: &mut World::with_generator(initial.seed, initial.generator),
        life: &mut Life::default(),
        parked: &mut BTreeMap::new(),
        other_life: &mut BTreeMap::new(),
    };
    slot.explorer.pack.items.belt[1] = Some(Stack::one(17));
    let mut driver = slot.open()?;
    for (step, command) in [
        Command::Inventory,
        Command::Click(Belt(1), false),
        Command::Click(Grid(0), false),
        Command::SwapBelt(CraftResult, 8),
        Command::Close,
    ]
    .into_iter()
    .enumerate()
    {
        if step == 1 {
            driver.start_sharing(&dir.join("slot"), "127.0.0.1:0".parse()?, 3, vec![])?;
        } else if step == 4 {
            slot.stop_sharing(&mut driver);
        }
        let input = Input {
            command: Some(command),
            ..Default::default()
        };
        driver.submit(input)?;
        let tick = slot.advance(&mut driver);
        assert_eq!(
            tick.actions.iter().filter(|a| a.command.is_some()).count(),
            1
        );
        let (owned, guest) = tokio::try_join!(owner.exchange(input, None), other.exchange(input))?;
        let expected = postcard::to_allocvec(&slot.explorer.pack)?;
        assert_eq!(
            postcard::to_allocvec(&owned.explorer.pack)?,
            expected,
            "owner step {step}"
        );
        assert_eq!(
            postcard::to_allocvec(&guest.explorer.pack)?,
            expected,
            "guest step {step}"
        );
    }
    assert_eq!(
        slot.explorer.pack.items.belt[8],
        Some(Stack {
            count: 4,
            ..Stack::one(5)
        })
    );
    let pack = postcard::to_allocvec(&slot.explorer.pack)?;
    drop(owner);
    host.shutdown().await?;
    backup_world(&cfg.folder, &dir.join("backup"))?;
    let copy = dir.join("restored");
    restore_world(&dir.join("backup"), &copy)?;
    let host = RunningHost::start(Config {
        folder: copy,
        ..cfg
    })
    .await?;
    let (mut owner, _) = host.local_owner(&profile, "Renamed".into(), vec![]).await?;
    let restored = owner
        .exchange(Input::default(), Some("/time set day".into()))
        .await?;
    assert!(restored.chat.iter().any(|v| v.contains("1000")));
    assert!(restored.peers.is_empty());
    assert_eq!(pack, postcard::to_allocvec(&restored.explorer.pack)?);
    host.console("kick Renamed").await?;
    assert!(owner.exchange(Input::default(), None).await.is_err());
    drop(owner);
    assert!(host.player_names().await.is_empty());
    host.shutdown().await
}
