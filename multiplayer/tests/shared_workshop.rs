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
    for (meta, log, board) in [
        (0, Block::Log, Block::Planks),
        (1, Block::SpruceLog, Block::SprucePlanks),
        (2, Block::BirchLog, Block::BirchPlanks),
    ] {
        workshop(meta, log, board)
            .await
            .with_context(|| format!("{log:?}"))?;
    }
    Ok(())
}

async fn workshop(meta: u64, tree: Block, board: Block) -> Result<()> {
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
    map.set(chest[0], y, 0, Block::Chest.chest_pose(2, 2));
    map.set(-2, y, 0, Block::Chest.chest_pose(2, 1));
    map.set(log[0], y, 0, tree);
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
    let timber = Stack {
        meta,
        ..Stack::one(17)
    };
    for _ in 0..120 {
        frame = first.exchange(mine).await?;
        if frame.explorer.pack.items.belt[0] == Some(timber) {
            break;
        }
    }
    ensure!(
        frame.explorer.pack.items.belt[0] == Some(timber),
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
    let board_item = Stack {
        meta,
        ..Stack::one(5)
    };
    let planks = Stack {
        count: 4,
        ..board_item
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
    let watching = second.exchange(Input::default()).await?;
    let lid = rustcraft_survival::life::OpenChest::Block([-2, y, 0]);
    ensure!(watching.open_chests == [lid] && watching.chest.is_none());
    let visible = second.exchange(open).await?;
    ensure!(visible.open_chests == [lid, lid]);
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
    assert_eq!(swept.explorer.pack.items.belt[0], Some(board_item));
    assert_eq!(swept.chest.unwrap()[53], Some(board_item));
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
        ensure!(after.chest.context("Missing chest after host restart")?[53] == Some(board_item));
        ensure!(after.explorer.pack.cursor.is_none());
        ensure!(after.explorer.pack.items.belt[0] == won.then_some(Stack { count: 3, ..planks }));
        if won {
            peer.exchange(Input {
                command: Some(Command::Close),
                ..Default::default()
            })
            .await?;
            let placed = peer
                .exchange(Input {
                    edit: Some(Edit::Place(log)),
                    ..facing(&after.player, [log[0], y - 1, log[2]])
                })
                .await?;
            assert_eq!(
                placed.placement.map(|(_, state)| state),
                Some(board.state_id())
            );
            assert!(placed.patches.iter().any(|patch| {
                patch
                    .cells
                    .iter()
                    .any(|&(_, state)| Block::from_state_id(state) == Some(board))
            }));
            assert_eq!(
                placed.explorer.pack.items.belt[0],
                Some(Stack {
                    count: 2,
                    ..board_item
                })
            );
        }
        drop(peer);
    }
    host.shutdown().await
}
