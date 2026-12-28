//! Bucket targeting through a real fixed step, including the host's second ray.
use super::*;
use crate::realm::embedded::SlotState;
use rustcraft_survival::{life::Feedback, placement};
use rustcraft_voxel::Generator;

fn scoop(
    world: &mut World,
    player: &mut Player,
    expected: [i32; 3],
    product: Option<u16>,
) -> Result<()> {
    let mut slot = SlotState {
        player,
        world,
        explorer: &mut Explorer::default(),
        life: &mut Life::default(),
        parked: &mut BTreeMap::new(),
        other_life: &mut BTreeMap::new(),
    };
    slot.life.rules.spawn_animals = false;
    slot.life.rules.spawn_monsters = false;
    slot.explorer.mode = Mode::Survival;
    let bucket = Some(Stack::one(325));
    slot.explorer.pack.items.belt[0] = bucket;
    let preview = placement::target(
        slot.world,
        &slot.explorer.aiming_player(slot.player),
        bucket,
    );
    let before = slot.world.get(expected[0], expected[1], expected[2]);
    let mut driver = slot.open()?;
    driver.submit(Input {
        edit: preview.map(|t| Edit::Place(t.destination)),
        yaw: slot.player.yaw,
        pitch: slot.player.pitch,
        command: Some(Command::Use),
        ..Default::default()
    })?;
    let tick = slot.advance(&mut driver);
    let items = &slot.explorer.pack.items;
    assert_eq!(preview.map(|t| t.hit.0), Some(expected));
    if before.is_fluid() {
        assert_eq!(preview.map(|t| t.destination), Some(expected));
    }
    assert_eq!(tick.effects.owner_hit, Some((expected, before)));
    assert_eq!(tick.actions[0].changed, product.map(|_| expected));
    let (notice, sound) = match product {
        Some(326) => (Some(Feedback::DrewWater), Some(ActionSound::DrawWater)),
        Some(327) => (Some(Feedback::DrewLava), Some(ActionSound::DrawLava)),
        _ if before.is_fluid() => (Some(Feedback::NeedsSource), None),
        _ => (None, None),
    };
    let now = slot.life.time;
    let interaction = slot.explorer.interaction;
    assert_eq!(interaction.message(now), notice);
    assert_eq!(interaction.gesture(now).sound, sound.map(|cue| (now, cue)));
    assert_eq!(items.belt[0], Some(Stack::one(product.unwrap_or(325))));
    assert_eq!(items.belt.iter().chain(&items.bag).flatten().count(), 1);
    assert_eq!(
        slot.world.loaded_block(expected),
        Some(if product.is_some() {
            Block::Air
        } else {
            before
        })
    );
    assert!(slot.life.entities.is_empty());
    Ok(())
}

#[test]
fn seed_64_lava_mouth_and_open_top_agree_with_the_authoritative_hit() -> Result<()> {
    for top in [false, true] {
        let mut w = World::with_generator(64, Generator::Watersheds);
        let source = [1504, -29, -1311];
        let mouth = [1503, -29, -1311];
        assert_eq!(w.get(1504, -29, -1311), Block::Lava);
        assert_eq!(w.get(1503, -29, -1311).launch_id(), 10);
        let mut p = Player::in_world(&w);
        if top {
            for y in -28..=-24 {
                w.set(1504, y, -1311, Block::Air);
            }
            p.relocate([1504.5, -27., -1310.5]);
            p.pitch = -1.54;
            scoop(&mut w, &mut p, source, Some(327))?;
        } else {
            // The direct +X approach is deepslate. Look obliquely through
            // the mouth from the open cave on the negative Z side.
            p.relocate([1503.5, -30., -1311.5]);
            p.yaw = 2.6;
            p.pitch = -0.2;
            assert_eq!(p.target_surface(&mut w).unwrap().cell.to_array(), mouth);
            scoop(&mut w, &mut p, source, Some(327))?;
            assert_eq!(w.get(1503, -29, -1311).launch_id(), 10);
        }
    }
    Ok(())
}

fn aisle(w: &mut World) -> Player {
    for z in -7..=1 {
        w.set(0, 115, z, Block::Stone);
        for y in 116..=119 {
            w.set(0, y, z, Block::Air);
        }
    }
    let mut p = Player::in_world(w);
    p.relocate([0.5, 116., 0.5]);
    p.yaw = 0.;
    p.pitch = -0.48;
    p
}

#[test]
fn only_an_unobstructed_source_on_the_ray_fills_the_bucket() -> Result<()> {
    use Block::*;
    for (source, stream, filled) in [(Water, WaterFlow2, 326), (Lava, LavaFlow2, 327)] {
        for (front, rear, product) in [
            (Air, source, Some(filled)),
            (stream, source, Some(filled)),
            (Stone, source, None),
            (stream, Stone, None),
        ] {
            let mut w = World::new(61);
            let mut p = aisle(&mut w);
            w.set(0, 116, -2, front);
            w.set(0, 116, -3, rear);
            if rear == Stone {
                w.set(1, 115, -2, Stone);
                w.set(1, 116, -2, source);
            }
            let target = if product.is_some() {
                [0, 116, -3]
            } else {
                SITE
            };
            scoop(&mut w, &mut p, target, product)?;
            assert_eq!(w.get(0, 116, -2), front);
            if product.is_none() {
                assert_eq!(w.get(0, 116, -3), rear);
            }
            if rear == Stone {
                assert_eq!(w.get(1, 116, -2), source);
            }
        }
    }
    Ok(())
}

#[test]
fn a_distant_supply_beyond_bucket_reach_is_never_selected() -> Result<()> {
    for source in [Block::Water, Block::Lava] {
        let mut w = World::new(61);
        let mut p = aisle(&mut w);
        w.set(
            0,
            117,
            -2,
            if source.is_lava() {
                Block::FallingLava
            } else {
                Block::FallingWater
            },
        );
        w.set(0, 117, -6, source);
        p.pitch = 0.;
        scoop(&mut w, &mut p, [0, 117, -2], None)?;
        assert_eq!(w.get(0, 117, -6), source);
    }
    Ok(())
}

#[test]
fn a_pour_cannot_move_to_the_lower_face_when_the_player_starts_swimming() -> Result<()> {
    use Block::*;
    for (bucket, liquid) in [(326, Water), (327, Lava)] {
        let dir = tempfile::tempdir()?;
        let mut r = Realm::open(dir.path(), "49", None)?;
        let id = PLAYERS[0];
        r.join(id, "Diver".into(), 1)?;
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        let player = &mut r.online.get_mut(&id).unwrap().player;
        *player = aisle(&mut layer.world);
        player.pitch = 0.;
        for y in 116..=117 {
            layer.world.set(0, y, 0, Water);
            layer.world.set(0, y, -4, Stone);
        }
        let hand = Some(Stack::one(bucket));
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = hand;
        let upper = [0, 117, -3];
        let lower = [0, 116, -3];
        let preview = placement::target(&mut layer.world, player, hand).unwrap();
        assert_eq!(preview.destination, upper);
        let input = Input {
            movement: [0, 1],
            sprint: true,
            edit: Some(Edit::Place(preview.destination)),
            command: Some(Command::Use),
            ..Default::default()
        };
        r.input(&id, input)?;
        r.step();
        let player = &r.online[&id].player;
        assert!(player.swimming);
        let w = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
        assert_eq!(
            placement::target(w, player, hand).unwrap().destination,
            lower
        );
        assert_eq!(w.loaded_block(upper), Some(Air));
        assert_eq!(w.loaded_block(lower), Some(Air), "bucket {bucket}");
        assert_eq!(r.explorers[&id].pack.items.belt[0], hand);

        // A fresh click from the low pose can still spend this bucket once.
        r.input(
            &id,
            Input {
                edit: Some(Edit::Place(lower)),
                ..input
            },
        )?;
        r.step();
        assert_eq!(
            r.layers[&Dimension::Overworld].world.loaded_block(lower),
            Some(liquid)
        );
        assert_eq!(r.explorers[&id].pack.items.belt[0], Some(Stack::one(325)));
    }
    Ok(())
}

#[test]
fn a_second_pour_at_a_newly_waterlogged_slab_cannot_flood_the_aisle() -> Result<()> {
    use Block::*;
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    let id = PLAYERS[0];
    r.join(id, "Builder".into(), 1)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    let p = &mut r.online.get_mut(&id).unwrap().player;
    *p = aisle(&mut layer.world);
    p.pitch = 0.;
    let hand = Some(Stack::one(326));
    r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = hand;
    let slab = [0, 117, -3];
    let aisle = [0, 117, -2];
    layer.world.set(0, 117, -3, UpperSlab);
    let preview = placement::target(&mut layer.world, p, hand).unwrap();
    assert_eq!(preview.hit, (slab, aisle));
    assert_eq!(preview.destination, slab);
    layer.world.set(0, 117, -3, WetUpperSlab);
    assert_eq!(
        placement::target(&mut layer.world, p, hand)
            .unwrap()
            .destination,
        aisle
    );
    r.input(
        &id,
        Input {
            edit: Some(Edit::Place(preview.destination)),
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    r.step();
    let w = &r.layers[&Dimension::Overworld].world;
    assert_eq!(w.loaded_block(slab), Some(WetUpperSlab));
    assert_eq!(w.loaded_block(aisle), Some(Air));
    assert_eq!(r.explorers[&id].pack.items.belt[0], hand);
    Ok(())
}

#[test]
fn a_stale_scoop_cannot_take_a_second_source_after_the_first_disappears() -> Result<()> {
    use Block::*;
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    let id = PLAYERS[0];
    r.join(id, "Collector".into(), 1)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    let p = &mut r.online.get_mut(&id).unwrap().player;
    *p = aisle(&mut layer.world);
    let hand = Some(Stack::one(325));
    r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = hand;
    layer.life.change(&mut layer.world, SITE, Water);
    let behind = [0, 116, -3];
    layer.life.change(&mut layer.world, behind, Water);
    let preview = placement::target(&mut layer.world, p, hand).unwrap();
    assert_eq!(preview.destination, SITE);
    let action = Input {
        pitch: p.pitch,
        edit: Some(Edit::Place(preview.destination)),
        command: Some(Command::Use),
        ..Default::default()
    };
    layer.life.change(&mut layer.world, SITE, Air);
    assert_eq!(
        placement::target(&mut layer.world, p, hand).unwrap().hit.0,
        behind
    );
    r.input(&id, action)?;
    r.step();
    assert_eq!(r.explorers[&id].pack.items.belt[0], hand);
    assert_eq!(
        r.layers[&Dimension::Overworld].world.loaded_block(behind),
        Some(Water)
    );
    r.input(
        &id,
        Input {
            edit: Some(Edit::Place(behind)),
            ..action
        },
    )?;
    r.step();
    assert_eq!(r.explorers[&id].pack.items.belt[0], Some(Stack::one(326)));
    assert_eq!(
        r.layers[&Dimension::Overworld].world.loaded_block(behind),
        Some(Air)
    );
    Ok(())
}

#[test]
fn the_agent_crosshair_only_identifies_a_hidden_source_when_the_bucket_can_reach_it() -> Result<()>
{
    use Block::*;
    let dir = tempfile::tempdir()?;
    let mut r = Realm::open(dir.path(), "49", None)?;
    let id = PLAYERS[0];
    r.join(id, "Collector".into(), 1)?;
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    r.online.get_mut(&id).unwrap().player = aisle(&mut layer.world);
    for (hand, front, rear, name) in [
        (325, LavaFlow2, Lava, "Lava source"),
        (325, WaterFlow2, Water, "Water source"),
        (325, LavaFlow2, Stone, "Flowing lava"),
        (325, Stone, Lava, "Stone"),
        (374, LavaFlow2, Lava, "Lava"),
    ] {
        r.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(hand));
        let w = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
        w.set(0, 116, -2, front);
        w.set(0, 116, -3, rear);
        // As in the off-axis X2 control, only a supplied stream
        // stands high enough for this sightline to touch it.
        w.set(1, 115, -2, Stone);
        w.set(1, 116, -2, if rear == Stone { Lava } else { Air });
        let view = r.agent_view(&id, &crate::agent::Action::default())?;
        assert_eq!(view["crosshair"]["name"], name);
        assert_eq!(view["crosshair"]["reachable"], true);
        if name.ends_with("source") {
            assert_eq!(view["crosshair"]["range"], 3);
        }
    }
    Ok(())
}
