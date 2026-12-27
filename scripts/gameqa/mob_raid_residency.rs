// A resident and its only bed can stream in on different ticks after travel.
#[test]
fn raid_keeps_the_village_until_the_bed_is_broken() {
    raid_bed_restart(14, 18, Block::Bed, false);
    raid_bed_restart(13, 16, Block::BedHeadEast, false);
    raid_bed_restart(13, 16, Block::BedHeadEast, true);
}

fn raid_bed_restart(resident: i32, x: i32, head: Block, mine_first: bool) {
    use rustcraft_survival::encounter::RaidView;
    let mut g = Game::new(39);
    g.life.rules.spawn_monsters = true;
    g.life.rules.advance_time = false;
    g.life.set_world_time(3000);
    for floor in -16..32 {
        for z in -16..32 {
            g.world.set(floor, 115, z, Block::Stone);
        }
    }
    raid_home(&mut g, resident, x, head);
    let foot = head.bed_partner([x, 116, 6]);
    let center = if mine_first {
        // The meeting point stays between the two original homes.
        raid_home(&mut g, 5, 8, Block::BedHeadEast);
        (x + 8) / 2
    } else {
        x
    };
    let player_x = if mine_first { 8.5 } else { 24.5 };
    g.player.relocate([player_x, 116., 8.5]);
    g.player.yaw = std::f32::consts::PI;
    g.actor.pack.items.belt[0] = stack(677, 1);
    g.press(0, Command::Use);
    g.wait(33);
    assert_eq!(g.actor.pack.items.belt[0], None);
    g.wait(600);
    let raid = |g: &Game| serde_json::to_value(&g.life).unwrap()["raids"][0].clone();
    let bar = |g: &Game| {
        g.life
            .encounter_view(&g.world, g.player.feet, &g.actor)
            .raid
    };
    assert_eq!(bar(&g), Some(RaidView::Ongoing(0)));
    if mine_first {
        raid_break_bed(&mut g, 8);
        assert_eq!(g.world.get(7, 116, 6), Block::Air);
        g.wait(1);
    }
    for wave in [0, 1] {
        if wave == 1 {
            g.wait(300 - raid(&g)["active_ticks"].as_u64().unwrap());
        }
        let before = raid(&g);
        assert_eq!(before["wave"], wave);
        assert_eq!(before["center"], serde_json::json!([center, 116, 6]));
        if wave == 1 {
            assert!(!before["members"].as_array().unwrap().is_empty());
        }
        g.reload();
        g.world.get(center, 116, 6);
        if mine_first {
            assert_eq!(g.world.loaded_block([x, 116, 6]), None);
            assert_eq!(
                g.world.loaded_block([x - 1, 116, 6]),
                Some(Block::BedFootEast)
            );
            assert!(g.world.loaded_block([resident, 116, 6]).is_some());
        } else {
            assert_eq!(g.world.loaded_block([x, 116, 6]), Some(head));
            assert_eq!(g.world.loaded_block([resident, 116, 6]), None);
            if let Some((p, _)) = foot {
                assert_eq!(g.world.loaded_block(p), None);
            }
        }
        g.wait(1);
        assert_eq!(raid(&g), before);
        g.reload();
        for x in [-6, 8, 23] {
            for z in [-6, 8, 23] {
                g.world.get(x, 115, z);
            }
        }
        if let Some((p, block)) = foot {
            assert_eq!(g.world.loaded_block(p), Some(block));
        }
        g.wait(1);
        let after = raid(&g);
        assert_eq!(
            after["active_ticks"],
            before["active_ticks"].as_u64().unwrap() + 1
        );
        assert_eq!(after["members"], before["members"]);
        assert!(matches!(bar(&g), Some(RaidView::Ongoing(_))));
    }

    // Actually remove the last claim. A pause cannot save this village.
    raid_break_bed(&mut g, x);
    if let Some((p, _)) = foot {
        assert_eq!(g.world.loaded_block(p), Some(Block::Air));
    }
    g.wait(1);
    assert!(matches!(bar(&g), Some(RaidView::Defeat(_))));
    g.reload();
    assert!(matches!(bar(&g), Some(RaidView::Defeat(_))));
}

fn raid_home(g: &mut Game, resident: i32, x: i32, head: Block) {
    for (x, z) in [
        (resident, 5),
        (resident, 7),
        (resident - 1, 6),
        (resident + 1, 6),
    ] {
        g.world.set(x, 116, z, Block::Stone);
    }
    g.world.set(resident, 118, 6, Block::Stone);
    g.world.set(x, 116, 6, head);
    let foot = head.bed_partner([x, 116, 6]);
    if let Some(([fx, fy, fz], block)) = foot {
        g.world.set(fx, fy, fz, block);
    }
    g.life.entity(
        [resident as f32 + 0.5, 116., 6.5],
        Body::Creature(Creature::Villager),
        20,
    );
}

fn raid_break_bed(g: &mut Game, x: i32) {
    g.player.relocate([x as f32 + 0.5, 116., 8.5]);
    g.player.yaw = 0.;
    g.player.pitch = -0.65;
    for _ in 0..30 {
        if g.press(0, Command::Attack).changed == Some([x, 116, 6]) {
            break;
        }
    }
    assert_eq!(g.world.get(x, 116, 6), Block::Air);
}
