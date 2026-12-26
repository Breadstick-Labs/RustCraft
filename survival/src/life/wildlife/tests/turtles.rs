use super::*;
use Creature::Turtle;

const BEACH: Point = [-538.5, 64., -194.5];
const SITE: Cell = [-535, 63, -195];

fn day() -> Life {
    let mut life = Life::default();
    life.rules.advance_time = false;
    life.set_world_time(1000);
    life
}

fn interact(life: &mut Life, w: &mut World, a: &mut Explorer, p: &Player, mining: bool) -> Outcome {
    let target = crate::placement::target(w, p, a.pack.items.belt[p.slot]);
    let aim = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: p.slot,
        hit: target.map(|t| t.hit),
        can_place: target.is_some_and(|t| t.clear_of(p)),
    };
    life.act_from(
        w,
        a,
        aim,
        mining,
        (!mining).then_some(Command::Use),
        Some(p),
    )
}

#[test]
fn wild_turtles_from_a_trials_beach_breed_on_harvested_seagrass() {
    let mut life = day();
    let mut w = World::with_generator(2, Generator::Trials);
    assert!(
        life.try_group(&mut w, SITE, Turtle, 1),
        "{:?}",
        w.habitat(SITE[0], SITE[1], SITE[2])
    );
    life.tick(&mut w, &[BEACH]);
    let adults: Vec<_> = life
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Turtle)))
        .map(|e| e.id)
        .collect();
    assert!(adults.len() >= 2);
    assert_eq!(cell(life.brains[&adults[0]].home), SITE);

    // Bone meal and shears are the only supplied items. Use the normal
    // block and entity rays in two blocks of water on this same beach.
    let mut p = Player::in_world(&w);
    p.feet = [-530.5, 61., -193.5];
    p.pitch = -1.56;
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack {
        id: 351,
        count: 2,
        meta: 15,
    });
    a.pack.items.belt[1] = Some(Stack::one(359));
    let grass = [-531, 61, -194];
    for expected in [Block::Seagrass, Block::TallSeagrass] {
        assert!(
            interact(&mut life, &mut w, &mut a, &p, false)
                .changed
                .is_some()
        );
        assert_eq!(at(&mut w, grass), expected);
    }
    assert!(a.pack.items.belt[0].is_none());
    p.slot = 1;
    for _ in 0..20 {
        if interact(&mut life, &mut w, &mut a, &p, true)
            .changed
            .is_some()
        {
            break;
        }
    }
    assert_eq!(at(&mut w, grass), Block::Water);
    for _ in 0..12 {
        life.tick(&mut w, &[p.feet]);
        life.tick_actor(&mut w, &mut a, p.feet, false);
    }
    p.slot = 0;
    assert_eq!(
        a.pack.items.belt[0],
        Some(Stack {
            count: 2,
            ..Stack::one(4282)
        })
    );
    for &id in &adults[..2] {
        let [x, y, z] = mob(&life, id).at;
        p.feet = [x + 2., y, z];
        p.pitch = -0.62;
        p.yaw = -std::f32::consts::FRAC_PI_2;
        interact(&mut life, &mut w, &mut a, &p, false);
        assert!(life.environment.love.contains_key(&id));
    }
    assert!(a.pack.items.belt[0].is_none());
    ticks(&mut life, &mut w, BEACH, 110);
    assert_eq!(life.environment.incubation.len(), 1);
    let nest = *life.environment.incubation.keys().next().unwrap();
    let (count, stage) = at(&mut w, nest).turtle_eggs().unwrap();
    assert_eq!(stage, 0);
    assert!((1..=4).contains(&count));
    assert_eq!(at(&mut w, [nest[0], nest[1] - 1, nest[2]]), Block::Sand);
    // Advance only the loaded incubation clock across successive day and night cycles.
    life.set_world_time(21500);
    for _ in 0..16 * DAY {
        life.time += 1;
        life.advance_incubation(&mut w);
        if life.environment.incubation.is_empty() {
            break;
        }
    }
    assert_eq!(at(&mut w, nest), Block::Air);
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(Turtle)))
            .count(),
        usize::from(count)
    );
}

fn turtles(life: &Life) -> usize {
    life.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Turtle) | Body::Young(Turtle)))
        .count()
}

#[test]
fn beach_groups_respect_old_profiles_lighting_and_population_limits() {
    for version in 1..=45 {
        let mut w = World::with_generator(2, Generator::from_version(version).unwrap());
        let mut life = day();
        life.try_group(&mut w, SITE, Turtle, 1);
        assert_eq!(turtles(&life), 0, "generator {version}");
    }
    let mut w = World::with_generator(2, Generator::Trials);
    let mut life = day();
    use rustcraft_voxel::climate::Biome;
    for (x, z, biome) in [(-1017, 350, Biome::IcePlains), (359, -36, Biome::Desert)] {
        assert_eq!(w.surface(x, z).biome, biome);
        assert_eq!(w.get(x, 62, z), Block::Sand);
        life.try_group(&mut w, [x, 63, z], Turtle, 1);
        assert_eq!(turtles(&life), 0);
    }
    life.rules.spawn_animals = false;
    life.try_group(&mut w, SITE, Turtle, 1);
    life.rules.spawn_animals = true;
    life.rules.spawn_monsters = false;
    assert_eq!(turtles(&life), 0);
    let mut night = life.clone();
    night.set_world_time(16000);
    assert!(night.try_group(&mut w, SITE, Turtle, 1));
    let [x, y, z] = SITE;
    for block in [Block::Stone, Block::Water, Block::Sand] {
        w.set(x, y - 1, z, block);
        if block == Block::Sand {
            w.set(x + 1, y, z, Block::Stone);
        }
        life.try_group(&mut w, SITE, Turtle, 1);
        assert_eq!(turtles(&life), 0);
    }
    w.set(x + 1, y, z, Block::Air);
    w.set(x, 66, z, Block::Sand);
    life.try_group(&mut w, [x, 67, z], Turtle, 1);
    assert_eq!(turtles(&life), 0);
    w.set(x, 66, z, Block::Air);
    for _ in 0..10 {
        life.entity(BEACH, Body::Creature(Creature::Cow), 10);
    }
    life.try_group(&mut w, SITE, Turtle, 1);
    assert_eq!(turtles(&life), 0);
    life.entities.pop();
    life.try_group(&mut w, SITE, Turtle, 1);
    assert!((2..=5).contains(&turtles(&life)));
    assert_eq!(life.entities.len(), 9 + turtles(&life));
    life.entities.clear();
    for i in 0..10 {
        life.entity(
            [BEACH[0] + i as f32, 64., BEACH[2]],
            Body::Young(Turtle),
            30,
        );
    }
    life.try_group(&mut w, SITE, Turtle, 1);
    assert_eq!(turtles(&life), 10);
}

#[test]
fn beach_groups_can_include_healthy_young_without_overlapping_an_adult() {
    let mut w = World::with_generator(2, Generator::Trials);
    let mut saw_young = false;
    for draw in 1..=64 {
        let mut life = day();
        life.try_group(&mut w, SITE, Turtle, draw);
        assert!((2..=5).contains(&turtles(&life)));
        assert!(
            matches!(life.entities[0].body, Body::Creature(Turtle)),
            "draw {draw}"
        );
        for (i, e) in life.entities.iter().enumerate() {
            assert_eq!(e.health, 30);
            saw_young |= matches!(e.body, Body::Young(Turtle));
            assert!(
                life.entities[..i]
                    .iter()
                    .all(|other| dist(e.at, other.at) >= 4.)
            );
        }
    }
    assert!(saw_young);
}

#[test]
fn only_the_surviving_parent_lays_once_on_the_restored_home_beach() {
    let (mut life, mut w) = arena_in(Generator::Trials);
    let mut a = Explorer::default();
    let visitor = point(5, 4);
    let home = [0, Y, 0];
    let away = [17, Y, 0];
    for x in [0, 2] {
        life.entity(point(x, 0), Body::Creature(Turtle), 30);
    }
    life.tick(&mut w, &[visitor]);
    let parent = life.entities[0].id;
    let old = serde_json::to_string(&life).unwrap();
    assert!(!old.contains("nest_wait"));
    life = serde_json::from_str(&old).unwrap();
    // Relocate the pair away from the original beach. Sand at the
    // courtship site must not become a new home after a reload.
    w.set(17, Y - 1, 0, Block::Sand);
    for i in 0..2 {
        life.entities[i].at = point(16 + 2 * i as i32, 0);
        a.pack.items.belt[0] = Some(Stack::one(4282));
        assert!(life.pet_use(&mut a, 0, i, 4282));
    }
    ticks(&mut life, &mut w, visitor, 50);
    assert_eq!(life.brains[&parent].nest_wait, Some(40));
    assert_eq!(at(&mut w, away), Block::Air);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    w = World::from_bytes(&bytes).unwrap();
    let saved = serde_json::to_vec(&life).unwrap();
    life = serde_json::from_slice(&saved).unwrap();
    assert_eq!(cell(life.brains[&parent].home), home);
    for _ in 0..20 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(life.brains[&parent].nest_wait, Some(40));
    assert!(w.loaded_block(home).is_none());

    // A walled-in carrier cannot spend the clutch at the mating site
    // even with valid sand at home. Removing the mob prunes the pending
    // state through the normal memory sweep.
    let mut trapped = life.clone();
    let mut pen = World::from_bytes(&bytes).unwrap();
    pen.set(0, Y - 1, 0, Block::Sand);
    for x in 12..=21 {
        for z in -3..=3 {
            if x == 12 || x == 21 || z == -3 || z == 3 {
                for y in Y..=Y + 2 {
                    pen.set(x, y, z, Block::Stone);
                }
            }
        }
    }
    ticks(&mut trapped, &mut pen, visitor, 300);
    assert_eq!(trapped.brains[&parent].nest_wait, Some(40));
    assert!(trapped.environment.incubation.is_empty());
    trapped.entities.retain(|e| e.id != parent);
    ticks(&mut trapped, &mut pen, visitor, 20);
    assert!(!trapped.brains.contains_key(&parent));
    assert!(trapped.environment.incubation.is_empty());

    ticks(&mut life, &mut w, visitor, 300);
    assert!(dist(mob(&life, parent).at, point(0, 0)) < 1.);
    assert!(life.brains[&parent].nest_wait.is_some());
    assert!(life.environment.incubation.is_empty());
    life.time += 6001;
    a.pack.items.belt[0] = Some(Stack::one(4282));
    assert!(life.pet_use(&mut a, 0, 0, 4282));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(4282)));
    w.set(0, Y - 1, 0, Block::Sand);
    let mut dead = life.clone();
    dead.entities[0].health = 0;
    ticks(&mut dead, &mut w, visitor, 40);
    assert!(!dead.brains.contains_key(&parent));
    assert_eq!(at(&mut w, home), Block::Air);

    ticks(&mut life, &mut w, visitor, 25);
    let clutch = at(&mut w, home);
    assert!(clutch.turtle_eggs().is_some());
    assert_eq!(life.brains[&parent].nest_wait, None);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.change(&mut w, home, Block::Air);
    ticks(&mut life, &mut w, visitor, 60);
    assert_eq!(at(&mut w, home), Block::Air);
    assert!(life.environment.incubation.is_empty());
}

#[test]
fn turtle_spawn_requires_raw_light_nine_and_feet_at_most_three_above_sea() {
    let mut w = World::with_generator(2, Generator::Trials);
    for x in -1..=0 {
        for z in -1..=0 {
            w.install(
                rustcraft_voxel::ChunkPos { x, z },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    let mut life = day();
    life.set_world_time(18_000);
    let site = [0, 66, 0];
    let check = |w: &mut World, level| {
        assert_eq!(w.light_at(site, 15), level);
        assert_eq!(
            life.natural_position(Turtle, w, site, 0).is_some(),
            level >= 9
        );
    };
    w.set(0, 65, 0, Block::Sand);
    check(&mut w, 15);
    w.set(0, 66, 0, Block::Sand);
    assert!(
        life.natural_position(Turtle, &mut w, [0, 67, 0], 0)
            .is_none()
    );
    w.set(0, 66, 0, Block::Air);
    for x in -15..=15 {
        for z in -15..=15 {
            w.set(x, 68, z, Block::Stone);
        }
    }
    check(&mut w, 0);
    w.set(7, 66, 0, Block::Glowstone);
    check(&mut w, 8);
    w.set(6, 66, 0, Block::Glowstone);
    check(&mut w, 9);
}

#[test]
fn a_silk_moved_egg_hatches_under_cover_and_imprints_the_new_beach() {
    let (mut life, mut w) = arena_in(Generator::Trials);
    let old = [-2, Y, 0];
    let beach = [2, Y, 0];
    for x in [-2, 2] {
        w.set(x, Y - 2, 0, Block::Stone);
    }
    w.set(-2, Y - 1, 0, Block::Sand);
    w.set(2, Y - 1, 0, Block::RedSand);
    life.change(&mut w, old, Block::TurtleEgg2);
    let silk = (0..4096)
        .filter_map(|seed| crate::enchant::roll(278, 40, seed))
        .find(|s| s.level(33) == 1)
        .unwrap();
    let mut pick = Stack::one(278);
    pick.enchant(silk);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(pick);
    let hit = Aim {
        feet: point(-2, 3),
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((old, old)),
        can_place: true,
    };
    for _ in 0..50 {
        if life
            .act(&mut w, &mut actor, hit, true, None)
            .changed
            .is_some()
        {
            break;
        }
    }
    assert_eq!(at(&mut w, old), Block::Air);
    ticks(&mut life, &mut w, point(-2, 0), 12);
    let drop = life
        .entities
        .iter()
        .find(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(4376)))
        .unwrap();
    assert_eq!(w.get(-2, Y - 1, 0), Block::Sand);
    assert!(life.pickups.can_collect(drop, point(-2, 0)), "{drop:?}");
    life.tick_actor(&mut w, &mut actor, point(-2, 0), false);
    assert_eq!(actor.pack.items.belt[1], Some(Stack::one(4376)));
    let place = Aim {
        feet: point(2, 3),
        slot: 1,
        hit: Some(([2, Y - 1, 0], beach)),
        ..hit
    };
    life.act(&mut w, &mut actor, place, false, Some(Command::Use));
    assert_eq!(at(&mut w, beach), Block::TurtleEgg);
    w.set(2, Y + 1, 0, Block::Stone);
    assert!(life.environment.turtle_bait(&w, point(0, 4)).is_none());
    life.rules.advance_time = false;
    for (hour, expected) in [
        (1000, Block::TurtleEgg),
        (21500, Block::TurtleEgg1),
        (21500, Block::TurtleEgg2),
        (21500, Block::Air),
    ] {
        let t = (life.time + 1..)
            .find(|&t| {
                let roll = crate::environment::incubation_roll(w.seed(), t, beach);
                roll % 4096 < 3 && !(roll >> 12).is_multiple_of(500)
            })
            .unwrap();
        life.time = t - 1;
        life.set_world_time(hour);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.tick(&mut w, &[point(0, 4), point(0, 4)]);
        assert_eq!(at(&mut w, beach), expected);
    }
    assert_eq!(turtles(&life), 1);
    let baby = life
        .entities
        .iter()
        .find(|e| matches!(e.body, Body::Young(Turtle)))
        .unwrap();
    assert_eq!(cell(life.brains[&baby.id].home), beach);
}

#[test]
fn a_narrow_beach_can_admit_one_adult_but_never_starts_with_a_baby() {
    let mut w = World::with_generator(2, Generator::Trials);
    let [x, _, z] = SITE;
    let site = [x, 66, z];
    let q = rustcraft_voxel::ChunkPos::at(x, z);
    for i in -2..=2 {
        for j in -2..=2 {
            w.install(
                rustcraft_voxel::ChunkPos {
                    x: q.x + i,
                    z: q.z + j,
                },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    w.set(x, 65, z, Block::Sand);
    let mut pair = None;
    let [dx, dz] = [[1, 0], [-1, 0], [0, 1], [0, -1]]
        .into_iter()
        .find(|[dx, dz]| {
            w.habitat(x + 2 * dx, 66, z + 2 * dz) == rustcraft_voxel::climate::Habitat::Beach
        })
        .unwrap();
    w.set(x + 2 * dx, 65, z + 2 * dz, Block::Sand);
    for draw in 0..128 {
        let mut l = day();
        if l.try_group(&mut w, site, Turtle, draw)
            && matches!(
                l.entities.get(1).map(|e| &e.body),
                Some(Body::Young(Turtle))
            )
        {
            pair = Some(draw);
            break;
        }
    }
    let draw = pair.expect("second turtle can be young");
    // Obstruct the adult footprint on the second pad, leaving baby clearance.
    w.set(x + 3 * dx, 66, z + 3 * dz, Block::Stone);
    let mut l = day();
    assert!(l.try_group(&mut w, site, Turtle, draw));
    assert_eq!(l.entities.len(), 1);
    assert!(matches!(l.entities[0].body, Body::Creature(Turtle)));
    w.set(x + 2 * dx, 65, z + 2 * dz, Block::Air);
    let mut single = day();
    assert!(single.try_group(&mut w, site, Turtle, draw));
    assert_eq!(single.entities.len(), 1);
    w.set(x + 1, 66, z, Block::Stone);
    assert!(!day().try_group(&mut w, site, Turtle, draw));
}
