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
            assert_eq!(attachment(&mut w, p), Some(e.fleece & 7));
            assert_eq!(w.edited_block(p), None);
        }
        if i == 1 {
            // The ship's upper stair has a full top surface.
            assert_eq!(points[6], [-949, 78, -1176]);
            assert_eq!(attachment(&mut w, points[6]), Some(0));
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
    ] {
        let mut w = World::with_generator(SEED, g);
        let mut l = Life::default();
        w.set(x, y, z, Block::Stone);
        l.tick(&mut w, &[base(CITY)]);
        assert_eq!(at(&mut w, p), Block::Stone);
        assert!(!l.sentries.occupied.contains(&p));
        assert_eq!(
            residents(&l).count(),
            if g == Generator::FurnishedEnd { 7 } else { 0 }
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
    assert!(residents(&l).all(Entity::closed_shell));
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
    for _ in 0..5 {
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
    assert_eq!(attachment(&mut w, cell(e.at)), Some(e.fleece & 7));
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
    let mut l = reload(l);
    l.shulker_bullets(&mut w, &[other, target]);
    let moved = l.entities[1].at;
    assert!(moved[0] > shot[0]);
    l.shulker_bullets(&mut w, &[other]);
    assert_eq!(l.entities[1].at[0], moved[0]);
    assert!(l.entities[1].at[1] < moved[1]);
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[TARGET]);
    assert!(l.sentries.targets.is_empty());
    assert_eq!(residents(&l).count(), 1);
}
