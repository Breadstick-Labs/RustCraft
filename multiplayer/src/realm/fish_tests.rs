//! Verify item stacks and shared fish over the network.
use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    ItemSet, Stack,
    alchemy::{Dose, Effect},
    fish::{Fish, Pattern, Tropical},
};
use rustcraft_voxel::Block;

const FEET: [f32; 3] = [0.5, 116., 2.5];

async fn sample(web: &mut browser::Browser) -> Result<Frame> {
    browser::exchange(
        web,
        Request {
            input: Input::default(),
            chat: None,
        },
    )
    .await
}

fn observe(frame: &Frame, fish: Fish) -> u64 {
    let matches = frame
        .entities
        .iter()
        .filter(|e| frame.fish.animal(e) == Some(fish))
        .collect::<Vec<_>>();
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0].health, 2);
    matches[0].id
}

#[test]
fn creative_stacks_keep_their_metadata_on_the_wire() -> Result<()> {
    for (slot, stack, _) in rustcraft_survival::creative::search("") {
        assert_eq!(ItemSet::Current.palette(slot.into()), Some(stack));
        let bytes = postcard::to_allocvec(&stack)?;
        assert_eq!(postcard::from_bytes::<Stack>(&bytes)?, stack, "slot {slot}");
    }
    for meta in 0..=8 {
        let wall = Stack {
            meta,
            ..Stack::one(150)
        };
        assert!(wall.valid() && ItemSet::Current.allows(wall));
    }
    Ok(())
}

#[tokio::test]
async fn aquatic_quic_and_web_players_share_a_bucket_across_restart() -> Result<()> {
    let root = tempfile::tempdir()?;
    let map = root.path().join("fishing.rcworld");
    World::with_generator(79, rustcraft_voxel::Generator::MasonVillages).save(&map)?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        advertised: None,
        directory: None,
        seed: "79".into(),
        folder: root.path().join("shoal"),
        import: Some(map),
        capacity: 4,
        code: String::new(),
        name: "Shoal".into(),
        lan: false,
    };
    let start = |config| {
        RunningHost::start_with_web(
            config,
            Default::default(),
            true,
            Default::default(),
            Some("127.0.0.1:0".parse().unwrap()),
        )
    };
    let host = start(config.clone()).await?;
    let (mut angler, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Angler",
        root.path(),
    )
    .await?;
    let mut guest = horse_tests::join(&host, 43, "Diver").await?;
    let mut swimmer = horse_tests::join(&host, 44, "Swimmer").await?;
    let fish = Fish::Tropical(Tropical::new(Pattern::Betty, 15, 12).unwrap());
    let bucket = fish.bucket(2).unwrap();
    host.with_realm(|r| {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        let (w, l) = (&mut layer.world, &mut layer.life);
        l.rules.spawn_monsters = false;
        l.rules.spawn_animals = false;
        for x in -5..=5 {
            for z in -5..=5 {
                w.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
        for (id, p) in &mut r.online {
            p.relocate(if p.name == "Angler" {
                FEET
            } else {
                [3.5, 116., 2.5]
            });
            let actor = r.explorers.get_mut(id).unwrap();
            actor.reset_fall();
            if p.name == "Angler" {
                actor.pack.items.belt[0] = Some(bucket);
                actor.pack.items.belt[1] = Some(Stack::one(326));
            } else if p.name == "Swimmer" {
                for effect in [Effect::Nausea, Effect::WaterBreathing] {
                    actor.gear.effects.push(Dose {
                        effect,
                        ticks: 1200,
                        amplifier: 0,
                        splash: false,
                    });
                }
            }
        }
    })
    .await;
    let pour = |slot| Input {
        command: Some(Command::Use),
        slot,
        pitch: -0.64,
        ..Default::default()
    };
    let frame = angler.exchange(pour(0)).await?;
    assert_eq!(frame.explorer.pack.items.belt[0], Some(Stack::one(325)));
    let original = observe(&frame, fish);
    let seen = sample(&mut guest).await?;
    assert_eq!(seen.explorer.item_set, ItemSet::Current);
    assert_eq!(observe(&seen, fish), original);
    host.console("give Swimmer 518 1").await?;
    let other = sample(&mut swimmer).await?;
    assert_eq!(other.explorer.pack.items.belt[0], Some(Stack::one(518)));
    for effect in [Effect::Nausea, Effect::WaterBreathing] {
        assert_eq!(other.explorer.gear.active(effect), Some(0));
    }
    assert_eq!(observe(&other, fish), original);
    // Align the active fish with the player's crosshair after the two
    // client exchanges above. The school can move between samples.
    host.with_realm(|r| {
        let l = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().life;
        l.entities.iter_mut().find(|e| e.id == original).unwrap().at = [0.5, 116., 0.5];
    })
    .await;
    let captured = angler.exchange(pour(1)).await?;
    assert_eq!(captured.explorer.pack.items.belt[1], Some(bucket));
    assert!(sample(&mut guest).await?.fish.patterns.is_empty());
    let released = angler.exchange(pour(1)).await?;
    let next = observe(&released, fish);
    assert_ne!(original, next);
    drop((guest, swimmer, angler));
    host.shutdown().await?;
    let host = start(config).await?;
    let (mut angler, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Angler",
        root.path(),
    )
    .await?;
    let loaded = angler.exchange(Input::default()).await?;
    assert_eq!(observe(&loaded, fish), next);
    drop(angler);
    host.shutdown().await
}
