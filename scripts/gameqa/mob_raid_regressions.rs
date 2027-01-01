#[test]
fn raid_regression_summoned_vex_pause_away_from_players_and_age_after_return() {
    let mut g = Game::new(64);
    g.life
        .entity([8.5, 116., 2.5], Body::Creature(Creature::Evoker), 1);
    let caster = g.life.entities[0].id;
    g.wait(18);
    g.reload();
    g.wait(1);
    assert_eq!(g.life.entities.len(), 4);

    // Remove the summoner and introduce a fourth, independent Vex with an egg.
    g.actor.pack.items.belt[1] = stack(276, 1);
    let home = g.player.feet;
    g.player.relocate([8.5, 116., 4.8]);
    face_mount(&mut g, caster, 1.3);
    g.press(1, Command::Attack);
    assert_eq!(g.actor.journal.kills, 1);
    assert!(
        g.life
            .entities
            .iter()
            .all(|e| e.id != caster || e.health == 0)
    );
    g.player.relocate(home);
    g.player.yaw = 0.;
    g.life.rules.spawn_monsters = true;
    g.actor.pack.items.belt[0] = Some(Stack {
        meta: 160,
        ..Stack::one(383)
    });
    g.player.pitch = -0.67;
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], None);
    g.life.rules.spawn_monsters = false;
    g.actor.mode = rustcraft_survival::progress::Mode::Creative;
    let egg = g.life.entities.last().unwrap().id;
    let timers = |g: &Game| {
        let save = serde_json::to_value(&g.life).unwrap();
        let mut clocks = vec![];
        for e in &g.life.entities {
            if matches!(e.body, Body::Creature(Creature::Vex)) {
                let life = &save["brains"][e.id.to_string()]["summoned"];
                if e.id == egg {
                    assert!(life.is_null());
                } else {
                    assert_eq!(life["caster"], caster);
                    clocks.push((life["ticks"].as_u64().unwrap(), e.id));
                }
            }
        }
        clocks.sort_unstable();
        clocks
    };
    let before = timers(&g);
    assert_eq!(before.len(), 3);
    let (first, id) = before[0];
    // Their first two active ticks elapsed during the attack and egg placement.
    assert!(before.iter().all(|&(t, _)| (598..=2378).contains(&t)));
    assert!(before.iter().all(|&(t, _)| t % 20 == 18));
    g.player.relocate([260.5, 116., 260.5]);
    g.wait(41);
    g.reload();
    assert_eq!(timers(&g), before);
    g.player.relocate(home);
    let health = |g: &Game, id| {
        g.life
            .entities
            .iter()
            .find(|e| e.id == id && matches!(e.body, Body::Creature(Creature::Vex)))
            .unwrap()
            .health
    };
    // Keep their flight paths streamed while timing active turns.
    for i in 1..=first + 20 {
        if i == first {
            g.reload();
            assert_eq!(timers(&g)[0], (1, id));
        }
        for e in &g.life.entities {
            if matches!(e.body, Body::Creature(Creature::Vex)) {
                g.world.column(rustcraft_voxel::ChunkPos::at(
                    e.at[0].floor() as i32,
                    e.at[2].floor() as i32,
                ));
            }
        }
        g.wait(1);
        assert_eq!(
            health(&g, id),
            if i < first {
                14
            } else if i < first + 20 {
                13
            } else {
                12
            }
        );
        assert_eq!(health(&g, egg), 14);
    }
}

#[test]
fn raid_regression_fangs_lose_alliance_after_the_caster_dies() {
    for (tick, ally_hp) in [(41, 20), (42, 14)] {
        let mut g = Game::new(64);
        for z in 13..=24 {
            g.world.set(8, 115, z, Block::Stone);
            for y in 116..120 {
                g.world.set(8, y, z, Block::Air);
            }
        }
        g.life
            .entity([8.5, 116., 2.5], Body::Creature(Creature::Evoker), 1);
        let caster = g.life.entities[0].id;
        // Nearby helpers rule out another summon at spell selection.
        for _ in 0..8 {
            g.life
                .entity([0.5, 116., 2.5], Body::Creature(Creature::Vex), 14);
        }
        g.wait(21);
        g.actor.pack.items.belt[0] = stack(276, 1);
        g.player.relocate([8.5, 116., 4.8]);
        face_mount(&mut g, caster, 1.3);
        g.press(0, Command::Attack);
        assert_eq!(g.actor.journal.kills, 1);
        g.reload();
        g.wait(tick - 23);
        assert!(!g.life.entities.iter().any(|e| e.id == caster));

        // Neighboring teeth in one cast straddle the end of ally protection.
        let at = [8.5, 116., 3.75 + 1.25 * (tick as f32 - 27.)];
        for kind in [Creature::Cow, Creature::Pillager] {
            g.life.entity(at, Body::Creature(kind), 20);
        }
        g.reload();
        g.wait(1);
        for (kind, hp) in [(Creature::Cow, 14), (Creature::Pillager, ally_hp)] {
            let target = g
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(k) if k == kind))
                .unwrap();
            assert_eq!(target.health, hp, "{kind:?} at tick {tick}");
        }
    }
}

#[test]
fn raid_regression_hut_witch_retries_obstruction_and_stays_unique() {
    for (blocked, enabled) in [(false, true), (true, true), (false, false)] {
        let mut g = swamp_cat_game();
        g.life.rules.spawn_animals = false;
        g.life.rules.spawn_monsters = enabled;
        if blocked {
            g.world.set(-2969, 67, 1048, Block::Glass);
        }
        let witches = |g: &Game| {
            g.life
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Witch)))
                .map(|e| (e.id, e.health))
                .collect::<Vec<_>>()
        };
        g.wait(1);
        let initial = witches(&g);
        assert_eq!(initial.len(), usize::from(enabled && !blocked));
        g.reload();
        g.world.set(-2969, 67, 1048, Block::Air);
        g.life.rules.spawn_monsters = true;
        g.wait(19);
        let residents = witches(&g);
        assert_eq!(residents.len(), 1);
        assert_eq!(residents[0].1, 26);
        if enabled && !blocked {
            assert_eq!(residents, initial);
        }
        g.reload();
        g.world.get(-2969, 66, 1048);
        g.wait(20);
        assert_eq!(witches(&g), residents);
        for eye in [g.player.feet, [-2965., 66., 1048.]] {
            assert_eq!(
                g.life
                    .visible(eye)
                    .iter()
                    .filter(|e| e.id == residents[0].0)
                    .count(),
                1
            );
        }
    }
}

#[test]
fn raid_regression_wild_witch_requires_darkness_and_hostile_spawns() {
    let mut g = Game::new(64);
    for x in 5..=7 {
        for z in -1..=1 {
            g.world.column(rustcraft_voxel::ChunkPos { x, z });
        }
    }
    // Leave a single possible floor at the witch's surface draw.
    // The generated caves below it are also valid land candidates.
    for y in g.world.min_y()..89 {
        g.world.set(103, y, 12, Block::Stone);
    }
    let witch = |g: &Game| {
        g.life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Creature(Creature::Witch)))
            .map(|e| (e.id, e.health, e.at))
    };
    for (enabled, night) in [(false, true), (true, false), (true, true)] {
        g.life = Life::default();
        g.life.rules.spawn_animals = false;
        g.life.rules.spawn_monsters = enabled;
        g.life.time = 158;
        g.life.set_world_time(if night { 17998 } else { 5998 });
        g.wait(1);
        assert_eq!(witch(&g), None);
        g.wait(1);
        if enabled && night {
            let (id, hp, at) = witch(&g).unwrap();
            assert_eq!((hp, at), (26, [103.5, 90., 12.5]));
            g.reload();
            assert_eq!(witch(&g), Some((id, hp, at)));
        } else {
            assert_eq!(witch(&g), None);
        }
    }
}

#[test]
fn raid_regression_cage_switches_families_and_ignores_duplicate_eggs() {
    let mut g = Game::new(335);
    let pos = [10, 116, 8];
    g.world.set(10, 116, 8, Block::EmptySpawner);
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    g.player.pitch = -0.5;
    for meta in [
        90, 132, 136, 145, 160, 166, 171, 172, 181, 190, 191, 100, 124, 90,
    ] {
        let egg = Stack {
            meta,
            ..Stack::one(383)
        };
        g.actor.pack.items.belt[0] = Some(Stack { count: 2, ..egg });
        assert_eq!(g.press(0, Command::Use).changed, Some(pos));
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        g.reload();
        let block = g.world.get(10, 116, 8);
        if meta == 191 {
            assert_eq!(block, Block::EmptySpawner);
            assert!(g.life.configured_egg(pos, block).is_none());
        } else {
            assert_eq!(
                g.life.configured_egg(pos, block).map(|e| u64::from(e.meta)),
                Some(meta)
            );
        }
        assert_eq!(g.press(0, Command::Use).changed, None);
        assert_eq!(g.actor.pack.items.belt[0], Some(egg));
        assert!(g.life.entities.is_empty());
    }
}

fn raid_regression_village() -> Game {
    let mut g = village_trade_stall(Block::BrewingStand);
    g.world.set(7, 116, 7, Block::Bed);
    g.life.rules.spawn_monsters = true;
    g
}

#[test]
fn raid_regression_omen_uses_the_saved_difficulty_once() {
    use rustcraft_survival::{Difficulty, encounter::RaidView};
    for (difficulty, groups) in [
        (Difficulty::Peaceful, 0),
        (Difficulty::Easy, 3),
        (Difficulty::Normal, 5),
        (Difficulty::Hard, 7),
    ] {
        let mut g = raid_regression_village();
        g.life.rules.difficulty = difficulty;
        // Face away from the cleric so Use starts drinking.
        g.player.yaw = std::f32::consts::PI;
        g.actor.pack.items.belt[0] = stack(677, 1);
        g.press(0, Command::Use);
        g.wait(33);
        assert_eq!(g.actor.pack.items.belt[0], None);
        g.reload();
        assert_eq!(g.world.get(7, 116, 7), Block::Bed);
        g.wait(599);
        let bar = |g: &Game| {
            g.life
                .encounter_view(&g.world, g.player.feet, &g.actor)
                .raid
        };
        assert_eq!(bar(&g), None);
        g.reload();
        g.world.get(7, 116, 7);
        g.wait(1);
        assert_eq!(bar(&g), (groups > 0).then_some(RaidView::Ongoing(0)));
        g.reload();
        g.world.get(7, 116, 7);
        g.wait(1);
        let save = serde_json::to_value(&g.life).unwrap();
        let raids = save["raids"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        assert_eq!(raids.len(), usize::from(groups > 0));
        if groups > 0 {
            assert_eq!(raids[0]["groups"], groups);
            assert_eq!(raids[0]["cooldown"], 299);
        }
    }
}

#[test]
fn raid_regression_last_pair_earns_only_the_contributor_a_discount() {
    use rustcraft_survival::encounter::RaidView;
    let mut g = raid_regression_village();
    let owner = g.actor.owner;
    let mut guest = g.actor.clone();
    guest.owner += 1;
    guest.pack.items.belt[1] = stack(367, 23);
    g.actor.pack.items.belt[1] = stack(367, 22);
    g.actor.pack.items.belt[2] = stack(367, 23);
    // Load a final wave with just its wounded mount and rider remaining.
    g.life
        .entity([4.5, 116., 4.5], Body::Creature(Creature::Ravager), 1);
    let mount = g.life.entities.last().unwrap().id;
    g.life.entity(
        [4.5, 117.6625, 4.4375],
        Body::Creature(Creature::Pillager),
        1,
    );
    let rider = g.life.entities.last().unwrap().id;
    let mut save = serde_json::to_value(&g.life).unwrap();
    save["jockeys"] = serde_json::json!([{"mount": mount, "rider": rider}]);
    save["raids"] = serde_json::json!([{
        "center": [8, 116, 8], "level": 1, "groups": 5, "wave": 5, "cooldown": 0,
        "members": [mount, rider], "total_health": 124
    }]);
    g.life = serde_json::from_value(save).unwrap();
    g.actor.pack.items.belt[0] = stack(276, 1);
    g.player.relocate([4.5, 116., 7.]);
    g.reload();
    g.world.get(7, 116, 7);
    assert_eq!(
        g.life
            .horse_view(g.player.feet, &g.life.visible(g.player.feet), &g.actor, [])
            .jockeys
            .len(),
        1
    );
    face_mount(&mut g, mount, 0.75);
    g.press(0, Command::Attack);
    assert_eq!(g.actor.journal.kills, 1);
    g.reload();
    g.world.get(7, 116, 7);
    g.wait(1);
    assert!(
        g.life
            .horse_view(g.player.feet, &g.life.visible(g.player.feet), &g.actor, [])
            .jockeys
            .is_empty()
    );
    assert_eq!(
        serde_json::to_value(&g.life).unwrap()["raids"][0]["members"],
        serde_json::json!([rider])
    );
    face_mount(&mut g, rider, 1.3);
    g.press(0, Command::Attack);
    assert_eq!(g.actor.journal.kills, 2);
    g.reload();
    g.world.get(7, 116, 7);
    g.wait(40);
    let bar = |g: &Game, a: &Explorer| g.life.encounter_view(&g.world, g.player.feet, a).raid;
    assert_eq!(bar(&g, &g.actor), Some(RaidView::Ongoing(0)));
    g.reload();
    g.world.get(7, 116, 7);
    g.wait(1);
    g.reload();
    g.world.get(7, 116, 7);
    for actor in [&g.actor, &guest] {
        assert_eq!(bar(&g, actor), Some(RaidView::Victory));
    }
    g.player.relocate([8.5, 116., 8.5]);
    g.player.yaw = 0.;
    g.player.pitch = -0.22;
    assert_eq!(village_price_of_flesh(&g, 1, owner), (23, false));
    assert_eq!(village_price_of_flesh(&g, 1, guest.owner), (32, false));
    // Neither the visitor nor the hero short one item can pay the hero price.
    std::mem::swap(&mut g.actor, &mut guest);
    g.press(1, Command::Use);
    assert_eq!(g.actor.pack.items.belt[1], stack(367, 23));
    std::mem::swap(&mut g.actor, &mut guest);
    g.press(1, Command::Use);
    assert_eq!(g.actor.pack.items.belt[1], stack(367, 22));
    g.press(2, Command::Use);
    assert_eq!(g.actor.pack.items.belt[2], stack(388, 1));
}
