use super::*;

const POS: Cell = [0, 117, -2];

#[test]
fn decorations_only_count_committed_uses() {
    for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
        for (item, label) in [(323, "post"), (323, "wall"), (321, "picture")]
            .into_iter()
            .chain((2256..=2266).map(|item| (item, "record")))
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
