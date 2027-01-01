use super::*;
use crate::eggs::from_meta;
use serde_json::{from_slice, from_value, json, to_value, to_vec};

mod behavior;

const HERE: Point = [3.5, 115., 3.5];
const WATCH: Point = [3.5, 115., 8.5];

fn pool() -> World {
    let mut w = World::new(33);
    for x in 0..=6 {
        for z in 0..=6 {
            w.set(x, 114, z, Block::Stone);
            w.set(x, 115, z, Block::Water);
        }
    }
    w
}

fn reload(l: &Life) -> Life {
    let bytes = to_vec(l).unwrap();
    let saved: Life = from_slice(&bytes).unwrap();
    assert!(saved.valid_fish());
    assert_eq!(bytes, to_vec(&saved).unwrap());
    saved
}

fn tick(l: &mut Life, w: &mut World, n: u32) {
    for _ in 0..n {
        l.time += 1;
        l.prepare_mobs(w, &[Observer::at(WATCH)], false);
    }
}

fn egg() -> Stack {
    Stack {
        meta: 125,
        ..Stack::one(383)
    }
}

#[test]
fn ink_and_egg_keep_identity_without_reassigning_fish_or_ordinary_squid() {
    let sac = Stack {
        count: 64,
        ..Stack::one(602)
    };
    for item in [sac, egg()] {
        assert!(item.valid());
        assert!(item.guarded_item());
        let value = to_value(item).unwrap();
        assert_eq!(value["meta"], json!({"material":item.meta}));
        assert_eq!(from_value::<Stack>(value).unwrap(), item);
    }
    assert!(!Stack { count: 65, ..sac }.valid());
    assert!(!Stack { meta: 1, ..sac }.valid());
    for bad in [
        json!({"id":602,"meta":{"material":1},"count":1}),
        json!({"id":602,"meta":{"material":0},"count":0}),
        json!({"id":383,"meta":{"aquatic_item":125},"count":1}),
        json!({"id":383,"meta":{"material":124},"count":1}),
    ] {
        assert!(from_value::<Stack>(bad).is_err());
    }
    for meta in [94, 121, 122, 123, 124] {
        let old = Stack { meta, ..egg() };
        assert!(old.valid());
        assert_eq!(
            to_value(old).unwrap()["meta"],
            if meta == 94 {
                json!(94)
            } else {
                json!({"aquatic_item":meta})
            }
        );
    }
    assert_eq!(from_meta(125).unwrap().kind, GlowSquid);
    assert_eq!(from_meta(94).unwrap().kind, Creature::Squid);
}

#[test]
fn egg_on_surface_is_adult_but_matching_parent_creates_young_without_inheriting_ink() {
    let mut w = pool();
    let mut l = Life::default();
    let kind = from_meta(125).unwrap();
    for roll in 0..256 {
        assert!(!hatch::hatchling(&l, kind, HERE, roll).young);
    }
    assert!(l.hatch_at(&mut w, kind, [3, 115, 3], [0, 1, 0]));
    assert!(matches!(l.entities[0].body, Body::Creature(GlowSquid)));
    assert_eq!(l.pick_egg(0), Some(egg()));
    l.entities[0].squirt();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack { meta: 94, ..egg() });
    assert!(l.egg_on_mob(&mut w, &mut actor, 0, 0));
    assert_eq!(l.entities.len(), 1);
    assert!(actor.pack.items.belt[0].is_some());
    actor.pack.items.belt[0] = Some(egg());
    assert!(l.egg_on_mob(&mut w, &mut actor, 0, 0));
    assert!(actor.pack.items.belt[0].is_none());
    assert!(matches!(l.entities[1].body, Body::Young(GlowSquid)));
    assert_eq!(l.pick_egg(1), Some(egg()));
    assert_eq!(l.entities[1].dark_ticks(), 0);
    assert!(l.entities[1].valid_form());
    assert_eq!(l.entities[1].ink_age(), None);
    assert_eq!(l.entities[1].health, 10);
    assert_eq!(l.entities[0].glow_size(), 0.8);
    assert_eq!(l.entities[1].glow_size(), 0.5);
    assert!(l.glow_squids.values().all(|v| !v.wild));
    let mut saved = reload(&l);
    tick(&mut saved, &mut w, 23999);
    assert!(matches!(saved.entities[1].body, Body::Young(GlowSquid)));
    let mut saved = reload(&saved);
    let mut distant = World::new(33);
    saved.prepare_mobs(&mut distant, &[Observer::at([200., 115., 8.])], false);
    assert_eq!(distant.loaded_count(), 0);
    assert_eq!(saved.entities[1].age, 23999);
    tick(&mut saved, &mut w, 1);
    assert!(matches!(saved.entities[1].body, Body::Creature(GlowSquid)));
    assert_eq!(saved.entities[1].glow_size(), 0.8);
}

#[test]
fn attack_marks_twenty_ticks_of_ink_and_five_seconds_of_darkness() {
    let mut w = pool();
    let mut l = Life::default();
    l.spawn_creature(HERE, GlowSquid);
    l.spawn_creature(WATCH, Creature::Squid);
    l.entities[1].form = Form::GlowSquid {
        dark_ticks: 100,
        ink: true,
    };
    assert_eq!(l.entities[1].ink_age(), None);
    assert_eq!(l.entities[1].dark_ticks(), 0);
    assert!(!l.entities[1].valid_form());
    l.entities[1].form = Form::Natural;
    l.entities[0].health -= 1;
    l.entities[0].squirt();
    for t in 0..=100 {
        if [1, 19, 20, 99].contains(&t) {
            l = reload(&l);
        }
        assert_eq!(l.entities[0].dark_ticks(), 100 - t);
        assert_eq!(l.entities[0].ink_age(), (t < 20).then_some(t));
        tick(&mut l, &mut w, 1);
    }
    l.entities[0].health -= 1;
    tick(&mut l, &mut w, 1);
    assert_eq!(l.entities[0].dark_ticks(), 100);
    assert_eq!(l.entities[0].ink_age(), None);
}

#[test]
fn dry_air_resets_in_water_and_hurts_in_twenty_tick_intervals_after_reload() {
    let mut w = pool();
    let mut l = Life::default();
    l.spawn_creature(HERE, GlowSquid);
    w.set(3, 115, 3, Block::Air);
    tick(&mut l, &mut w, 299);
    assert_eq!(l.entities[0].health, 10);
    w.set(3, 115, 3, Block::Water);
    tick(&mut l, &mut w, 1);
    w.set(3, 115, 3, Block::Air);
    tick(&mut l, &mut w, 100);
    let mut saved = reload(&l);
    tick(&mut saved, &mut w, 219);
    assert_eq!(saved.entities[0].health, 10);
    tick(&mut saved, &mut w, 1);
    assert_eq!(saved.entities[0].health, 8);
    assert_eq!(saved.entities[0].dark_ticks(), 100);
    assert_eq!(saved.entities[0].ink_age(), None);
    tick(&mut saved, &mut w, 79);
    assert_eq!(saved.entities[0].health, 2);
    tick(&mut saved, &mut w, 1);
    assert_eq!(saved.entities[0].health, 0);
}

#[test]
fn reject_invalid_clocks_or_missing_swimmers_and_retain_unmodified_worlds() {
    let mut l = Life::default();
    assert!(to_value(reload(&l)).unwrap().get("glow_squids").is_none());
    l.spawn_creature(HERE, GlowSquid);
    let id = l.entities[0].id.to_string();
    for (field, value) in [
        ("dry", json!(320)),
        ("health", json!(11)),
        ("fall", json!(-0.25)),
        ("extra", json!(0)),
    ] {
        let mut bad = to_value(&l).unwrap();
        bad["glow_squids"][&id][field] = value;
        assert!(from_value::<Life>(bad).is_err());
    }
    for clock in [101, 127, 128, 208, 229, 255] {
        l.entities[0].form = Form::GlowSquid {
            dark_ticks: clock & 127,
            ink: clock >= 128,
        };
        assert!(!l.valid_fish());
    }
    l.entities[0].form = Form::Natural;
    let mut bad = reload(&l);
    bad.glow_squids.clear();
    assert!(!bad.valid_fish());
    let mut bad = reload(&l);
    bad.entities.clear();
    assert!(!bad.valid_fish());
    let mut bad = reload(&l);
    bad.entities.push(bad.entities[0].clone());
    assert!(!bad.valid_fish());
    let mut bad = reload(&l);
    bad.entities[0].body = Body::Creature(Creature::Squid);
    assert!(!bad.valid_fish());
}

#[test]
fn knockback_resistance_does_not_scale_mechanical_displacement() {
    let mut w = pool();
    for (kind, expected) in [(GlowSquid, 0.15), (Creature::Squid, 1.)] {
        let mut l = Life::default();
        l.spawn_creature(HERE, kind);
        let e = &mut l.entities[0];
        let end = [4.5, 115., 3.5];
        e.knockback(&mut w, end, false);
        assert!((e.at[0] - HERE[0] - expected).abs() < 0.0001);
        e.displace(&mut w, end, false);
        assert_eq!(e.at, end);
        w.set(5, 115, 3, Block::Stone);
        e.knockback(&mut w, [5.5, 115., 3.5], false);
        assert_eq!(e.at, end);
        w.set(5, 115, 3, Block::Water);
    }
}

#[test]
fn stranded_glow_squid_takes_reduced_damage_on_hay() {
    let mut w = pool();
    for (floor, hp) in [(Block::Stone, 3), (Block::HayBlockX, 9)] {
        let mut l = Life::default();
        l.spawn_creature([3.5, 124.5, 3.5], GlowSquid);
        w.set(3, 115, 3, Block::Air);
        w.set(3, 114, 3, floor);
        tick(&mut l, &mut w, 60);
        assert_eq!(l.entities[0].at[1], HERE[1]);
        assert_eq!(l.entities[0].health, hp, "{floor:?}");
    }
}

#[test]
fn stranded_glow_squid_lands_on_the_edge_of_hay() {
    let mut w = pool();
    w.set(3, 115, 3, Block::Air);
    w.set(4, 115, 3, Block::Air);
    w.set(4, 114, 3, Block::Air);
    for (floor, hp) in [(Block::Stone, 3), (Block::HayBlockZ, 9)] {
        w.set(3, 114, 3, floor);
        let mut l = Life::default();
        l.spawn_creature([4.35, 124.5, 3.5], GlowSquid);
        tick(&mut l, &mut w, 60);
        assert_eq!(l.entities[0].at[1], HERE[1]);
        assert_eq!(l.entities[0].health, hp, "{floor:?}");
    }
}

#[test]
fn stranded_glow_squid_hay_damage_thresholds() {
    for floor in [20, 115] {
        let mut w = World::new(33);
        w.set(3, floor - 1, 3, Block::HayBlock);
        for y in floor..=floor + 40 {
            w.set(3, y, 3, Block::Air);
        }
        let watch = Observer::at([3.5, floor as f32, 8.5]);
        for (height, damage) in [
            (7.99, 0),
            (8., 1),
            (12., 1),
            (13., 2),
            (17., 2),
            (18., 3),
            (23., 4),
            (28., 5),
            (33., 6),
            (38., 7),
        ] {
            let mut l = Life::default();
            l.spawn_creature([3.5, floor as f32 + height, 3.5], GlowSquid);
            for t in 0..165 {
                if t == 20 {
                    l = reload(&l);
                }
                l.time += 1;
                l.prepare_mobs(&mut w, &[watch], false);
            }
            assert_eq!(l.entities[0].at[1], floor as f32);
            assert_eq!(l.entities[0].health, 10 - damage, "{floor} + {height}");
        }
    }
}
