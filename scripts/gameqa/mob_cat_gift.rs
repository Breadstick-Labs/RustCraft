#[test]
fn cat_gift_uses_each_trapped_passenger_only_when_no_cat_reaches_the_bed() {
    use rustcraft_survival::environment::Weather;
    use rustcraft_voxel::vehicles::VehicleKind;

    // Seed 7 at wake tick 103 rolls chicken for cat 1 and a foot for cat 2.
    // One tick earlier cat 1 declines, but cat 2 still rolls a gift.
    for (case, expected) in [
        ("free", &[(1, 365)][..]),
        ("boat", &[(1, 365)]),
        ("sit", &[]),
        ("stranger", &[]),
        ("day", &[]),
        ("two", &[(1, 365), (2, 586)]),
        ("independent", &[(2, 288)]),
        ("priority", &[(1, 365)]),
        ("declined", &[]),
    ] {
        let mut g = Game::new(7);
        let free = matches!(case, "free" | "priority" | "declined");
        let pair = matches!(case, "two" | "independent" | "priority" | "declined");
        g.life.time = u64::from(!matches!(case, "independent" | "declined"));
        g.life
            .set_world_time(if case == "day" { 6000 } else { 15000 });
        if case == "day" {
            g.life.environment.weather = Weather::Thunder;
        }
        g.world.set(8, 116, 6, Block::BedFootNorth);
        g.world.set(8, 116, 5, Block::BedHeadNorth);
        let owner = if case == "stranger" {
            43
        } else {
            g.actor.owner
        };
        for (i, x) in [4, 12].into_iter().take(1 + usize::from(pair)).enumerate() {
            let at = if free && i == 0 {
                [10.5, 116., 6.5]
            } else {
                g.world.set(x, 115, 5, Block::PackedIce);
                g.life
                    .fleet
                    .launch(&mut g.world, VehicleKind::Boat, [x, 115, 5], [0., 0., 1.])
                    .unwrap();
                [x as f32 + 0.5, 116., 5.5]
            };
            g.life.entity(at, Body::Creature(Creature::Cat), 10);
        }
        let mut disk = serde_json::to_value(&g.life).unwrap();
        disk["environment"]["until"] = serde_json::json!(600);
        disk["environment"]["owner"] = if pair {
            serde_json::json!({"1":owner,"2":owner})
        } else {
            serde_json::json!({"1":owner})
        };
        if case == "sit" {
            disk["environment"]["sitting"] = serde_json::json!([1]);
        }
        g.life = serde_json::from_value(disk).unwrap();

        g.player.pitch = -0.55;
        g.press(0, Command::Use);
        assert!(g.actor.interaction.resting(), "{case}");
        g.wait(100);
        assert!(g.actor.interaction.resting(), "{case}");
        let loot = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(stack) if e.at[1] >= 115. => Some((stack, e.at)),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        assert!(loot(&g).is_empty());
        g.wait(1);
        assert_eq!(g.notice(), Some(Feedback::Morning), "{case}");
        let wanted = expected
            .iter()
            .map(|&(cat, item)| {
                let at = g.life.entities.iter().find(|e| e.id == cat).unwrap().at;
                (Stack::one(item), at)
            })
            .collect::<Vec<_>>();
        for restart in [false, true] {
            if restart {
                g.reload();
            }
            let saved = serde_json::to_value(&g.life).unwrap();
            assert_eq!(saved["environment"]["owner"]["1"], owner);
            if pair {
                assert_eq!(saved["environment"]["owner"]["2"], owner);
            }
            let seats = saved["passengers"].as_object().map_or(0, |m| m.len());
            assert_eq!(seats, usize::from(!free) + usize::from(pair), "{case}");
            assert_eq!(loot(&g), wanted, "{case} restart={restart}");
        }
    }
}
