use super::*;
use Creature::Bat;
use rustcraft_voxel::ChunkPos;

const Y: i32 = 160;
const SITE: Cell = [7, Y, 7];
const BEST: u64 = 3 << 8;

fn permitted(l: &Life, w: &mut World, r: u64) -> bool {
    l.natural_position(Bat, w, SITE, r).is_some()
}

#[test]
fn feet_clearance_floor_light_and_live_roof_gate_each_attempt() {
    let mut l = Life::default();
    l.set_world_time(18000);
    let mut w = World::with_generator(64, Generator::Watersheds);
    assert!(w.surface(7, 7).height < Y);
    w.set(7, Y - 1, 7, Block::Stone);
    assert!(!permitted(&l, &mut w, BEST));
    w.set(7, Y + 2, 7, Block::Stone);
    for floor in [
        Block::Stone,
        Block::Tuff,
        Block::Deepslate,
        Block::DeepslateX,
        Block::DeepslateZ,
        Block::Granite,
        Block::Diorite,
        Block::Andesite,
    ] {
        w.set(7, Y - 1, 7, floor);
        assert!(permitted(&l, &mut w, BEST), "{floor:?}");
        assert!(!permitted(&l, &mut w, BEST | 1));
    }
    for floor in [Block::Dirt, Block::Bedrock, Block::Water, Block::Air] {
        w.set(7, Y - 1, 7, floor);
        assert!(!permitted(&l, &mut w, BEST), "{floor:?}");
    }
    w.set(7, Y - 1, 7, Block::Stone);
    l.set_world_time(6000);
    assert!(w.light_at(SITE, 15) > 3);
    assert!(!permitted(&l, &mut w, BEST));
    l.set_world_time(18000);
    for (roof, ok) in [
        (Block::Stone, false),
        (Block::Slab, false),
        (Block::UpperSlab, true),
        (Block::WetUpperSlab, false),
        (Block::Water, false),
        (Block::Air, true),
    ] {
        w.set(7, Y + 1, 7, roof);
        assert_eq!(permitted(&l, &mut w, BEST), ok, "{roof:?}");
    }
    l.rules.spawn_animals = false;
    assert!(!permitted(&l, &mut w, BEST));
    l.rules.spawn_animals = true;
    w.set(7, Y + 2, 7, Block::Air);
    assert!(w.light_at(SITE, 2) <= 3);
    assert!(!permitted(&l, &mut w, BEST));
}

#[test]
fn a_natural_bat_needs_the_highest_draw_at_three_and_never_arrives_at_four() {
    let mut l = Life::default();
    l.set_world_time(18000);
    let mut w = World::with_generator(64, Generator::Watersheds);
    w.set(7, Y - 1, 7, Block::Deepslate);
    w.set(7, Y + 3, 7, Block::Stone);
    w.set(3, Y, 7, Block::RedstoneTorch);
    assert_eq!(w.light_at(SITE, 2), 3);
    for draw in 0..=3 {
        assert_eq!(permitted(&l, &mut w, draw << 8), draw == 3);
        assert!(!permitted(&l, &mut w, draw << 8 | 1));
    }
    w.set(4, Y, 7, Block::RedstoneTorch);
    assert_eq!(w.light_at(SITE, 2), 4);
    assert!(!permitted(&l, &mut w, BEST));
    w.set(4, Y, 7, Block::Air);
    assert!(permitted(&l, &mut w, BEST));
}

fn bats(l: &Life) -> impl Iterator<Item = &Entity> {
    l.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Bat)))
}

fn load(w: &mut World) {
    for x in -4..=4 {
        for z in -4..=4 {
            w.column(ChunkPos { x, z });
        }
    }
}

#[test]
fn elevated_room_after_an_edit_obeys_observers_cap_and_disabled_rule() {
    let mut w = World::with_generator(64, Generator::Watersheds);
    load(&mut w);
    for x in -40..=40 {
        for z in -40..=40 {
            w.set(x, Y - 1, z, Block::Stone);
            w.set(x, Y + 2, z, Block::Stone);
        }
    }
    let n = w.loaded_count();
    let mut l = Life::default();
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    let players = [[0.5, Y as f32, 0.5], [16.5, Y as f32, 0.5]];
    l.time = 20;
    l.spawn_near(&mut w, &players);
    assert!(bats(&l).next().is_none());
    l.rules.spawn_animals = true;
    let mut peak = 0;
    for turn in 1..=40 {
        let before = bats(&l).count();
        l.time = turn * 20;
        l.spawn_near(&mut w, &players);
        let count = bats(&l).count();
        peak = peak.max(count - before);
        // Two observers can each admit up to four members per turn.
        assert!(count - before <= 8);
        if before >= 15 {
            assert_eq!(count, before);
        }
    }
    assert!(peak > 0);
    let total = bats(&l).count();
    assert!((15..=18).contains(&total), "{total}");
    assert_eq!(n, w.loaded_count());
    for e in bats(&l) {
        assert_eq!(e.at[1], Y as f32);
        assert!(players.iter().all(|&p| dist(e.at, p) > 24. * 24.));
        assert!(l.wild_since.contains_key(&e.id));
    }
    l.retire_wildlife(&w, &[Observer::at([200., Y as f32, 0.])]);
    assert!(bats(&l).next().is_none());
}

#[test]
fn unloading_is_not_retirement_and_return_refreshes_the_grace_period() {
    let mut w = World::new(64);
    let mut l = Life::default();
    let p = [0.5, 35., 0.5];
    l.admit_natural(&w, p, Bat, 0);
    let id = l.entities[0].id;
    let far = Observer::at([130.5, 35., 0.5]);
    let near = Observer::at([1.5, 35., 0.5]);
    l.time = 2000;
    l.retire_wildlife(&w, &[far]);
    assert_eq!(bats(&l).count(), 1);
    w.column(ChunkPos { x: 0, z: 0 });
    l.retire_wildlife(&w, &[far, near]);
    assert_eq!(l.wild_since[&id], 2000);
    let idle = Observer::at([37., 35., 0.5]);
    for t in 2001..=2600 {
        l.time = t;
        l.retire_wildlife(&w, &[idle]);
    }
    assert_eq!(bats(&l).count(), 1);
    for t in 2601..=22600 {
        l.time = t;
        l.retire_wildlife(&w, &[idle]);
        if !l.wild_since.contains_key(&id) {
            break;
        }
    }
    assert_eq!(bats(&l).count(), 0);
}

#[test]
fn a_player_in_an_unedited_cave_can_find_bats_in_legacy_and_signed_terrain() {
    for (generator, level) in [(Generator::Launch, 13.), (Generator::Watersheds, -3.)] {
        let mut w = World::with_generator(64, generator);
        let mut l = Life::default();
        l.rules.spawn_monsters = false;
        let feet = [10.5, level, 10.5];
        load(&mut w);
        assert_eq!(w.loaded_block(cell(feet)), Some(Block::Air));
        for _ in 0..=20 {
            l.tick(&mut w, &[feet]);
            if bats(&l).next().is_some() {
                break;
            }
        }
        let n = bats(&l).count();
        assert!((1..=4).contains(&n), "{generator:?} {n}");
        for e in bats(&l) {
            assert_eq!(e.health, 6);
            assert_eq!(e.form, Form::Natural);
            assert_eq!(e.at[1] < 0., level < 0.);
            assert!(dist(e.at, feet) > 24. * 24.);
            assert!(covered(&mut w, cell(e.at)));
        }
    }
}
