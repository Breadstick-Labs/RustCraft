use super::*;
use crate::environment::Weather;
use crate::progress::Mode;

fn setup() -> (Life, World, Explorer, Player) {
    let mut l = Life::default();
    let mut w = World::new(79);
    let mut p = Player::new(79);
    p.feet = [0.5, 116., 0.5];
    for x in [-10, 10] {
        for z in [-10, 10] {
            w.column(ChunkPos::at(x, z));
        }
    }
    w.set(0, 115, 0, Block::Stone);
    let a = Explorer {
        owner: 23,
        awake_ticks: 2_000_000,
        ..Explorer::default()
    };
    l.rules.difficulty = Difficulty::Hard;
    l.rules.spawn_animals = false;
    l.set_world_time(2_400_000 + 15_000);
    (l, w, a, p)
}

#[test]
fn cadence_sky_threshold_and_personal_rolls_have_two_sided_boundaries() {
    for (weather, first, last) in [
        (Weather::Clear, 12687, 23313),
        (Weather::Rain, 12240, 23760),
    ] {
        for (time, allowed) in [
            (first - 1, false),
            (first, true),
            (last, true),
            (last + 1, false),
        ] {
            assert_eq!(dark(time, weather), allowed);
            assert_eq!(dark(time + 7 * DAY, weather), allowed);
        }
    }
    assert!(dark(6000, Weather::Thunder));
    for i in [0, 59] {
        let mut clock = NightWatch::default();
        assert!(clock.due(i));
        assert_eq!(clock.remaining as u64, 20 * (60 + i) - 1);
        for _ in 1..clock.remaining {
            assert!(!clock.due(4));
        }
        assert!(clock.due(i));
        assert_eq!(clock.remaining as u64, 20 * (60 + i));
    }
    assert!(!restless(0, u64::MAX));
    for ticks in [71_999, 72_000, 72_001, 96_000, 144_000] {
        let yes = (0..ticks).filter(|&n| restless(ticks, n.into())).count();
        assert_eq!(yes, ticks.saturating_sub(72_000) as usize);
    }
}

#[test]
fn all_6615_sources_are_unique_and_within_the_flight_box() {
    let mut sites = BTreeSet::new();
    for roll in 0..21 * 21 * 15 {
        let site @ [x, y, z] = flight_site([-10, 63, 7], roll);
        assert!((-20..=0).contains(&x) && (83..=97).contains(&y) && (-3..=17).contains(&z));
        assert!(sites.insert(site));
    }
    assert!(sites.contains(&[-10, 83, 7]));
    assert!(sites.contains(&[0, 97, 17]));
    for block in [Block::Air, Block::CaveAir] {
        assert!(clear_air(block));
    }
    for block in [
        Block::Stone,
        Block::Fire,
        Block::Water,
        Block::Rail,
        Block::Lever,
        Block::RedstoneWire,
    ] {
        assert!(!clear_air(block), "{block:?}");
    }
}

#[test]
fn exposure_at_feet_respects_sea_level_partial_shade_and_unloaded_edges() {
    let (_, mut w, _, _) = setup();
    for y in 62..=160 {
        w.set(0, y, 0, Block::Air);
    }
    for y in 62..=64 {
        assert_eq!(clear_sky(&mut w, [0, y, 0]), y >= 63);
    }
    for (roof, clear) in [
        (Block::Stone, false),
        (Block::Leaves, false),
        (Block::Ice, false),
        (Block::Glass, true),
        (Block::Farmland, false),
        (Block::Stonecutter, false),
        (Block::PistonHeadEast, true),
        (Block::PistonHeadUp, false),
        (Block::PistonHeadDown, false),
        (Block::Air, true),
    ] {
        w.set(0, 150, 0, roof);
        assert_eq!(clear_sky(&mut w, [0, 63, 0]), clear, "{roof:?}");
    }
    // Standing on a low surface leaves the player's feet in that same cell.
    for floor in [Block::BrickSlab, Block::SnowLayer, Block::DirtPath] {
        w.set(0, 64, 0, floor);
        assert!(clear_sky(&mut w, [0, 64, 0]), "{floor:?}");
        assert!(!clear_sky(&mut w, [0, 63, 0]), "{floor:?}");
    }
    let n = w.loaded_count();
    assert!(!clear_sky(&mut w, [4096, 116, 4096]));
    assert_eq!(w.loaded_count(), n);
}

#[test]
fn local_strength_uses_elapsed_days_occupation_and_moon_divided_by_region() {
    use Difficulty::*;
    for (d, min, max) in [
        (Peaceful, 0., 0.),
        (Easy, 0.75, 1.5),
        (Normal, 1.5, 4.),
        (Hard, 2.25, 6.75),
    ] {
        assert_eq!(strength(d, 72_000, 0), min);
        assert_eq!(strength(d, DAY * 80, MAX_INHABITED), max);
    }
    assert_eq!(strength(Hard, DAY * 84, MAX_INHABITED), 6.);
    let (mut l, mut w, a, p) = setup();
    let o = Observer::new(&a, &p);
    w.column(ChunkPos::at(512, 0));
    l.night_watch.visit(&w, &[o, o]);
    assert_eq!(l.night_watch.inhabited[&[0, 0]], 20);
    assert!(!l.night_watch.inhabited.contains_key(&[32, 0]));
    l.night_watch.inhabited.insert([0, 0], MAX_INHABITED - 1);
    l.night_watch.visit(&w, &[o]);
    assert_eq!(l.night_watch.inhabited[&[0, 0]], MAX_INHABITED);
    assert!(l.local_difficulty([0, 116, 0]) > l.local_difficulty([512, 116, 0]));
}

#[test]
fn clock_and_personal_debt_survive_reload_while_failed_rest_cannot_pay_it_off() {
    let (mut l, mut w, mut a, p) = setup();
    w.set(0, 115, -2, Block::Stone);
    w.set(0, 116, -2, Block::Bed);
    let aim = Aim {
        feet: p.feet,
        direction: [0., -0.5, -0.866_025_4],
        slot: 0,
        hit: Some(([0, 116, -2], [0, 117, -2])),
        can_place: true,
    };
    l.set_world_time(6000);
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(!a.interaction.resting());
    assert_eq!(a.awake_ticks, 2_000_000);
    l.sleepless(&mut w, &[Observer::new(&a, &p)]);
    let bytes = serde_json::to_vec(&(&l, &a)).unwrap();
    let (mut l, mut a): (Life, Explorer) = serde_json::from_slice(&bytes).unwrap();
    assert!(l.night_watch.remaining > 0);
    assert_eq!(l.night_watch.inhabited[&[0, 0]], 20);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!(a.awake_ticks, 2_000_001);
    l.set_world_time(15000);
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(a.interaction.resting());
    assert_eq!(a.awake_ticks, 0);
    l.leave_bed(&mut w, &mut a);
    assert_eq!(a.awake_ticks, 0);
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!(a.awake_ticks, 1);
    a.awake_ticks = 100_000;
    a.vitals.health = 0;
    l.tick_actor(&mut w, &mut a, p.feet, false);
    assert_eq!(a.awake_ticks, 0);
}

#[test]
fn same_poll_requires_personal_debt_active_player_sky_and_authorized_dimension() {
    let (l, mut w, a, p) = setup();
    let o = Observer::new(&a, &p);
    let mut ready = l.clone();
    ready.sleepless(&mut w, &[o]);
    assert!(!ready.entities.is_empty());
    for muted in [
        Observer { active: false, ..o },
        Observer {
            awake_ticks: 72_000,
            ..o
        },
        Observer::at(p.feet),
    ] {
        let mut l = l.clone();
        l.sleepless(&mut w, &[muted]);
        assert!(l.entities.is_empty());
    }
    for generator in [Generator::RegionalNether, Generator::RegionalEnd] {
        let mut l = l.clone();
        let mut other = World::with_generator(79, generator);
        l.sleepless(&mut other, &[o]);
        assert!(l.night_watch.empty());
        assert!(l.entities.is_empty());
    }
    for monsters in [true, false] {
        let mut l = l.clone();
        if monsters {
            l.rules.difficulty = Difficulty::Peaceful;
        } else {
            l.rules.spawn_monsters = false;
        }
        l.sleepless(&mut w, &[o]);
        assert_eq!(l.night_watch.remaining, 0);
        assert!(l.entities.is_empty());
    }
    let mut light = l.clone();
    light.set_world_time(6000);
    light.sleepless(&mut w, &[o]);
    assert!(light.entities.is_empty());
    assert!(light.night_watch.remaining > 0);
    let mut covered = l.clone();
    w.set(0, 120, 0, Block::Stone);
    covered.sleepless(&mut w, &[o]);
    assert!(covered.entities.is_empty());
    w.set(0, 120, 0, Block::Air);
    let [x, y, z] = cell(ready.entities[0].at);
    w.set(x, y, z, Block::Water);
    let mut wet = l.clone();
    wet.sleepless(&mut w, &[o]);
    assert!(wet.entities.is_empty());
}

#[test]
fn real_player_poll_keeps_creative_eligibility_and_each_natural_body_clock() {
    let (mut l, mut w, mut a, p) = setup();
    a.mode = Mode::Creative;
    let rested = Explorer {
        owner: 45,
        ..Explorer::default()
    };
    let mut p2 = p;
    p2.feet[0] = 120.;
    l.time = 3;
    l.tick_players(&mut w, [(&rested, &p2), (&a, &p)]);
    assert!((1..=4).contains(&l.entities.len()));
    for e in &l.entities {
        assert!(matches!(e.body, Body::Creature(Creature::Phantom)));
        assert_eq!(e.at, l.entities[0].at);
        assert!((136.0..=150.).contains(&e.at[1]));
        assert_eq!(l.wild_since.get(&e.id), Some(&l.time));
    }
    let n = l.entities.len();
    l.sleepless(&mut w, &[Observer::new(&a, &p)]);
    assert_eq!(n, l.entities.len());
}

#[test]
fn phantom_poll_cannot_borrow_sky_or_debt_from_the_other_player() {
    let (base, mut w, a, p) = setup();
    let mut q = p;
    q.feet[0] += 4.;
    // At this watch the two owners independently roll groups of two and four.
    for (covered, debt, expected) in [
        (true, 72_000, 0),
        (false, 72_000, 2),
        (true, a.awake_ticks, 4),
        (false, a.awake_ticks, 6),
    ] {
        let b = Explorer {
            owner: 45,
            awake_ticks: debt,
            ..Explorer::default()
        };
        w.set(0, 120, 0, if covered { Block::Stone } else { Block::Air });
        for reverse in [false, true] {
            let mut l = base.clone();
            l.time = 3;
            let mut pair = [(&a, &p), (&b, &q)];
            if reverse {
                pair.reverse();
            }
            l.tick_players(&mut w, pair);
            let count = |life: &Life| {
                life.entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Creature(Creature::Phantom)))
                    .count()
            };
            assert_eq!(count(&l), expected);
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.tick_players(&mut w, pair);
            assert_eq!(count(&l), expected);
        }
    }
}
