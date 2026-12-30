//! Compare shared potion effects over QUIC and WebSocket.
use super::*;
use crate::{
    Request,
    client::{Client, Target},
    host::{Config, RunningHost},
};
use rustcraft_survival::{
    Stack,
    alchemy::{Delivery, Dose, Effect, Formula, Grade, Kind},
};
use rustcraft_voxel::Block;

async fn receive(web: &mut browser::Browser) -> Result<Frame> {
    browser::exchange(
        web,
        Request {
            input: Input::default(),
            chat: None,
        },
    )
    .await
}

#[tokio::test]
async fn brewed_clouds_reach_both_transports_and_survive_host_restart() -> Result<()> {
    let root = tempfile::tempdir()?;
    let config = Config {
        bind: "127.0.0.1:0".parse()?,
        seed: "79".into(),
        folder: root.path().join("elixirs"),
        import: None,
        capacity: 4,
        code: String::new(),
        name: "Bottles".into(),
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
    let import = root.path().join("quarry.rcvox");
    World::with_generator(79, rustcraft_voxel::Generator::Quarry).save(&import)?;
    let host = start(Config {
        import: Some(import),
        ..config.clone()
    })
    .await?;
    let (mut brewer, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Brewer",
        root.path(),
    )
    .await?;
    let mut watcher = horse_tests::join(&host, 45, "Watcher").await?;
    let mut diver = horse_tests::join(&host, 46, "Diver").await?;
    let recipe = Formula::find(Kind::NightVision, Grade::Long).unwrap();
    let bottle = recipe.stack(Delivery::Lingering);
    host.with_realm(|r| {
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_monsters = false;
        layer.life.rules.spawn_animals = false;
        for x in -6..=7 {
            for z in -3..=4 {
                layer.world.set(x, 115, z, Block::Stone);
                for y in 116..=121 {
                    layer.world.set(x, y, z, Block::Air);
                }
            }
        }
        layer.world.set(1, 115, 3, Block::Farmland);
        layer.world.set(1, 116, 3, Block::Carrots7);
        layer.world.set(2, 116, 3, Block::SlimeBlock);
        // The fixture bypasses edit commands. Publish these columns to both peers.
        layer.revision += 1;
        for pos in layer.world.edited_positions() {
            layer.revisions.insert(pos, layer.revision);
        }
        for (id, p) in &mut r.online {
            p.relocate(if p.name == "Brewer" {
                [0.5, 116., 0.5]
            } else {
                [5.5, 116., 2.5]
            });
            let a = r.explorers.get_mut(id).unwrap();
            a.reset_fall();
            if p.name == "Brewer" {
                a.pack.items.belt[0] = Some(bottle);
                a.pack.items.belt[1] = Some(recipe.stack(Delivery::Tipped));
            } else if p.name == "Diver" {
                for effect in [
                    Effect::Invisibility,
                    Effect::Glowing,
                    Effect::WaterBreathing,
                ] {
                    a.gear.effects.push(Dose {
                        effect,
                        ticks: 600,
                        amplifier: 0,
                        splash: false,
                    });
                }
            }
        }
    })
    .await;
    let mut frame = brewer
        .exchange(Input {
            command: Some(Command::Use),
            pitch: -1.55,
            ..Default::default()
        })
        .await?;
    assert!(frame.explorer.pack.items.belt[0].is_none());
    assert!(frame.elixirs.peers.iter().any(|p| p.invisible && p.glowing));
    let first_view = receive(&mut diver).await?;
    // Both transports saw the same two authoritative edits in their first patch.
    let sample = |f: &Frame, x| {
        f.patches
            .iter()
            .find(|p| (p.x, p.z) == (0, 0))?
            .cells
            .iter()
            .find_map(|&(i, b)| (i == (116 * 16 + 3) * 16 + x).then_some(b))
    };
    for (x, block) in [(1u32, Block::Carrots7), (2, Block::SlimeBlock)] {
        assert_eq!(sample(&frame, x), Some(block.state_id()));
        assert_eq!(sample(&first_view, x), Some(block.state_id()));
    }
    for effect in [
        Effect::Invisibility,
        Effect::Glowing,
        Effect::WaterBreathing,
    ] {
        assert_eq!(first_view.explorer.gear.active(effect), Some(0));
    }
    host.console("give Diver 581 1").await?;
    for _ in 0..60 {
        if !frame.elixirs.clouds.is_empty() {
            break;
        }
        frame = brewer.exchange(Input::default()).await?;
    }
    assert_eq!(frame.elixirs.clouds.len(), 1);
    assert_eq!(frame.elixirs.clouds[0].source, bottle);
    assert_eq!(frame.explorer.gear.active(Effect::NightVision), Some(0));
    let seen = receive(&mut watcher).await?;
    assert_eq!(seen.elixirs.clouds[0].source, bottle);
    assert_eq!(seen.elixirs.peers.len(), 2);
    let equipped = receive(&mut diver).await?;
    assert_eq!(equipped.elixirs.clouds[0].source, bottle);
    assert_eq!(equipped.explorer.pack.items.belt[0], Some(Stack::one(581)));
    drop((brewer, watcher, diver));
    host.shutdown().await?;
    let host = start(config).await?;
    let (mut brewer, _) = Client::connect(
        Target::direct(host.address, String::new()),
        "Brewer",
        root.path(),
    )
    .await?;
    let restored = brewer.exchange(Input::default()).await?;
    assert_eq!(restored.elixirs.clouds[0].source, bottle);
    assert_eq!(
        restored.explorer.pack.items.belt[1],
        Some(recipe.stack(Delivery::Tipped))
    );
    assert_eq!(restored.explorer.gear.active(Effect::NightVision), Some(0));
    drop(brewer);
    host.shutdown().await
}

#[test]
fn a_snowball_has_only_one_valid_projectile_carrier() -> Result<()> {
    use rustcraft_survival::{alchemy::ICE_BALL, life::Body};
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "79", None)?;
    let id = [41; 32];
    r.join(id, "Thrower".into(), 1)?;
    let at = r.online[&id].player.feet;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let shot = layer.life.throw_item(at, [1., 0., 0.], ICE_BALL, Some(1));
    let f = r.frame(&id, &mut Baseline::default())?;
    assert_eq!(f.elixirs.projectile(shot), Some(Stack::one(ICE_BALL)));
    let current = Frame::from_scene(f.decode_scene()?).unwrap();
    assert!(
        current
            .entities
            .iter()
            .any(|e| e.id == shot && matches!(e.body, Body::Thrown { item: 332, .. }))
    );
    assert_eq!(current.elixirs.projectile(shot), Some(Stack::one(ICE_BALL)));
    let mut invalid = f.decode_scene()?;
    invalid.frame.elixirs.shots[0].1 = Stack::one(582);
    assert!(Frame::from_scene(invalid).is_none());
    // The previous physical sweep is authority-local. Encoding and replay
    // neither append bytes nor restore old momentum after corrections.
    let mut p = f.player;
    p.relocate([0.5, 112., 0.5]);
    let mut world = rustcraft_voxel::World::new(79);
    p.fly(&mut world, [0., 1.].into(), 0., 1. / 60.);
    assert_ne!(p.throw_motion(), [0.; 3]);
    let base = postcard::to_allocvec(&p)?;
    let (replayed, tail) = postcard::take_from_bytes::<rustcraft_voxel::player::Player>(&base)?;
    assert!(tail.is_empty());
    assert_eq!(p.feet, replayed.feet);
    assert_eq!(replayed.throw_motion(), [0.; 3]);
    assert_eq!(base, postcard::to_allocvec(&replayed)?);
    Ok(())
}

#[test]
fn slime_launch_survives_a_round_trip_and_clears_on_departure() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "79", None)?;
    let id = [42; 32];
    r.join(id, "Sprinter".into(), 2)?;
    let launch = Some([20., 12., 0.]);
    r.online
        .get_mut(&id)
        .unwrap()
        .player
        .reconcile_launch(launch);
    let f = r.frame(&id, &mut Baseline::default())?;
    assert_eq!(f.elixirs.launch, launch);
    let current = Frame::from_scene(f.decode_scene()?).unwrap();
    assert_eq!(current.player.launch_velocity(), launch);
    let mut invalid = f.decode_scene()?;
    invalid.frame.elixirs.launch = Some([0., f32::NAN, 0.]);
    assert!(Frame::from_scene(invalid).is_none());
    let mut p = current.player;
    p.relocate([0.5, 100., 0.5]);
    assert_eq!(p.launch_velocity(), None);
    r.leave(&id);
    assert_eq!(r.offline[&id].launch_velocity(), None);
    Ok(())
}

#[test]
fn only_legacy_saves_restore_launch_wear_and_neither_path_revives_spent_shells() {
    for (id, damage, expected) in [
        (257, 249, Some(249)),
        (257, 250, Some(249)),
        (257, 251, None),
        (588, 274, Some(274)),
        (588, 275, None),
        (588, 276, None),
    ] {
        // Efficiency on the pickaxe, Respiration on the helmet.
        let enchantment = if id == 257 { 1_u64 << 52 } else { 1_u64 << 28 };
        let s = Stack {
            id,
            meta: enchantment | damage,
            count: 1,
        };
        let data = postcard::to_allocvec(&s).unwrap();
        assert_eq!(
            data,
            postcard::to_allocvec(&(s.id, s.meta, s.count)).unwrap()
        );
        let value = postcard::from_bytes::<Stack>(&data).ok();
        let legacy = serde_json::json!({"id": s.id, "meta": s.meta, "count": 1});
        let repaired = expected.map(|n| Stack {
            meta: enchantment | n,
            ..s
        });
        assert_eq!(serde_json::from_value::<Stack>(legacy).ok(), repaired);
        assert_eq!(value, repaired.filter(|v| *v == s));
    }
}

#[test]
fn village_bell_reveals_a_raider_in_both_players_frames_without_a_new_sound() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature};
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "61", None)?;
    let striker = [3; 32];
    let witness = [4; 32];
    let feet = [8.5, 116., 10.5];
    realm.join(striker, "Striker".into(), 2)?;
    realm.join(witness, "Witness".into(), 2)?;
    realm.online.get_mut(&striker).unwrap().relocate(feet);
    realm
        .online
        .get_mut(&witness)
        .unwrap()
        .relocate([11.5, 116., 8.5]);
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.spawn_animals = false;
    let w = &mut layer.world;
    w.set(8, 115, 8, Block::Stone);
    w.set(8, 116, 8, Block::Bell);
    w.set(12, 115, 8, Block::Stone);
    layer
        .life
        .entity([12.5, 116., 8.5], Body::Creature(Creature::Pillager), 24);
    let raider = layer.life.entities.last().unwrap().id;
    layer.life.act(
        w,
        realm.explorers.get_mut(&striker).unwrap(),
        Aim {
            feet,
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some(([8, 116, 8], [8, 116, 9])),
            can_place: false,
        },
        false,
        Some(Command::Use),
    );
    assert_eq!(layer.life.notes.len(), 1);
    for _ in 0..45 {
        layer.life.tick(w, &[]);
    }
    assert!(layer.life.notes.is_empty());
    for player in [striker, witness] {
        let frame = realm.frame(&player, &mut Baseline::default())?;
        assert!(frame.elixirs.creature(raider).glowing);
    }
    Ok(())
}
