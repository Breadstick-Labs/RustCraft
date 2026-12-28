use super::*;
use rustcraft_survival::{
    Stack,
    life::{Body, Creature},
};
use rustcraft_voxel::Block;

mod fireballs;
mod lightning;

#[test]
fn drowned_offhand_agrees_for_two_observers_and_after_restart() -> Result<()> {
    use rustcraft_survival::life::Weapon;
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Coast", None)?;
    let guests = [([2; 32], "West"), ([4; 32], "East")];
    for (id, name) in guests {
        realm.join(id, name.into(), 2)?;
    }
    let at = realm.online[&guests[0].0].player.feet;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.entity(at, Body::Young(Creature::Drowned), 20);
    let carrier = layer.life.entities.last_mut().unwrap();
    let target = carrier.id;
    carrier.kit = carrier
        .kit
        .with_shell(true)
        .with_left_handed(true)
        .with_weapon(Weapon::Trident);
    for restart in [false, true] {
        if restart {
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(dir.path(), "ignored", None)?;
        }
        for (id, name) in guests {
            if restart {
                realm.join(id, name.into(), 2)?;
            }
            realm.online.get_mut(&id).unwrap().player.relocate(at);
            let frame = realm.frame(&id, &mut Baseline::default())?;
            let decoded: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
            let seen = decoded.entities.iter().find(|e| e.id == target).unwrap();
            assert!(seen.carries_shell() && seen.kit.left_handed());
            assert_eq!(seen.weapon(), Weapon::Trident);
        }
    }
    Ok(())
}

#[test]
fn both_clients_see_the_same_herd_follow_food_and_resume_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Pasture", None)?;
    let farmer = [3; 32];
    let visitor = [1; 32];
    let (_, mut a) = realm.join(farmer, "Farmer".into(), 2)?;
    let (_, mut b) = realm.join(visitor, "Visitor".into(), 2)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in -8..=10 {
        for z in -3..=3 {
            layer.world.set(x, 118, z, Block::Stone);
            for y in 119..=122 {
                layer.world.set(x, y, z, Block::Air);
            }
        }
    }
    layer
        .life
        .entity([0.5, 119., 0.5], Body::Creature(Creature::Cow), 10);
    for (id, x) in [(farmer, 8.5), (visitor, -1.5)] {
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 119., 0.5]);
    }
    realm.explorers.get_mut(&farmer).unwrap().pack.items.belt[0] = Some(Stack::one(296));
    for _ in 0..25 {
        realm.step();
    }
    let find_cow = |frame: Frame| {
        frame
            .entities
            .into_iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::Cow)))
            .unwrap()
            .at
    };
    let first = find_cow(realm.frame(&farmer, &mut a)?);
    assert_eq!(first, find_cow(realm.frame(&visitor, &mut b)?));
    assert!(first[0] > 2.5, "the closer observer has no food");
    realm.checkpoint().write()?;
    for _ in 0..15 {
        realm.step();
    }
    let expected = find_cow(realm.frame(&farmer, &mut a)?);
    drop(realm);

    let mut reopened = Realm::open(dir.path(), "ignored on restart", None)?;
    let (_, mut cursor) = reopened.join(farmer, "Farmer".into(), 2)?;
    assert_eq!(find_cow(reopened.frame(&farmer, &mut cursor)?), first);
    for _ in 0..15 {
        reopened.step();
    }
    assert_eq!(find_cow(reopened.frame(&farmer, &mut cursor)?), expected);
    Ok(())
}

#[test]
fn nearby_parent_survives_a_full_frame_for_both_arrivals_and_after_rejoin() -> Result<()> {
    use rustcraft_survival::progress::Mode;
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "77", None)?;
        realm.mode = mode;
        let farmer = [3; 32];
        let visitor = [1; 32];
        let (_, mut a) = realm.join(farmer, "Farmer".into(), 2)?;
        let (_, mut b) = realm.join(visitor, "Visitor".into(), 2)?;
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        for z in -3..=1 {
            layer.world.set(0, 115, z, Block::Stone);
            for y in 116..=119 {
                layer.world.set(0, y, z, Block::Air);
            }
        }
        for _ in 0..512 {
            layer.life.drop_stack([15.5, 116., 0.5], Stack::one(3));
        }
        layer
            .life
            .entity([0.5, 116., -1.5], Body::Creature(Creature::Cow), 10);
        let cow = layer.life.entities.last().unwrap().id;
        for id in [farmer, visitor] {
            realm
                .online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([0.5, 116., 0.5]);
        }
        realm.explorers.get_mut(&farmer).unwrap().pack.items.belt[0] = Some(Stack::one(296));
        let check = |frame: Frame, ready: bool| -> Result<()> {
            let f: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
            assert_eq!(f.entities.len(), 512);
            assert!(
                f.entities
                    .iter()
                    .any(|e| e.id == cow && matches!(e.body, Body::Creature(Creature::Cow)))
            );
            assert_eq!(f.courting.contains(&cow), ready);
            Ok(())
        };
        check(realm.frame(&farmer, &mut a)?, false)?;
        check(realm.frame(&visitor, &mut b)?, false)?;
        realm.input(
            &farmer,
            Input {
                pitch: -0.4,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        realm.step();
        let frame = realm.frame(&farmer, &mut a)?;
        assert_eq!(
            frame.explorer.pack.items.belt[0].is_some(),
            mode == Mode::Creative
        );
        check(frame, true)?;
        check(realm.frame(&visitor, &mut b)?, true)?;
        realm.checkpoint().write()?;
        drop(realm);
        let mut restored = Realm::open(dir.path(), "ignored", None)?;
        for (id, name) in [(visitor, "Visitor"), (farmer, "Farmer")] {
            let (_, mut baseline) = restored.join(id, name.into(), 2)?;
            check(restored.frame(&id, &mut baseline)?, true)?;
        }
    }
    Ok(())
}

#[test]
fn conversion_of_a_young_carrier_matches_on_both_clients_across_restart() -> Result<()> {
    use rustcraft_survival::{
        Difficulty,
        life::{Creature::*, Weapon},
    };
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "Coast", None)?;
    let guests = [([2; 32], "West", -4), ([4; 32], "East", 4)];
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    layer.life.rules.difficulty = Difficulty::Hard;
    layer.life.set_world_time(17999);
    for (_, _, x) in guests {
        layer.world.set(x, 115, 0, Block::Stone);
        for y in 116..=118 {
            layer.world.set(x, y, 0, Block::Air);
        }
    }
    for (x, z) in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
        for y in 116..118 {
            layer.world.set(x, y, z, Block::Stone);
        }
    }
    layer.world.set(0, 115, 0, Block::Stone);
    layer.world.set(0, 116, 0, Block::PowderSnow);
    layer.world.set(0, 117, 0, Block::Stone);
    layer
        .life
        .entity([0.5, 116., 0.5], Body::Creature(Drowned), 7);
    layer.life.equip_raider(2498, Drowned);
    let target = layer.life.entities.last().unwrap().id;
    let mut elapsed = 0;
    for (tick, kind, shake) in [
        (0, Drowned, false),
        (440, Drowned, true),
        (441, Zombie, false),
        (881, Zombie, true),
        (882, Frostbite, false),
    ] {
        for _ in elapsed..tick {
            realm.step();
        }
        elapsed = tick;
        if tick == 440 || tick == 881 {
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(dir.path(), "ignored", None)?;
        }
        for (id, name, x) in guests {
            if !realm.online.contains_key(&id) {
                realm.join(id, name.into(), 2)?;
                realm
                    .online
                    .get_mut(&id)
                    .unwrap()
                    .player
                    .relocate([x as f32 + 0.5, 116., 0.5]);
            }
        }
        for (id, _, _) in guests {
            let frame = realm.frame(&id, &mut Baseline::default())?;
            let decoded: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
            let seen = decoded.entities.iter().find(|e| e.id == target).unwrap();
            assert!(
                matches!(seen.body,Body::Young(k) if k==kind),
                "t{tick} {:?}",
                seen.body
            );
            assert_eq!(seen.undead_shaking(), shake, "t{tick}");
            assert_eq!(seen.weapon(), Weapon::Trident);
            assert!(seen.carries_shell());
        }
    }
    Ok(())
}

#[test]
fn snow_golem_trails_match_both_views_across_restart() -> Result<()> {
    let guests = [([2; 32], "West"), ([4; 32], "East")];
    for enabled in [false, true] {
        let dir = tempfile::tempdir()?;
        let mut r = Realm::open(dir.path(), "79", None)?;
        for (id, name) in guests {
            r.join(id, name.into(), 2)?;
        }
        let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        layer.life.rules.mob_griefing = enabled;
        for x in 4..=12 {
            for z in 4..=12 {
                for y in 115..=119 {
                    layer
                        .world
                        .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
                }
            }
        }
        // Publish the fixture floor even when a protected golem makes no edits.
        layer.revision += 1;
        layer.revisions.insert(ChunkPos::at(8, 8), layer.revision);
        layer
            .life
            .entity([8., 116., 8.], Body::Creature(Creature::SnowGolem), 4);
        for ((id, _), x) in guests.into_iter().zip([5.5, 11.5]) {
            r.online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([x, 116., 8.5]);
        }
        r.step();
        for reload in [false, true] {
            if reload {
                r.checkpoint().write()?;
                drop(r);
                r = Realm::open(dir.path(), "ignored", None)?;
                for (id, name) in guests.into_iter().rev() {
                    r.join(id, name.into(), 2)?;
                }
            }
            assert_eq!(
                r.layers[&Dimension::Overworld].life.rules.mob_griefing,
                enabled
            );
            for (id, _) in guests {
                let f = r.frame(&id, &mut Baseline::default())?;
                let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
                assert_eq!(
                    peer.entities
                        .iter()
                        .filter(|e| matches!(e.body, Body::Creature(Creature::SnowGolem)))
                        .count(),
                    1
                );
                let patch = peer.patches.iter().find(|p| (p.x, p.z) == (0, 0)).unwrap();
                let mut world = World::new(79);
                let cells: Vec<_> = patch
                    .cells
                    .iter()
                    .map(|&(i, b)| (i, Block::from_state_id(b).unwrap()))
                    .collect();
                assert!(world.apply_edits(ChunkPos::at(8, 8), &cells));
                for x in 7..=8 {
                    for z in 7..=8 {
                        assert_eq!(world.get(x, 115, z), Block::Stone);
                        assert_eq!(
                            world.get(x, 116, z),
                            if enabled {
                                Block::SnowLayer
                            } else {
                                Block::Air
                            }
                        );
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
fn contact_heat_shares_one_injury_and_quenches_for_both_guests_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "79", None)?;
    let guests = [([2; 32], "West"), ([4; 32], "East")];
    for ((id, name), x) in guests.into_iter().zip([5.5, 11.5]) {
        realm.join(id, name.into(), 2)?;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 116., 8.5]);
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 4..=12 {
        for z in 4..=12 {
            for y in 115..=119 {
                layer
                    .world
                    .set(x, y, z, if y == 115 { Block::Stone } else { Block::Air });
            }
        }
    }
    for (x, z) in [(7, 8), (9, 8), (8, 7), (8, 9)] {
        layer.world.set(x, 116, z, Block::Stone);
    }
    layer.world.set(8, 118, 8, Block::Stone);
    layer.world.set(8, 115, 8, Block::Netherrack);
    layer.world.set(8, 116, 8, Block::Fire);
    layer
        .life
        .entity([8.5, 116., 8.5], Body::Creature(Creature::Cow), 10);
    let target = layer.life.entities.last().unwrap().id;
    let observe = |r: &Realm, hp, burning| -> Result<()> {
        for (id, _) in guests {
            let f = r.frame(&id, &mut Baseline::default())?;
            let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
            let animal = peer.entities.iter().find(|e| e.id == target).unwrap();
            assert_eq!((animal.health, animal.on_fire()), (hp, burning));
        }
        Ok(())
    };
    realm.step();
    observe(&realm, 9, true)?;
    realm.checkpoint().write()?;
    drop(realm);
    let mut realm = Realm::open(dir.path(), "ignored", None)?;
    for (id, name) in guests.into_iter().rev() {
        realm.join(id, name.into(), 2)?;
    }
    observe(&realm, 9, true)?;
    for _ in 0..9 {
        realm.step();
    }
    observe(&realm, 9, true)?;
    realm.step();
    observe(&realm, 8, true)?;
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer
        .life
        .change(&mut layer.world, [8, 116, 8], Block::Water);
    realm.step();
    observe(&realm, 8, false)
}

#[test]
fn lava_contact_survives_rejoin_for_both_observers_in_pools_and_streams() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut realm = Realm::open(dir.path(), "79", None)?;
    let guests = [([2; 32], "West"), ([4; 32], "East")];
    let pens = [
        (5, Creature::Cow, false),
        (8, Creature::Cow, true),
        (11, Creature::Strider, false),
        (14, Creature::Strider, true),
    ];
    for ((id, name), x) in guests.into_iter().zip([5.5, 11.5]) {
        realm.join(id, name.into(), 2)?;
        realm
            .online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 116., 12.5]);
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for (x, _, stream) in pens {
        for i in x - 1..=x + 1 {
            for z in 6..=12 {
                for y in 115..=119 {
                    let open = z > 9 || i == x && (z == 8 || stream && z == 7 && y == 116);
                    let b = if open && y > 115 {
                        Block::Air
                    } else {
                        Block::Stone
                    };
                    layer.world.set(i, y, z, b);
                }
            }
        }
        layer.life.change(
            &mut layer.world,
            [x, 116, if stream { 7 } else { 8 }],
            Block::Lava,
        );
    }
    for _ in 0..30 {
        realm.step();
    }
    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
    let mut targets = vec![];
    for (x, kind, stream) in pens {
        assert_eq!(
            layer.world.get(x, 116, 8).launch_id(),
            if stream { 10 } else { 11 }
        );
        let at = [x as f32 + 0.5, 116., 8.5];
        let hp = if kind == Creature::Cow { 10 } else { 20 };
        layer.life.entity(at, Body::Creature(kind), hp);
        let mob = layer.life.entities.last().unwrap().id;
        layer.life.drop_stack(at, Stack::one(3));
        let dirt = layer.life.entities.last().unwrap().id;
        layer.life.drop_stack(at, Stack::one(644));
        let ingot = layer.life.entities.last().unwrap().id;
        targets.push((mob, kind, dirt, ingot));
    }
    for tick in 1..=25 {
        realm.step();
        if tick == 5 {
            realm.checkpoint().write()?;
            drop(realm);
            realm = Realm::open(dir.path(), "ignored", None)?;
            for (id, name) in guests.into_iter().rev() {
                realm.join(id, name.into(), 2)?;
            }
        }
        for (id, _) in guests {
            let f = realm.frame(&id, &mut Baseline::default())?;
            let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
            for &(mob, kind, dirt, ingot) in &targets {
                let seen = peer.entities.iter().find(|e| e.id == mob).unwrap();
                let hp = match tick {
                    _ if kind == Creature::Strider => 20,
                    1..=10 => 6,
                    11..=20 => 2,
                    _ => 0, // the defeat pose remains visible
                };
                assert_eq!(seen.health, hp, "tick {tick} mob {mob}");
                assert_eq!(
                    seen.flame_bounds().is_some(),
                    kind == Creature::Cow && hp > 0
                );
                assert!(peer.entities.iter().all(|e| e.id != dirt));
                let survivor = peer.entities.iter().find(|e| e.id == ingot).unwrap();
                assert!(matches!(survivor.body, Body::Drop(s) if s == Stack::one(644)));
            }
        }
    }
    Ok(())
}

#[test]
fn fox_pickup_matches_for_both_guests_across_restart() -> Result<()> {
    use rustcraft_voxel::machines::DeviceSound::FoxSpit;
    let dir = tempfile::tempdir()?;
    let guests = [([2; 32], "West"), ([4; 32], "East")];
    let mut r = Realm::open(dir.path(), "79", None)?;
    for ((id, name), x) in guests.into_iter().zip([5.5, 11.5]) {
        r.join(id, name.into(), 2)?;
        r.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 116., 8.5]);
    }
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.rules.spawn_animals = false;
    layer.life.rules.spawn_monsters = false;
    for x in 4..=12 {
        for z in 4..=12 {
            for y in 115..=119 {
                let wall = (x == 8 && (z == 7 || z == 9)) || (z == 8 && (x == 7 || x == 9));
                layer.world.set(
                    x,
                    y,
                    z,
                    if y == 115 || wall {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
        }
    }
    layer
        .life
        .entity([8.5, 116., 8.5], Body::Young(Creature::Fox), 10);
    let fox = layer.life.entities.last().unwrap().id;
    let item = Stack {
        meta: 81,
        ..Stack::one(276)
    };
    assert!(item.valid());
    layer.life.drop_stack([8.5, 116.1, 8.5], item);
    for _ in 0..12 {
        r.step();
    }
    for reload in [false, true] {
        if reload {
            r.checkpoint().write()?;
            // Exercise a swap on both clients, then restore the held weapon
            // from the checkpoint for the hunt below.
            let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
            layer.life.drop_stack([8.5, 116.1, 8.5], Stack::one(260));
            for _ in 0..10 {
                r.step();
            }
            for (id, _) in guests {
                let frame = r.frame(&id, &mut Baseline::default())?;
                let peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
                assert_eq!(peer.village.fox_item(fox), Some(Stack::one(260)));
                let mut spits = peer.devices.iter().filter(|e| e.sound == FoxSpit);
                assert_eq!(spits.next().unwrap().at, [8, 116, 8]);
                assert!(spits.next().is_none());
            }
            drop(r);
            r = Realm::open(dir.path(), "ignored", None)?;
            for (id, name) in guests.into_iter().rev() {
                r.join(id, name.into(), 2)?;
            }
            r.step();
        }
        for (id, _) in guests {
            let f = r.frame(&id, &mut Baseline::default())?;
            let mut peer: Frame = postcard::from_bytes(&postcard::to_allocvec(&f)?)?;
            assert!(peer.village.valid());
            assert_eq!(peer.village.fox_item(fox), Some(item));
            assert!(!peer.devices.iter().any(|e| e.sound == FoxSpit));
            assert!(
                peer.entities
                    .iter()
                    .any(|e| e.id == fox && matches!(e.body, Body::Young(Creature::Fox)))
            );
            assert!(
                !peer
                    .entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Drop(s) if s==item))
            );
            peer.village.fox_items.push((fox, item));
            assert!(!peer.village.valid());
            peer.village.fox_items = vec![(fox, Stack { count: 2, ..item })];
            assert!(!peer.village.valid());
        }
    }
    // A fresh target in reach uses the very stack that survived the
    // checkpoint. A bare bite would leave the hen at two health.
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(8, 116, 7, Block::Air);
    layer.world.set(8, 117, 7, Block::Air);
    layer
        .life
        .entity([8.5, 116., 7.5], Body::Creature(Creature::Chicken), 4);
    let hen = layer.life.entities.last().unwrap().id;
    for _ in 0..10 {
        for (id, _) in guests {
            r.input(
                &id,
                Input {
                    descend: true,
                    ..Default::default()
                },
            )?;
        }
        r.step();
        if !r.layers[&Dimension::Overworld]
            .life
            .entities
            .iter()
            .any(|e| e.id == hen && e.health > 0)
        {
            break;
        }
    }
    for (id, _) in guests {
        let frame = r.frame(&id, &mut Baseline::default())?;
        let view = Frame::from_scene(frame.decode_scene()?).unwrap();
        assert_eq!(view.village.fox_item(fox), Some(item));
        assert!(!view.entities.iter().any(|e| e.id == hen && e.health > 0));
        assert_eq!(
            view.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s.id==365 && s.count==1))
                .count(),
            1
        );
    }
    Ok(())
}

#[test]
fn both_peers_see_an_arrow_lodge_only_when_its_destination_is_loaded() -> Result<()> {
    let guests = [([2; 32], "North"), ([4; 32], "South")];
    for loaded in [true, false] {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Range", None)?;
        for (id, name) in guests {
            realm.join(id, name.into(), 2)?;
            realm
                .online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([8.5, 116., 8.5]);
        }
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        layer.world.set(8, 115, 8, Block::Stone);
        layer.world.set(32, 117, 8, Block::Stone);
        layer.life.entity(
            [29.5, 117.5, 8.5],
            Body::Missile {
                velocity: [2., 0., 0.],
                arrow: true,
            },
            1,
        );
        let shaft = layer.life.entities.last().unwrap().id;
        let observe = |realm: &Realm, expected: Option<(f32, Option<u8>)>| -> Result<()> {
            for (id, _) in guests {
                let frame = realm.frame(&id, &mut Baseline::default())?;
                let view: Frame = postcard::from_bytes(&postcard::to_allocvec(&frame)?)?;
                let arrow = view.entities.iter().find(|e| e.id == shaft);
                assert_eq!(arrow.map(|e| (e.at[0], e.arrow_impact_age())), expected);
                assert_eq!(view.explorer.vitals.health, 20);
            }
            Ok(())
        };
        realm.step();
        observe(&realm, Some((31.5, None)))?;
        realm.checkpoint().write()?;
        drop(realm);
        let mut realm = Realm::open(dir.path(), "Range", None)?;
        for (id, name) in guests.into_iter().rev() {
            realm.join(id, name.into(), 2)?;
        }
        observe(&realm, Some((31.5, None)))?;
        let world = &mut realm.layers.get_mut(&Dimension::Overworld).unwrap().world;
        let edge = ChunkPos::at(32, 8);
        if loaded {
            assert_eq!(world.get(32, 117, 8), Block::Stone);
        } else {
            world.unload(edge);
        }
        for age in 0..2 {
            realm.step();
            observe(&realm, loaded.then_some((32., Some(age))))?;
            assert_eq!(
                realm.layers[&Dimension::Overworld]
                    .world
                    .loaded(edge)
                    .is_some(),
                loaded
            );
        }
    }
    Ok(())
}
