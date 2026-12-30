use super::*;

const SEED: u64 = 3905553;
const CITY: Cell = [-936, 64, -1192];

fn reload(l: Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap()
}

fn residents(l: &Life) -> impl Iterator<Item = &Entity> {
    l.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::Shulker)))
}

#[test]
fn ship_and_tower_sites_attach_across_columns_in_all_four_turns() {
    // Known starts, first the four ships then the four fat towers.
    for (i, (x, z)) in [
        (-600, 2040),
        (-936, -1192),
        (-1208, 424),
        (-1208, 1064),
        (-904, -1544),
        (-936, 1304),
        (-1208, -1864),
        (-1208, 2040),
    ]
    .into_iter()
    .enumerate()
    {
        let mut w = World::with_generator(SEED, Generator::FurnishedEnd);
        let mut l = Life::default();
        let site = structures::sites_in(w.generator(), w.seed(), ChunkPos::at(x, z))
            .into_iter()
            .find(|s| s.origin == [x, 64, z])
            .unwrap();
        let points = site.sentries();
        let (dx, dz) = [(-8, 4), (-4, -8), (8, -4), (4, 8)][i % 4];
        assert_eq!(points[0], [x + dx, 66, z + dz]);
        assert_eq!(points.len(), if i < 4 { 8 } else { 9 });
        assert!(
            points
                .iter()
                .any(|&[a, _, b]| ChunkPos::at(a, b) != ChunkPos::at(x, z))
        );
        assert!(w.loaded(ChunkPos::at(x, z)).is_none());
        let feet = base(site.origin);
        l.tick(&mut w, &[feet, feet]);
        if i < 4 {
            let (p, normal) = site.ship_frame().unwrap();
            let f = l.furnishings.frames.get(&p).expect("ship marker");
            assert_eq!((f.normal, f.item), (normal, Some(Stack::one(842))));
        } else {
            assert!(site.ship_frame().is_none());
            assert!(l.furnishings.frames.is_empty());
        }
        assert_eq!(
            residents(&l).count(),
            points.len(),
            "{site:?} {points:?} {:?}",
            l.sentries
        );
        for e in residents(&l) {
            let p = cell(e.at);
            assert_eq!(e.health, 30);
            assert!(points.contains(&p));
            assert_eq!(
                l.attachment(&mut w, p, &[], Some(e.id)),
                Some(e.form.shell().face)
            );
            assert_eq!(w.edited_block(p), None);
        }
        if i == 1 {
            // The ship's upper stair has a full top surface.
            assert_eq!(points[6], [-949, 78, -1176]);
            assert_eq!(
                Life::default().attachment(&mut w, points[6], &[], None),
                Some(0)
            );
        }
    }
}

#[test]
fn edited_and_legacy_sites_never_spawn_in_blocked_cells() {
    let p @ [x, y, z] = [-940, 66, -1200];
    for g in [
        Generator::NaturalEnd,
        Generator::TallEnd,
        Generator::FurnishedEnd,
        Generator::CURRENT.end(),
        Generator::WILDERNESS.end(),
    ] {
        let mut w = World::with_generator(SEED, g);
        let mut l = Life::default();
        w.set(x, y, z, Block::Stone);
        l.tick(&mut w, &[base(CITY)]);
        assert_eq!(at(&mut w, p), Block::Stone);
        assert!(!l.sentries.occupied.contains(&p));
        assert_eq!(
            residents(&l).count(),
            if g == Generator::FurnishedEnd || g == Generator::CURRENT.end() {
                7
            } else {
                0
            }
        );
    }
}

fn aim(feet: Point, direction: Point) -> Aim {
    Aim {
        feet,
        direction,
        slot: 0,
        hit: None,
        can_place: false,
    }
}

#[test]
fn peaceful_city_can_be_cleared_once_and_yields_real_crafting_material() {
    let mut w = World::with_generator(SEED, Generator::FurnishedEnd);
    let mut l = Life::default();
    let mut a = Explorer::default();
    l.rules.difficulty = Difficulty::Peaceful;
    a.pack.items.belt[0] = Some(Stack::one(276));
    for _ in 0..25 {
        l.tick(&mut w, &[base(CITY)]);
    }
    assert_eq!(residents(&l).count(), 8);
    assert!(residents(&l).all(|e| e.closed_shell()));
    assert!(l.sentries.targets.is_empty());
    let aim = aim(base(CITY), [1., 0., 0.]);
    // Select the residents directly but use the normal weapon, recovery,
    // defeat, pickup and crafting paths.
    while let Some(i) = l.entities.iter().position(|e| e.closed_shell()) {
        let hp = l.entities[i].health;
        let start = l.entities[i].at;
        assert!(l.attack(&mut w, aim, 276, &mut a, i));
        if let Some(e) = l
            .entities
            .get(i)
            .filter(|e| e.at == start && e.closed_shell())
        {
            assert!(e.health < hp);
        }
        l.time += 10;
    }
    assert_eq!(a.journal.kills, 8);
    let mut shells = 0;
    while let Some(e) = l
        .entities
        .iter_mut()
        .find(|e| matches!(e.body, Body::Drop(Stack { id: 683, .. })))
    {
        e.age = 40;
        let p = e.at;
        l.collect_drops(&mut a, p);
        shells += 1;
        assert!(shells <= 8);
    }
    assert!(shells >= 2, "{shells}");
    for index in [0, 6] {
        a.pack.grid.slots[index] = crate::inventory::take_one(&mut a.pack.items.belt[1]);
    }
    a.pack.grid.slots[3] = Some(Stack::one(54));
    assert_eq!(
        a.pack.grid.collect(true, &mut a.pack.items),
        Some(Stack::one(4337))
    );
    let mut save = Vec::new();
    w.snapshot().write_to(&mut save).unwrap();
    let mut w = World::from_bytes(&save).unwrap();
    let mut l = reload(l);
    for _ in 0..40 {
        l.tick(&mut w, &[base(CITY)]);
    }
    assert_eq!(l.sentries.occupied.len(), 8);
    assert_eq!(residents(&l).count(), 0);
}

#[test]
fn two_generated_wall_sentries_supply_a_survival_box_at_a_placed_table() {
    use crate::Slot::{Belt, CraftResult, Grid};
    use rustcraft_voxel::player::standing_on;

    fn advance(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player, ticks: u64) {
        for _ in 0..ticks {
            l.tick_players(w, [(&*a, p)]);
            l.tick_actor(w, a, p.feet, false);
            assert!(a.vitals.health > 0);
        }
    }

    fn act(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player, command: Command) {
        advance(l, w, a, p, 1);
        let target = crate::placement::target(w, p, a.pack.items.belt[p.slot]);
        let aim = Aim {
            feet: p.feet,
            direction: p.forward().into(),
            slot: p.slot,
            hit: target.map(|t| t.hit),
            can_place: target.is_some_and(|t| t.clear_of(p)),
        };
        l.act_from(w, a, aim, false, Some(command), Some(p));
    }

    let mut w = World::with_generator(SEED, Generator::FurnishedEnd);
    let mut l = Life::default();
    l.rules.difficulty = Difficulty::Peaceful;
    let mut a = Explorer::default();
    assert_eq!(a.mode, crate::progress::Mode::Survival);
    let mut sword = Stack::one(663);
    let mut spells = crate::enchant::Enchantments::default();
    spells.add(16, 2);
    sword.enchant(spells);
    a.pack.items.belt[0] = Some(sword);
    a.pack.items.belt[1] = Some(Stack {
        count: 8,
        ..Stack::one(5)
    });
    a.pack.items.belt[2] = Some(Stack::one(58));
    let mut p = Player::new(SEED);
    p.yaw = std::f32::consts::FRAC_PI_2;

    // A recharged Sharpness II sword deals four through the closed shell.
    // Eight hits twelve ticks apart preserve the seeded drops at 105 and 220.
    let loose = |l: &Life| {
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(683)))
            .count()
    };
    for (z, count) in [(-1200, 1u8), (-1197, 2)] {
        p.feet = standing_on(&mut w, [-942, 64, z]).unwrap();
        advance(&mut l, &mut w, &mut a, &p, 9);
        let wall = base([-940, 66, z]);
        assert!(residents(&l).any(|e| e.at == wall));
        for _ in 0..8 {
            advance(&mut l, &mut w, &mut a, &p, 11);
            act(&mut l, &mut w, &mut a, &p, Command::Attack);
        }
        assert!(!residents(&l).any(|e| e.at == wall));
        assert_eq!(a.journal.kills, u32::from(count));
        assert_eq!(loose(&l), 1);

        p.feet = standing_on(&mut w, [-941, 64, z]).unwrap();
        advance(&mut l, &mut w, &mut a, &p, 9);
        assert_eq!(loose(&l), 1);
        advance(&mut l, &mut w, &mut a, &p, 1);
        assert_eq!(loose(&l), 0);
        assert_eq!(
            a.pack.items.belt[3],
            Some(Stack {
                count,
                ..Stack::one(683)
            })
        );
    }

    p.slot = 2;
    p.yaw = 0.;
    p.pitch = -std::f32::consts::FRAC_PI_4;
    act(&mut l, &mut w, &mut a, &p, Command::Use);
    act(&mut l, &mut w, &mut a, &p, Command::Use);
    assert_eq!(a.station, Station::Table([-941, 65, -1199]));
    let mut click =
        |a: &mut Explorer, slot, right| act(&mut l, &mut w, a, &p, Command::Click(slot, right));
    click(&mut a, Belt(1), false);
    for slot in [0, 1, 2, 3, 5, 6, 7, 8] {
        click(&mut a, Grid(slot), true);
    }
    click(&mut a, CraftResult, false);
    assert_eq!(a.pack.items.belt[1], Some(Stack::one(54)));
    click(&mut a, Belt(3), false);
    click(&mut a, Grid(0), true);
    click(&mut a, Grid(6), false);
    click(&mut a, Belt(1), false);
    click(&mut a, Grid(3), false);
    click(&mut a, CraftResult, false);
    assert_eq!(a.pack.items.belt[1], Some(Stack::one(4337)));
    assert!(a.pack.items.belt[2..].iter().all(Option::is_none));
    assert!(a.pack.grid.slots.iter().all(Option::is_none));
    assert_eq!(a.pack.cursor, None);
}

#[test]
fn looting_changes_only_the_single_shell_probability() {
    let mut l = Life::default();
    l.spawn_creature([0.; 3], Creature::Shulker);
    let mut e = l.entities.pop().unwrap();
    for level in [0, 1, 2, 3, 255] {
        let mut successes = 0;
        for id in 1..=8192 {
            e.id = id;
            l.creature_loot(&e, level);
            if let Some(drop) = l.entities.pop() {
                assert!(matches!(
                    drop.body,
                    Body::Drop(Stack {
                        id: 683,
                        count: 1,
                        meta: 0
                    })
                ));
                successes += 1;
            }
            assert!(l.entities.is_empty());
        }
        let expected = 512 * (8 + i32::from(level.min(3)));
        assert!((successes - expected).abs() < 150, "{level} {successes}");
    }
}

const FEET: Point = [0.5, 198., 0.5];
const TARGET: Point = [5.5, 198., 0.5];

fn guard() -> (Life, World) {
    let mut w = World::with_generator(1, Generator::FurnishedEnd);
    w.set(0, 197, 0, Block::PurpurBlock);
    let mut l = Life::default();
    l.spawn_creature(FEET, Creature::Shulker);
    (l, w)
}

#[test]
fn a_lethal_shulker_bullet_can_finish_a_distant_hunters_skeleton() {
    use crate::progress::Goal;
    for (age, distance, earns) in [(99, 50., true), (99, 49., false), (100, 50., false)] {
        let (mut l, mut w) = guard();
        l.time = 200;
        let mut hunter = Explorer {
            owner: 17,
            ..Default::default()
        };
        let mut p = Player::new(1);
        let victim = [3.5, 198., 0.5];
        p.feet = [victim[0], victim[1], victim[2] + distance];
        l.entity(victim, Body::Creature(Creature::Skeleton), 1);
        let id = l.next_id;
        l.recent_hits
            .credit(id, l.time - age, hunter.owner, true, false);
        let target = Observer::at(TARGET);
        l.launch_bullet(above(victim, 0.7), target);
        l.entities.last_mut().unwrap().age = 12;
        l.shulker_bullets(&mut w, &[Observer::new(&hunter, &p), target]);
        assert_eq!(l.entities.iter().find(|e| e.id == id).unwrap().health, 0);
        l.deliver_progress(&mut hunter);
        assert_eq!(hunter.journal.has(Goal::Snipe), earns);
        assert!(!hunter.journal.has(Goal::ShootArrow));
        hunter.gear.assert_xp(if earns { 50 } else { 0 });
    }
}

#[test]
fn sentry_preserves_shell_color_when_opening_and_reloading() {
    let (mut l, mut w) = guard();
    for color in 0..16 {
        let closed = ShulkerShell {
            dye: Some(color),
            ..Default::default()
        };
        l.entities[0].form = Form::Shulker(closed);
        assert!(l.entities[0].closed_shell());
        l.tick(&mut w, &[TARGET]);
        let loaded = reload(l);
        assert_eq!(
            loaded.entities[0].form.shell(),
            ShulkerShell {
                open: true,
                ..closed
            }
        );
        assert_eq!(loaded.entities[0].lid(), Some(above(FEET, 1.)));
        l = loaded;
    }
}

#[test]
fn shell_stays_attached_and_rejects_closed_arrow_hits() {
    let (mut l, mut w) = guard();
    let mut a = Explorer::default();
    let aim = aim(TARGET, [-1., 0., 0.]);
    assert!(l.attack(&mut w, aim, 276, &mut a, 0));
    let protected = 30 - l.entities[0].health;
    assert_eq!(l.entities[0].at, FEET);
    assert!(
        l.creature_target(above(TARGET, 1.6), aim.direction, 6.)
            .is_none()
    );
    l.time += 10;
    let arrow = l.throw_item([1.5, 198.5, 0.5], aim.direction, 262, Some(99));
    l.tick(&mut w, &[TARGET]);
    assert_eq!(l.entities[0].health, 30 - protected);
    assert!(l.entities.iter().any(|e| e.id == arrow
        && e.at[0] > 1.
        && matches!(e.body,Body::Thrown {velocity,..} if velocity[0]>0.)));
    assert!(!l.entities[0].closed_shell());
    assert!(
        l.creature_target([3., 199.6, 0.5], aim.direction, 4.)
            .is_some()
    );
    assert!(l.attack(&mut w, aim, 276, &mut a, 0));
    let unprotected = 30 - protected - l.entities[0].health;
    assert!(unprotected > protected);
    l.time += 10;
    l.throw_item([1.5, 199.5, 0.5], aim.direction, 262, Some(99));
    l.tick(&mut w, &[TARGET]);
    assert!(l.entities[0].health < 30 - protected - unprotected);
    assert_eq!(l.entities[0].at, FEET);
}

#[test]
fn guided_projectile_persists_tracks_and_hits_once_on_each_difficulty() {
    for (difficulty, damage) in [
        (Difficulty::Easy, 3),
        (Difficulty::Normal, 4),
        (Difficulty::Hard, 6),
    ] {
        let (mut l, mut w) = guard();
        l.rules.difficulty = difficulty;
        for _ in 0..21 {
            l.tick(&mut w, &[TARGET]);
        }
        assert_eq!(l.sentries.targets.len(), 1);
        let mut l = reload(l);
        let mut actor = Explorer::default();
        let moved = [5.5, 198., 2.5];
        for _ in 0..45 {
            l.tick(&mut w, &[moved]);
            l.tick_actor(&mut w, &mut actor, moved, false);
            if actor.vitals.health < 20 {
                break;
            }
        }
        assert_eq!(actor.vitals.health, 20 - damage);
        assert!(
            actor
                .gear
                .effects
                .iter()
                .any(|d| d.effect == crate::alchemy::Effect::Levitation
                    && d.ticks == 200
                    && d.amplifier == 0)
        );
        let mut other = Explorer::default();
        l.tick_actor(&mut w, &mut other, moved, false);
        assert_eq!(other.vitals.health, 20);
    }
}

#[test]
fn a_shulker_bullet_can_finish_an_injured_creature_without_a_player_catalyst_award() {
    use crate::progress::Goal;
    let (mut l, mut w) = guard();
    let pos = [3.5, 198., 0.5];
    let target = Observer::at(TARGET);
    w.set(3, 197, 0, Block::SculkCatalyst);
    l.entity(pos, Body::Creature(Creature::Creeper), 4);
    let victim = l.next_id;
    l.recent_hits.credit(victim, l.time, 19, true, false);
    l.time += 11;
    l.launch_bullet(above(pos, 0.9), target);
    l.shulker_bullets(&mut w, &[target]);
    let e = l.entities.remove(1);
    assert_eq!((e.id, e.health), (victim, 0));
    l.finish_creature(&mut w, e, 0);
    let mut actor = Explorer {
        owner: 19,
        ..Default::default()
    };
    l.deliver_progress(&mut actor);
    assert!(actor.journal.has(Goal::Enemy));
    assert!(!actor.journal.has(Goal::SculkKill));
}

#[test]
fn bullets_can_be_intercepted_blocked_by_cover_or_resisted() {
    let (mut l, mut w) = guard();
    let shot = [3.5, 199.5, 0.5];
    let target = Observer::at(TARGET);
    let aim = aim(TARGET, [-1., 0., 0.]);
    l.launch_bullet(shot, target);
    let (i, _) = l
        .creature_target(above(TARGET, 1.5), aim.direction, 4.)
        .unwrap();
    assert!(l.attack(&mut w, aim, 0, &mut Explorer::default(), i));
    assert!(l.sentries.targets.is_empty());
    assert_eq!(l.entities.len(), 1);

    l.launch_bullet(shot, target);
    l.throw_item([4., 199.5, 0.5], aim.direction, 262, Some(99));
    l.tick(&mut w, &[TARGET]);
    assert!(l.sentries.targets.is_empty());

    w.set(4, 199, 0, Block::Stone);
    l.launch_bullet(shot, target);
    for _ in 0..8 {
        l.tick(&mut w, &[TARGET]);
    }
    assert!(l.sentries.targets.is_empty());
    // Close the line of sight below the impact as well.
    w.set(4, 198, 0, Block::Stone);
    for _ in 0..30 {
        l.tick(&mut w, &[TARGET]);
    }
    assert!(l.sentries.targets.is_empty());
    assert!(l.entities[0].closed_shell());

    let mut actor = Explorer::default();
    assert!(actor.apply_hit(5, 4, true));
    l.launch_bullet(above(TARGET, 0.9), target);
    l.tick_actor(&mut w, &mut actor, TARGET, false);
    assert_eq!(actor.vitals.health, 15);
    assert!(
        actor
            .gear
            .active(crate::alchemy::Effect::Levitation)
            .is_none()
    );
}

fn terraces(w: &mut World, block: Block) {
    for x in -10..=10 {
        for z in -10..=10 {
            for y in (188..=206).step_by(3) {
                w.set(x, y, z, block);
            }
        }
    }
}

#[test]
fn a_returning_bullet_can_leave_a_new_resident_with_only_the_old_shell_color() {
    let (mut initial, mut w) = guard();
    terraces(&mut w, Block::PurpurBlock);
    let old = initial.entities[0].id;
    let shell = ShulkerShell {
        face: 0,
        open: true,
        dye: Some(11),
    };
    initial.entities[0].form = Form::Shulker(shell);
    initial.names.insert(old, "Pebble".into());
    initial.launch_bullet(above(FEET, 0.7), Observer::at(TARGET));
    initial.entities.last_mut().unwrap().age = 12;
    let mut moved = 0;
    for time in 1..=64 {
        let mut l = initial.clone();
        l.time = time;
        if time % 2 == 0 {
            l = reload(l);
        }
        l.shulker_bullets(&mut w, &[Observer::at(TARGET)]);
        let parent = &l.entities[0];
        assert_eq!((parent.id, parent.health), (old, 26));
        assert_eq!(parent.form.shell().dye, shell.dye);
        if parent.at == FEET {
            assert_eq!(residents(&l).count(), 1);
            continue;
        }
        moved += 1;
        assert!(parent.closed_shell());
        assert_eq!(residents(&l).count(), 2);
        let child = residents(&l).find(|e| e.id != old).unwrap();
        assert_eq!((child.at, child.age, child.health), (FEET, 0, 30));
        assert!(child.closed_shell());
        assert_eq!(child.form.shell().dye, shell.dye);
        assert!(!l.names.contains_key(&child.id));
        assert!(l.names.contains_key(&old));
        assert_eq!(residents(&reload(l)).count(), 2);
    }
    assert!(moved > 32, "only {moved} relocations");
}

#[test]
fn a_shot_clears_its_source_then_can_hit_it_on_the_way_back() {
    let (mut l, mut w) = guard();
    for _ in 0..20 {
        l.tick(&mut w, &[TARGET]);
    }
    let shot = l.entities.last().unwrap().id;
    let id = l.entities[0].id;
    assert_eq!(l.sentries.launching.as_ref().unwrap().get(&shot), Some(&id));
    let mut old = l.clone();
    old.sentries.launching = None;
    let mut old = reload(old);
    old.tick(&mut w, &[TARGET]);
    assert_eq!(old.sentries.launching, l.sentries.launching);
    assert_eq!(old.entities[0].health, 30);
    let mut l = reload(l);
    for _ in 0..12 {
        l.tick(&mut w, &[TARGET]);
        if l.sentries.launching.as_ref().unwrap().is_empty() {
            break;
        }
    }
    assert!(l.sentries.launching.as_ref().unwrap().is_empty() && l.sentries.tracks(shot));
    assert_eq!(l.entities[0].health, 30);
    let mut l = reload(l);
    for _ in 0..25 {
        l.tick(&mut w, &[[-5.5, 198., 0.5]]);
        if !l.sentries.tracks(shot) {
            break;
        }
    }
    assert_eq!(l.entities[0].health, 26);
    assert!(!l.sentries.tracks(shot));
}

#[test]
fn a_fresh_shot_can_strike_another_guards_lid_but_never_duplicates_a_fatal_hit() {
    let (mut l, mut w) = guard();
    l.entities[0].form = Form::Shulker(ShulkerShell {
        open: true,
        ..Default::default()
    });
    l.entities[0].health = 4;
    l.spawn_creature([1.5, 198., 0.5], Creature::Shulker);
    l.launch_bullet(above(FEET, 1.6), Observer::at(TARGET));
    l.sentries
        .launching
        .get_or_insert_default()
        .insert(l.next_id, l.entities[1].id);
    l.shulker_bullets(&mut w, &[Observer::at(TARGET)]);
    assert_eq!(l.entities[0].health, 0);
    assert_eq!(residents(&l).count(), 2);
    assert!(l.sentries.launching.as_ref().unwrap().is_empty());
    assert!(l.sentries.targets.is_empty());
}

#[test]
fn crowded_shells_move_but_lose_one_chance_in_five_per_live_neighbor() {
    let (mut baseline, mut w) = guard();
    terraces(&mut w, Block::PurpurBlock);
    baseline.entities[0].form = Form::Shulker(ShulkerShell {
        open: true,
        ..Default::default()
    });
    // Touching at x=9 is outside. A dead neighbor never counts.
    baseline.spawn_creature(base([9, 198, 0]), Creature::Shulker);
    baseline.entity(base([1, 198, 0]), Body::Creature(Creature::Shulker), 0);
    for neighbors in 0..=5 {
        let mut moved = 0;
        let mut copied = 0i32;
        for time in 1..=384 {
            let mut l = baseline.clone();
            l.time = time;
            l.shell_hit(&mut w, &[], 0, 3);
            if l.entities[0].at != FEET {
                moved += 1
            }
            if l.entities.len() > baseline.entities.len() {
                copied += 1
            }
        }
        assert!(moved > 300);
        let expected = moved * (5 - neighbors) / 5;
        let tolerance = if neighbors == 0 || neighbors == 5 {
            0
        } else {
            32
        };
        assert!(
            (copied - expected).abs() <= tolerance,
            "{neighbors}: {copied}/{moved}"
        );
        // At y=9 the neighbor intersects only the old open lid's inflated volume.
        baseline.spawn_creature(base([neighbors, 207, 0]), Creature::Shulker);
    }
}

#[test]
fn closed_shells_only_escape_below_half_and_never_split_or_choose_bedrock() {
    let (baseline, mut w) = guard();
    for (health, material) in [
        (15, Block::PurpurBlock),
        (14, Block::PurpurBlock),
        (14, Block::Bedrock),
    ] {
        terraces(&mut w, material);
        let columns = w.loaded_count();
        let mut moved = 0;
        for time in 1..=256 {
            let mut l = baseline.clone();
            l.entities[0].health = health;
            l.time = time;
            l.shell_hit(&mut w, &[], 0, 2);
            assert_eq!(residents(&l).count(), 1);
            if l.entities[0].at != FEET {
                moved += 1
            }
        }
        assert_eq!(w.loaded_count(), columns);
        if health == 14 && material == Block::PurpurBlock {
            assert!((38..=86).contains(&moved), "{moved}");
        } else {
            assert_eq!(moved, 0);
        }
    }
}

#[test]
fn a_lost_support_forces_relocation_and_keeps_the_same_resident() {
    let (mut l, mut w) = guard();
    for x in -8..=8 {
        for z in -8..=8 {
            w.set(x, 197, z, Block::PurpurBlock);
        }
    }
    w.set(0, 197, 0, Block::Air);
    let id = l.entities[0].id;
    for _ in 0..100 {
        l.tick(&mut w, &[TARGET]);
        if l.entities[0].at != FEET {
            break;
        }
    }
    let e = &l.entities[0];
    assert_eq!(e.id, id);
    assert_ne!(e.at, FEET);
    assert_eq!(
        l.attachment(&mut w, cell(e.at), &[], Some(e.id)),
        Some(e.form.shell().face)
    );
}

#[test]
fn a_generated_wall_sentry_is_in_reach_and_survivors_keep_their_ids() {
    let mut w = World::with_generator(SEED, Generator::FurnishedEnd);
    let mut l = Life::default();
    l.rules.difficulty = Difficulty::Peaceful;
    let mut player = rustcraft_voxel::player::Player::new(SEED);
    player.feet = base([-942, 65, -1200]);
    player.yaw = std::f32::consts::FRAC_PI_2;
    player.pitch = 0.;
    assert!(at(&mut w, [-942, 64, -1200]).is_solid());
    assert!(
        rustcraft_voxel::player::occupied_cells(player.feet).all(|p| at(&mut w, p) == Block::Air)
    );
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(276));
    l.tick(&mut w, &[player.feet]);
    let behind = player.target(&mut w).unwrap();
    assert_eq!(behind.cell.to_array(), [-939, 66, -1200]);
    let mut aim = aim(player.feet, player.forward().to_array());
    aim.hit = Some((behind.cell.to_array(), behind.previous.to_array()));
    let victim = base([-940, 66, -1200]);
    let survivors: BTreeSet<_> = residents(&l)
        .filter(|e| e.at != victim)
        .map(|e| e.id)
        .collect();
    assert_eq!(survivors.len(), 7);
    for _ in 0..30 {
        l.act_from(
            &mut w,
            &mut actor,
            aim,
            false,
            Some(Command::Attack),
            Some(&player),
        );
        if actor.journal.kills > 0 {
            break;
        }
        for _ in 0..10 {
            l.tick(&mut w, &[player.feet]);
        }
    }
    assert_eq!(actor.journal.kills, 1);
    let mut l = reload(l);
    for _ in 0..40 {
        l.tick(&mut w, &[player.feet]);
    }
    assert_eq!(
        residents(&l).map(|e| e.id).collect::<BTreeSet<_>>(),
        survivors
    );
}

#[test]
fn a_saved_projectile_tracks_only_its_owner_target_and_falls_if_they_leave() {
    let (mut l, mut w) = guard();
    let shot = [3.5, 199.5, 0.5];
    let mut target = Observer::at(TARGET);
    target.owner = 11;
    let mut other = Observer::at([2.5, 198., 0.5]);
    other.owner = 12;
    l.launch_bullet(shot, target);
    // Retain the original numeric target map until the lock is lost.
    assert_eq!(
        serde_json::to_value(&l.sentries).unwrap(),
        serde_json::json!({
            "occupied": [], "targets": {"2": 11}
        })
    );
    let mut l = reload(l);
    l.shulker_bullets(&mut w, &[other, target]);
    let moved = l.entities[1].at;
    assert!(moved[0] > shot[0]);
    l.shulker_bullets(&mut w, &[other]);
    assert_eq!(l.entities[1].at[0], moved[0]);
    assert!(l.entities[1].at[1] < moved[1]);
    let falling = l.entities[1].at;
    assert!(l.sentries.targets.is_empty());
    let mut l = reload(l);
    l.shulker_bullets(&mut w, &[target, other]);
    assert_eq!(l.entities[1].at, above(falling, -0.2));
    assert!(l.sentries.falling.contains(&l.entities[1].id));
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[TARGET]);
    assert!(l.sentries.empty());
    assert_eq!(l.entities.len(), 1);
}

#[test]
fn a_missing_flight_ledger_cannot_leave_a_bullet_suspended() {
    let (mut l, mut w) = guard();
    l.launch_bullet([3.5, 199.5, 0.5], Observer::at(TARGET));
    let mut save = serde_json::to_value(l).unwrap();
    assert!(save.as_object_mut().unwrap().remove("sentries").is_some());
    let mut l: Life = serde_json::from_value(save).unwrap();
    l.tick(&mut w, &[TARGET]);
    assert_eq!(l.entities.len(), 1);
    assert_eq!(residents(&l).count(), 1);
}

#[test]
fn either_lava_state_destroys_a_bullet_but_water_does_not() {
    for (x, block, survives) in [
        (4, Block::FlowingLava, false),
        (4, Block::Lava, false),
        (3, Block::FlowingLava, false),
        (4, Block::Water, true),
    ] {
        let (mut l, mut w) = guard();
        w.set(x, 199, 0, block);
        l.launch_bullet([3.9, 199.5, 0.5], Observer::at(TARGET));
        let shot = l.next_id;
        for _ in 0..3 {
            l.wildlife_step(&mut w, &[Observer::at(TARGET)]);
        }
        assert_eq!(
            l.entities.iter().any(|e| e.id == shot),
            survives,
            "{block:?}"
        );
        assert_eq!(l.sentries.targets.contains_key(&shot), survives);
        assert!(l.sentries.falling.is_empty());
    }
}

#[test]
fn two_displaced_guards_cannot_take_the_same_landing() {
    let (mut l, mut w) = guard();
    w.set(0, 197, 0, Block::Air);
    w.set(2, 200, 2, Block::PurpurBlock);
    // Seed 1, tick 1: IDs 1 and 2 first try offsets [2,3,2] and [4,-4,-3].
    l.spawn_creature(base([-2, 205, 5]), Creature::Shulker);
    l.tick(&mut w, &[TARGET]);
    assert_eq!(residents(&l).count(), 2);
    assert_eq!(
        residents(&l).filter(|e| e.at == base([2, 201, 2])).count(),
        1
    );
}

#[test]
fn relocation_checks_both_cells_and_allows_face_contact() {
    for (feet, allowed) in [
        ([2.5, 201., 2.5], false),
        ([2.5, 202., 2.5], false),
        ([2.5, 202.99, 2.5], false),
        ([3.5, 201., 2.5], true),
    ] {
        let (mut l, mut w) = guard();
        w.set(0, 197, 0, Block::Air);
        w.set(2, 200, 2, Block::PurpurBlock);
        l.tick(&mut w, &[feet]);
        assert_eq!(
            l.entities[0].at,
            if allowed { base([2, 201, 2]) } else { FEET }
        );
    }
}

#[test]
fn a_blocked_lid_uses_a_free_face_before_relocating() {
    let (mut l, mut w) = guard();
    w.set(-1, 198, 0, Block::PurpurBlock);
    l.tick(&mut w, &[TARGET, above(FEET, 1.)]);
    assert_eq!(l.entities[0].at, FEET);
    assert_eq!(l.entities[0].lid(), Some([1.5, 198., 0.5]));
    // Closing the other face leaves no legal opening for the guard.
    w.set(1, 197, 0, Block::Fence);
    l.tick(&mut w, &[TARGET, above(FEET, 1.)]);
    assert!(l.entities[0].closed_shell());
}

#[test]
fn an_open_neighbor_and_a_creature_block_the_whole_extension() {
    let (mut l, mut w) = guard();
    let id = l.entities[0].id;
    l.spawn_creature([1.5, 199., 0.5], Creature::Shulker);
    l.entities[1].form = Form::Shulker(ShulkerShell {
        face: 5,
        open: true,
        dye: None,
    }); // Attached east, open toward -X.
    assert_eq!(l.attachment(&mut w, cell(FEET), &[], Some(id)), None);
    l.entities[1].form = Form::Shulker(ShulkerShell {
        face: 5,
        ..Default::default()
    });
    assert_eq!(l.attachment(&mut w, cell(FEET), &[], Some(id)), Some(0));
    l.spawn_creature(above(FEET, 1.), Creature::Wolf);
    assert_eq!(l.attachment(&mut w, cell(FEET), &[], Some(id)), None);
}

#[test]
fn wolf_strikes_respect_armor_and_only_tamed_kills_pay_five_xp() {
    for owner in [None, Some(19)] {
        let (mut l, w) = guard();
        let id = l.entities[0].id;
        let wolf = Mob {
            owner,
            ..Mob::unowned(Creature::Wolf, TARGET, false)
        };
        l.creature_strike(&w, id, wolf);
        assert_eq!(l.entities[0].health, 29);
        l.entities[0].form = Form::Shulker(ShulkerShell {
            open: true,
            ..l.entities[0].form.shell()
        });
        l.creature_strike(&w, id, wolf);
        assert_eq!(l.entities[0].health, 25);
        l.entities[0].health = 1;
        l.creature_strike(&w, id, wolf);
        l.creature_strike(&w, id, wolf);
        assert_eq!(l.encounter.consume_creature_reward(id), owner.map(|_| 5));
        assert_eq!(l.encounter.consume_creature_reward(id), None);
    }
}

#[test]
fn a_boat_in_the_opening_prevents_attachment() {
    use rustcraft_voxel::vehicles::VehicleKind;
    let (mut l, mut w) = guard();
    let id = l.entities[0].id;
    w.set(-1, 198, 0, Block::PurpurBlock);
    w.set(0, 197, 0, Block::Air);
    w.set(1, 197, 0, Block::PackedIce);
    assert_eq!(l.attachment(&mut w, cell(FEET), &[], Some(id)), Some(4));
    l.fleet
        .launch(&mut w, VehicleKind::Boat, [1, 197, 0], [0., 0., 1.])
        .unwrap();
    assert_eq!(l.attachment(&mut w, cell(FEET), &[], Some(id)), None);
}

#[test]
fn an_arrow_leaves_the_reflecting_shell_even_if_the_lid_opens() {
    for open in [false, true] {
        let (mut l, mut w) = guard();
        let arrow = l.throw_item([1.5, 198.5, 0.5], [-1., 0., 0.], 262, Some(99));
        l.entities.iter_mut().find(|e| e.id == arrow).unwrap().age = 1;
        let observer = if open { TARGET } else { [65., 198., 0.5] };
        l.tick(&mut w, &[observer]);
        assert_eq!(l.entities[0].closed_shell(), !open);
        l = reload(l);
        let mut x = 1.;
        for tick in 0..5 {
            let e = l.entities.iter().find(|e| e.id == arrow).unwrap();
            assert!(
                e.at[0] > x && matches!(e.body, Body::Thrown{velocity,..} if velocity[0]>0.),
                "open {open}, step {tick} at {:?}",
                e.at
            );
            x = e.at[0];
            assert_eq!(l.entities[0].health, 30);
            assert!(l.hit_arrows(&mut w, &[(99, [1.1, 198., 0.5])]).is_empty());
            l.tick(&mut w, &[observer]);
        }
    }
}

#[test]
fn a_falling_shaft_can_hit_the_shell_it_rebounded_from() {
    for speed in [1.25, 1.56, 2.5] {
        let (mut l, mut w) = guard();
        let id = l.throw_item([0.5, 200.5, 0.5], [0., -1., 0.], 262, Some(99));
        l.entities[1].body = Body::Thrown {
            item: 262,
            velocity: [0., -speed, 0.],
        };
        if speed == 1.25 {
            l.entities[1].at[1] = 200.;
        }
        let mut apex = 199.;
        for tick in 1..=11 {
            l.tick(&mut w, &[[65., 198., 0.5]]);
            if tick == 2 {
                l = reload(l);
            }
            let height = l.entities.iter().find(|e| e.id == id).unwrap().at[1];
            assert!(height >= 199., "speed {speed} step {tick} y={height}");
            if speed == 1.56 && tick == 5 {
                assert!((height - 199.15).abs() < 0.001);
            }
            apex = f32::max(apex, height);
            assert_eq!(l.entities[0].health, 30);
        }
        assert!(apex > 199.05);
    }
}

#[test]
fn an_empty_end_ship_frame_stays_empty_and_edits_are_never_replaced() {
    let mut w = World::with_generator(SEED, Generator::FurnishedEnd);
    let site = structures::sites_in(w.generator(), w.seed(), ChunkPos::at(CITY[0], CITY[2]))
        .into_iter()
        .find(|s| s.origin == CITY)
        .unwrap();
    let (p, normal) = site.ship_frame().unwrap();
    let backing = std::array::from_fn(|i| p[i] - i32::from(normal[i]));
    let feet = std::array::from_fn(|i| p[i] as f32 + 0.5 + 1.5 * f32::from(normal[i]));
    let mut l = Life::default();
    l.tick(&mut w, &[feet]);
    assert_eq!(l.furnishings.frames[&p].item, Some(Stack::one(842)));
    let mut a = Explorer::default();
    let aim = crate::life::Aim {
        feet,
        direction: normal.map(|x| -f32::from(x)),
        slot: 0,
        hit: Some((backing, p)),
        can_place: false,
    };
    l.act(
        &mut w,
        &mut a,
        aim,
        false,
        Some(crate::life::Command::Attack),
    );
    assert!(l.furnishings.frames[&p].item.is_none());
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(842)))
            .count(),
        1
    );
    l.furnishings.frames.clear();
    let mut saved = reload(l);
    saved.time = 19;
    saved.tick(&mut w, &[feet]);
    assert!(saved.furnishings.frames.is_empty());
    w.set(p[0], p[1], p[2], Block::Stone);
    let mut edited = Life::default();
    edited.tick(&mut w, &[feet]);
    assert!(edited.furnishings.frames.is_empty());
}
