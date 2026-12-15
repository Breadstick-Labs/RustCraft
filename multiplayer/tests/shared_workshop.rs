//! Exercise the same QUIC inputs as two native players, including a simultaneous chest click.
use anyhow::{Context, Result, ensure};
use rustcraft_net::{
    Edit, Input,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{Slot, Stack, life::Command};
use rustcraft_voxel::{Block, World, player::Player};

fn facing(player: &Player, [x, y, z]: [i32; 3]) -> Input {
    let aim = glam::Vec3::new(x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5) - player.eye();
    Input {
        yaw: aim.x.atan2(-aim.z),
        pitch: aim.y.atan2(aim.x.hypot(aim.z)),
        ..Default::default()
    }
}

fn click(slot: Slot, right: bool) -> Input {
    Input {
        command: Some(Command::Click(slot, right)),
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn two_players_craft_and_contest_a_chest_then_recover_their_items_after_restart() -> Result<()>
{
    let root = tempfile::tempdir()?;
    let seed = 64;
    let y = rustcraft_voxel::spawn(seed)[1];
    let mut map = World::new(seed);
    for x in -2..=2 {
        for z in -1..=1 {
            map.set(x, y - 1, z, Block::Dirt);
            for h in y..=y + 3 {
                map.set(x, h, z, Block::Air);
            }
        }
    }
    let chest = [-1, y, 0];
    let log = [1, y, 0];
    map.set(chest[0], y, 0, Block::Chest);
    map.set(-2, y, 0, Block::Chest);
    map.set(log[0], y, 0, Block::Log);
    let course = root.path().join("workshop.rcvox");
    map.save(&course)?;
    let cfg = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        name: "Workshop".into(),
        seed: seed.to_string(),
        folder: root.path().join("host"),
        import: Some(course),
        capacity: 2,
        code: String::new(),
        lan: false,
    };
    let host = RunningHost::start(cfg.clone()).await?;
    let first_id = root.path().join("builder");
    let second_id = root.path().join("scout");
    let target = Target::direct(host.address, String::new());
    let (mut first, arrival) = Client::connect(target, "Builder", &first_id).await?;
    let mut mine = facing(&arrival.player, log);
    mine.edit = Some(Edit::Mine(log));
    let mut frame = first.exchange(Input::default()).await?;
    ensure!(
        frame.explorer.pack.items.belt.iter().all(Option::is_none),
        "Survival starts empty"
    );
    for _ in 0..120 {
        frame = first.exchange(mine).await?;
        if frame.explorer.pack.items.belt[0] == Some(Stack::one(17)) {
            break;
        }
    }
    ensure!(
        frame.explorer.pack.items.belt[0] == Some(Stack::one(17)),
        "The harvested log must reach the player"
    );
    for cmd in [
        Command::Inventory,
        Command::Click(Slot::Belt(0), false),
        Command::Click(Slot::Grid(0), false),
        Command::Click(Slot::CraftResult, false),
        Command::Close,
    ] {
        frame = first
            .exchange(Input {
                command: Some(cmd),
                ..Default::default()
            })
            .await?;
    }
    let planks = Stack {
        count: 4,
        ..Stack::one(5)
    };
    ensure!(frame.explorer.pack.items.belt[0] == Some(planks));
    let open = Input {
        command: Some(Command::Use),
        ..facing(&frame.player, chest)
    };
    frame = first.exchange(open).await?;
    ensure!(
        frame.chest.as_ref().is_some_and(|slots| slots.len() == 54),
        "Expected the shared double chest"
    );
    first.exchange(click(Slot::Belt(0), false)).await?;
    first.exchange(click(Slot::Chest(53), false)).await?;

    let (mut second, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Scout",
        &second_id,
    )
    .await?;
    let visible = second.exchange(open).await?;
    ensure!(
        visible
            .chest
            .context("Late joiner cannot see the open chest")?[53]
            == Some(planks)
    );
    let take = click(Slot::Chest(53), false);
    let (a, b) = tokio::try_join!(first.exchange(take), second.exchange(take))?;
    let winner_is_first = a.explorer.pack.cursor == Some(planks);
    ensure!(
        winner_is_first ^ (b.explorer.pack.cursor == Some(planks)),
        "Exactly one player must acquire the stack"
    );
    let winner = if winner_is_first {
        &mut first
    } else {
        &mut second
    };
    // Exercise a high address on the wire and verify the host distributes
    // just one plank to each destination before the clients disconnect.
    let mut sweep = rustcraft_survival::life::Spread::default();
    for slot in [Slot::Chest(53), Slot::Belt(0)] {
        assert!(sweep.visit(slot, planks, None));
    }
    let swept = winner
        .exchange(Input {
            command: Some(Command::Spread(sweep)),
            ..Default::default()
        })
        .await?;
    assert_eq!(
        swept.explorer.pack.cursor,
        Some(Stack { count: 2, ..planks })
    );
    assert_eq!(swept.explorer.pack.items.belt[0], Some(Stack::one(5)));
    assert_eq!(swept.chest.unwrap()[53], Some(Stack::one(5)));
    winner.exchange(click(Slot::Belt(0), false)).await?;
    drop((first, second));
    host.shutdown().await?;

    let host = RunningHost::start(cfg).await?;
    for (identity, name, won) in [
        (&first_id, "Builder", winner_is_first),
        (&second_id, "Scout", !winner_is_first),
    ] {
        let (mut peer, _) =
            Client::connect(Target::direct(host.address, String::new()), name, identity).await?;
        let after = peer.exchange(open).await?;
        ensure!(
            after.chest.context("Missing chest after host restart")?[53] == Some(Stack::one(5))
        );
        ensure!(after.explorer.pack.cursor.is_none());
        ensure!(after.explorer.pack.items.belt[0] == won.then_some(Stack { count: 3, ..planks }));
        drop(peer);
    }
    host.shutdown().await
}
