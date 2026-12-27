use super::*;

const POS: Cell = [0, 117, -2];

#[test]
fn decorations_only_count_committed_uses() {
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        for (item, label) in [(323, "post"), (323, "wall"), (321, "picture")]
            .into_iter()
            .chain(crate::furnishings::Record::DISCS.map(|item| (item, "record")))
        {
            let mut world = World::new(28);
            let mut l = Life::default();
            let mut a = Explorer {
                mode,
                ..Default::default()
            };
            let block = if item >= 2256 {
                Block::Jukebox
            } else {
                Block::Stone
            };
            world.set(0, 117, -2, block);
            a.pack.items.belt[0] = Some(Stack::one(item));
            // Out-of-range Use must never count, even if a client supplies a hit.
            let dest = if label == "post" {
                [0, 118, -2]
            } else {
                [0, 117, -1]
            };
            let mut aim = Aim {
                hit: Some((POS, dest)),
                can_place: true,
                ..AIM
            };
            aim.feet[2] += 8.;
            l.act(&mut world, &mut a, aim, false, Some(Command::Use));
            let rejected = a.journal.used.get(&item).copied().unwrap_or_default();
            assert_eq!(rejected, 0);
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(item)));
            aim.feet = AIM.feet;
            l.act(&mut world, &mut a, aim, false, Some(Command::Use));
            match item {
                323 => assert_eq!(a.station, Station::Sign(dest)),
                321 => assert!(l.furnishings.paintings.contains_key(&dest)),
                _ => assert_eq!(l.furnishings.records[&POS].disc, item),
            }
            let hand = a.pack.items.belt[0].map(|s| s.id);
            assert_eq!(hand, (mode == Mode::Creative).then_some(item));
            let credited = a.journal.used.get(&item).copied().unwrap_or_default();
            assert_eq!(credited, 1, "{mode:?}/{label}/{item}");
            for cmd in [Command::RepeatUse, Command::Use] {
                l.act(&mut world, &mut a, aim, false, Some(cmd));
            }
            let saved: Explorer = reload(&a);
            assert_eq!(saved.journal.used[&item], 1);
            record(
                "use_receipt",
                format!("{mode:?}/{label}/{item}"),
                json!({
                    "hand":hand, "rejected":rejected, "uses":credited, "saved":saved.journal.used[&item]
                }),
            );
        }
    }
}

#[test]
fn a_change_without_item_use_does_not_count_as_an_eaten_meal() {
    for layer in [Dimension::Nether, Dimension::End] {
        let mut w = World::with_generator(44, layer.generator());
        w.set(0, 117, -2, Block::Bed);
        let mut l = Life::default();
        // Keep the held item with a living player after the burst.
        l.rules.difficulty = Difficulty::Peaceful;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(366));
        let aim = Aim {
            hit: Some((POS, [0, 117, -1])),
            ..AIM
        };
        let out = l.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(out.changed, Some(POS));
        assert!(!actor.journal.used.contains_key(&366));
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(366)));
    }
}

#[test]
fn incomplete_beds_cannot_detonate_but_legacy_beds_still_work() {
    for layer in [Dimension::Nether, Dimension::End] {
        let mut world = World::with_generator(44, layer.generator());
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let aim = Aim {
            feet: [0.5, 116., 3.5],
            hit: Some(([0, 116, 1], [0, 117, 1])),
            ..AIM
        };
        for (target, neighbor) in [
            (Block::BedHeadSouth, Block::Air),
            (Block::BedFootNorth, Block::Air),
            (Block::BedFootNorth, Block::BedFootNorth),
            (Block::BedFootNorth, Block::OrangeBedHeadNorth),
            (Block::BedFootNorth, Block::BedHeadSouth),
        ] {
            world.set(0, 116, 1, target);
            world.set(0, 116, 0, neighbor);
            let out = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(out.changed, None);
            assert!(life.blasts().is_empty());
            assert_eq!(at(&mut world, [0, 116, 1]), target);
            assert_eq!(at(&mut world, [0, 116, 0]), neighbor);
            assert_eq!(actor.vitals.health, 20);
        }
        world.set(0, 116, 1, Block::Bed);
        let out = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(out.changed, Some([0, 116, 1]));
        assert_eq!(life.blasts().len(), 1);
        assert_eq!(life.blasts()[0].at, [0, 116, 1]);
    }
}

#[test]
fn unsafe_beds_burst_once_at_the_head_and_expose_nearby_players() {
    for layer in [Dimension::Nether, Dimension::End] {
        for (difficulty, health, peer_health) in [
            (Difficulty::Peaceful, 20, 20),
            (Difficulty::Easy, 2, 15),
            (Difficulty::Normal, 0, 11),
            (Difficulty::Hard, 0, 7),
        ] {
            let mut world = World::with_generator(44, layer.generator());
            for z in 0..=9 {
                for y in 116..=119 {
                    world.set(0, y, z, Block::Air);
                }
            }
            world.set(0, 115, 0, Block::Obsidian);
            world.set(0, 116, 0, Block::BedHeadNorth);
            world.set(0, 116, 1, Block::BedFootNorth);
            let mut life = Life::default();
            life.rules.difficulty = difficulty;
            let mut actor = Explorer::default();
            actor.pack.items.belt[2] = Some(Stack::one(366));
            let hit = [0, 116, i32::from(health > 0)];
            let aim = Aim {
                feet: [0.5, 116.5, 4.5],
                hit: Some((hit, [0, 117, hit[2]])),
                ..AIM
            };
            let out = life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(out.changed, Some(hit));
            assert_eq!(life.blasts().len(), 1);
            assert_eq!(life.blasts()[0].at, [0, 116, 0]);
            assert_eq!(life.blasts()[0].power, 5.);
            assert!(!at(&mut world, [0, 116, 1]).is_bed());
            assert_eq!(at(&mut world, [0, 116, 0]), Block::Fire);
            assert_eq!(actor.vitals.health, health, "{layer:?} {difficulty:?}");
            assert_eq!(actor.journal.deaths, if health == 0 { 1 } else { 0 });
            assert_eq!(drops(&life).contains(&366), health == 0);
            let mut peer = Explorer::default();
            let feet = [0.5, 116.5, 8.5];
            life.action_damage(&mut world, &mut peer, feet, 0);
            assert_eq!(peer.vitals.health, peer_health);
            life.tick_actor(&mut world, &mut peer, feet, false);
            assert_eq!(peer.vitals.health, peer_health);
            assert!(reload::<Life>(&life).blasts().is_empty());
        }
    }
}
