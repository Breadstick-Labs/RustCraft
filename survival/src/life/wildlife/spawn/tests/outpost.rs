use super::*;
use rustcraft_voxel::Generator;

const SEED: u64 = 3_905_553;
const TOWER: Cell = [-1336, 66, -2536];
const FLOOR: Cell = [-1320, 91, -2536];
const OBSERVER: Point = [-1288.5, 91., -2535.5];

fn platform() -> World {
    let mut w = World::with_generator(SEED, Generator::Watersheds);
    let [x, y, z] = FLOOR;
    let c = ChunkPos::at(x, z);
    for i in -1..=1 {
        for j in -1..=1 {
            w.column(ChunkPos {
                x: c.x + i,
                z: c.z + j,
            });
        }
    }
    w.set(x, y - 1, z, Block::DarkOakPlanks);
    w
}

fn admit(life: &mut Life, w: &mut World, p: Cell, players: &[Point]) -> bool {
    let area = Area::new(w, players);
    Pack::choose(w, p, Category::Monster, 0).is_some_and(|group| group.place(life, w, &area))
}

#[test]
fn a_daylight_outpost_admits_a_single_wild_pillager_again_after_a_checkpoint() {
    let mut w = platform();
    let mut life = Life::default();
    life.set_world_time(6000);
    let columns = w.loaded_count();
    for attempt in 0..2 {
        assert!(admit(&mut life, &mut w, FLOOR, &[OBSERVER]));
        assert_eq!(life.entities.len(), 1);
        let resident = &life.entities[0];
        assert!(matches!(resident.body, Body::Creature(Pillager)));
        assert!(life.wild_since.contains_key(&resident.id));
        assert_eq!(resident.weapon(), Weapon::Crossbow);
        assert_eq!(w.loaded_count(), columns);
        if attempt == 0 {
            life.entities.clear();
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        }
    }
}

#[test]
fn natural_captains_keep_their_role_and_crossbow_for_both_observers() {
    let w = platform();
    let p = center(FLOOR);
    let mut leaders = 0;
    for seed in 0..1024 {
        let mut life = Life::default();
        life.admit_natural(&w, p, Pillager, seed);
        let e = &life.entities[0];
        if e.patrol_captain() {
            leaders += 1;
            let copy: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            for player in [OBSERVER, p] {
                let entities = copy.visible(player);
                let seen = entities.iter().find(|v| v.id == e.id).unwrap();
                assert_eq!(seen.form, Form::Captain);
                assert!(seen.patrol_captain());
                assert_eq!(seen.weapon(), Weapon::Crossbow);
            }
        }
    }
    assert_eq!(leaders, 47);
    let mut placed = Life::default();
    placed.spawn_creature(p, Pillager);
    assert!(!placed.entities[0].patrol_captain());
    let mut e = placed.entities.pop().unwrap();
    let kit = e.kit;
    e.lead_patrol();
    assert_eq!(e.form, Form::Captain);
    assert_eq!(e.kit, kit);
    assert!(e.patrol_captain());
    for body in [
        Body::Young(Pillager),
        Body::Creature(Vindicator),
        Body::Creature(Sheep),
    ] {
        e.body = body;
        assert!(!e.patrol_captain());
    }
}

#[test]
fn the_volume_replaces_only_monsters_and_excludes_every_outer_face() {
    use rustcraft_voxel::structures::in_pillager_outpost;
    let w = World::with_generator(SEED, Generator::Watersheds);
    let inside = |p| in_pillager_outpost(w.generator(), SEED, p);
    for (axis, left, right) in [(0, -36, 35), (1, -12, 41), (2, -36, 35)] {
        for (offset, expected) in [
            (left - 1, false),
            (left, true),
            (right, true),
            (right + 1, false),
        ] {
            let mut p = TOWER;
            p[axis] += offset;
            assert_eq!(inside(p), expected, "{p:?}");
            let selected = Pack::choose(&w, p, Category::Monster, 0);
            assert_eq!(
                selected.is_some_and(|pack| pack.group.kind == Pillager),
                expected
            );
        }
    }
    assert!(!inside([i32::MAX; 3]));
    assert!(!in_pillager_outpost(
        Generator::WatershedsWilderness,
        SEED,
        TOWER
    ));
    assert!(!in_pillager_outpost(w.generator(), SEED + 1, TOWER));
    for roll in [0, 17, 96, 385, u64::MAX] {
        assert_eq!(
            Pack::choose(&w, TOWER, Category::Monster, roll)
                .unwrap()
                .group,
            habitat::OUTPOST
        );
        assert!(
            !Pack::choose(&w, TOWER, Category::Animal, roll)
                .is_some_and(|p| p.group.kind == Pillager)
        );
    }
    assert_eq!(w.loaded_count(), 0);
}

#[test]
fn a_tower_still_requires_a_valid_floor_headroom_and_block_light_at_most_eight() {
    let mut w = platform();
    let [x, y, z] = FLOOR;
    let count = w.loaded_count();
    let check = |w: &mut World| {
        let mut l = Life::default();
        l.set_world_time(6000);
        admit(&mut l, w, FLOOR, &[OBSERVER])
    };
    for (block, valid) in [
        (Block::Air, false),
        (Block::Glass, false),
        (Block::Bedrock, false),
        (Block::Sand, true),
        (Block::Stone, true),
    ] {
        w.set(x, y - 1, z, block);
        assert_eq!(check(&mut w), valid, "{block:?}");
    }
    for h in [y, y + 1] {
        w.set(x, h, z, Block::Glass);
        assert!(!check(&mut w));
        w.set(x, h, z, Block::Air);
    }
    for d in [6, 7] {
        w.set(x + d, y, z, Block::Glowstone);
        assert_eq!(w.light_at(FLOOR, 0), 15 - d as u8);
        assert_eq!(check(&mut w), d == 7);
        w.set(x + d, y, z, Block::Air);
    }
    assert_eq!(w.loaded_count(), count);
    let mut corner = ChunkPos::at(x, z);
    corner.x += 1;
    corner.z += 1;
    w.unload(corner);
    assert!(!check(&mut w));
    assert!(w.loaded(corner).is_none());
}

#[test]
fn all_observers_permissions_and_both_population_limits_apply() {
    let mut w = platform();
    let mut l = Life::default();
    assert!(!admit(&mut l, &mut w, FLOOR, &[OBSERVER, center(FLOOR)]));
    l.rules.spawn_monsters = false;
    assert!(!admit(&mut l, &mut w, FLOOR, &[OBSERVER]));
    l.rules.spawn_monsters = true;
    l.rules.difficulty = Difficulty::Peaceful;
    assert!(!admit(&mut l, &mut w, FLOOR, &[OBSERVER]));
    l.rules.difficulty = Difficulty::Easy;
    for _ in 0..70 {
        l.spawn_creature(center(TOWER), Zombie);
    }
    assert!(!admit(&mut l, &mut w, FLOOR, &[OBSERVER]));
    l.entities.pop();
    for _ in 69..256 {
        l.spawn_creature(center(TOWER), Cow);
    }
    assert!(!admit(&mut l, &mut w, FLOOR, &[OBSERVER]));
    l.entities.pop();
    assert!(admit(&mut l, &mut w, FLOOR, &[OBSERVER]));
}

#[test]
fn monsters_chosen_outside_the_border_cannot_walk_a_pack_inside() {
    let mut w = platform();
    let [a, _, z] = TOWER;
    let y = FLOOR[1];
    let x = a + 36;
    let c = ChunkPos::at(x, z);
    for i in -1..=1 {
        for j in -1..=1 {
            w.column(ChunkPos {
                x: c.x + i,
                z: c.z + j,
            });
        }
    }
    let players = [[x as f32 - 32., y as f32, z as f32]];
    let area = Area::new(&w, &players);
    let mut l = Life::default();
    l.set_world_time(18000);
    // The first candidate has no floor. Only a later member can use the ledge.
    let try_pack = |l: &mut Life, w: &mut World| {
        (0..256).any(|roll| {
            let Some(p) = Pack::choose(w, [x, y, z], Category::Monster, roll) else {
                return false;
            };
            p.group.kind == Zombie && p.place(l, w, &area)
        })
    };
    for dx in -4..0 {
        for dz in -4..=4 {
            w.set(x + dx, y - 1, z + dz, Block::Stone);
        }
    }
    assert!(!try_pack(&mut l, &mut w));
    for dx in 1..=4 {
        for dz in -4..=4 {
            w.set(x + dx, y - 1, z + dz, Block::Stone);
        }
    }
    assert!(try_pack(&mut l, &mut w));
    assert!(l.entities.iter().all(|e| cell(e.at)[0] >= x));
}
