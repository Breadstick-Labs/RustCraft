use super::*;
use rustcraft_voxel::{ChunkPos, Column};

mod aid;
mod heroes;
mod reinforcements;
mod residency;
mod riders;
mod view;

const HOME: Cell = [0, 116, 0];
const WATCH: Point = [3.5, 116., 3.5];

fn platform(w: &mut World, x: i32, z: i32, floor: Block) {
    for i in x - 1..=x + 1 {
        for j in z - 1..=z + 1 {
            w.install(ChunkPos { x: i, z: j }, Column::empty_for(w.generator()));
        }
    }
    for i in x * 16..x * 16 + 16 {
        for j in z * 16..z * 16 + 16 {
            w.set(i, 115, j, floor);
        }
    }
}

fn start(difficulty: Difficulty, level: u8) -> (Life, World) {
    seeded(difficulty, level, 710)
}

fn seeded(difficulty: Difficulty, level: u8, seed: u64) -> (Life, World) {
    let mut w = World::new(seed);
    platform(&mut w, 0, 0, Block::Stone);
    w.set(0, 116, 0, Block::Bed);
    let mut l = Life::default();
    l.rules.difficulty = difficulty;
    l.spawn_creature([1.5, 116., 0.5], Creature::Villager);
    let village = Village::survey(&l, &w);
    l.raids.admit(difficulty, &village, HOME, level);
    (l, w)
}

fn advance(l: &mut Life, w: &mut World, n: usize) {
    let observer = Observer::at(WATCH);
    for _ in 0..n {
        l.time += 1;
        l.tick_spawners(w, &[observer]);
    }
}

#[test]
fn first_wave_waits_three_hundred_ticks_on_loaded_ground() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    let count = w.loaded_count();
    advance(&mut l, &mut w, 299);
    assert_eq!(l.entities.len(), 1);
    advance(&mut l, &mut w, 1);
    let bowmen = l
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Creature(Creature::Pillager)))
        .count();
    assert!((4..=5).contains(&bowmen), "{bowmen} bowmen");
    assert_eq!(w.loaded_count(), count);
}

#[test]
fn adult_vindicator_captain_has_a_distinct_coat() {
    use Creature::*;
    let mut resident = ActorView::staged(1, [0.; 3], Body::Creature(Vindicator), Form::Captain);
    assert!(resident.valid_pose());
    assert_eq!(resident.form.coat(), 1);
    resident.body = Body::Young(Vindicator);
    assert!(!resident.valid_pose());
    resident.body = Body::Creature(Evoker);
    assert!(!resident.valid_pose());
    resident.body = Body::Creature(Vindicator);
    resident.paint(2);
    assert!(!resident.valid_pose());
}

fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

fn clear(l: &mut Life) {
    l.entities.retain(|e| !l.raids.contains(e.id));
}

#[test]
fn fatal_knockback_crossing_the_boundary_does_not_change_the_bottle() {
    for (x, dir, expected) in [(95.98, 1., 0), (96.02, -1., 1)] {
        let (mut l, mut w) = start(Difficulty::Normal, 1);
        platform(&mut w, 6, 0, Block::Stone);
        for x in 90..96 {
            w.set(x, 115, 0, Block::Stone);
        }
        l.entity([x, 116., 0.5], Body::Creature(Creature::Pillager), 1);
        l.entities.last_mut().unwrap().lead_patrol();
        let aim = Aim {
            feet: [x - dir * 2., 116., 0.5],
            direction: [dir, 0., 0.],
            slot: 0,
            can_place: false,
            hit: None,
        };
        let mut player = Explorer::default();
        l.act(&mut w, &mut player, aim, false, Some(Command::Attack));
        assert!(player.journal.has(crate::progress::Goal::VoluntaryExile));
        let drops: Vec<_> = l
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some((e.at, s)),
                _ => None,
            })
            .collect();
        let at = drops.iter().find(|(_, s)| s.is_ominous_banner()).unwrap().0;
        assert!((at[0] - x) * dir > 0.3);
        assert_eq!(drops.iter().filter(|(_, s)| s.id == 677).count(), expected);
    }
}

#[test]
fn captain_bottles_depend_on_the_death_site_even_across_reload() {
    use Creature::*;
    let (mut active, mut w) = start(Difficulty::Normal, 1);
    advance(&mut active, &mut w, 300);
    let leader = active
        .entities
        .iter()
        .position(|e| e.raid_captain())
        .unwrap();
    for kind in [Pillager, Vindicator] {
        for enrolled in [false, true] {
            for (distance, lost, expired) in [
                (95, false, false),
                (96, false, false),
                (112, false, false),
                (5, true, false),
                (5, true, true),
            ] {
                let mut l = reload(&active);
                let [x, y, z] = l.raids.0[0].center;
                l.entities[leader].at = [(x + distance) as f32 + 0.5, y as f32, z as f32 + 0.5];
                l.entities[leader].body = Body::Creature(kind);
                if !enrolled {
                    l.raids.0[0].members.remove(&l.entities[leader].id);
                }
                if lost {
                    l.raids.0[0].outcome = Outcome::Defeat;
                    advance(&mut l, &mut w, if expired { 600 } else { 599 });
                }
                let mut l = reload(&l);
                let e = l.entities.remove(leader);
                assert_eq!(l.raids.contains(e.id), enrolled && !expired);
                l.finish_creature(&mut w, e, 3);
                let mut l = reload(&l);
                advance(&mut l, &mut w, 20);
                let drops: Vec<_> = l
                    .entities
                    .iter()
                    .filter_map(|e| match e.body {
                        Body::Drop(stack) => Some(stack),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    drops
                        .iter()
                        .filter(|s| **s == Stack::ominous_banner())
                        .count(),
                    1
                );
                assert_eq!(
                    drops.iter().filter(|s| s.id == 677).count(),
                    usize::from(kind == Pillager && (distance >= 96 || expired))
                );
            }
        }
    }
}

#[test]
fn consecutive_waves_have_a_single_banner_and_only_enrolled_deaths_advance_them() {
    use Creature::*;
    for (difficulty, groups) in [
        (Difficulty::Easy, 3),
        (Difficulty::Normal, 5),
        (Difficulty::Hard, 7),
    ] {
        for level in [1, 2] {
            let (mut l, mut w) = start(difficulty, level);
            let loaded = w.loaded_count();
            let waves = groups + u8::from(level > 1);
            let mut previous = 0;
            for round in 1..=waves {
                advance(&mut l, &mut w, if round == 1 { 299 } else { 300 });
                assert_eq!(l.raids.0[0].wave, round - 1);
                assert_eq!(l.raids.0[0].cooldown, 1);
                let mut resumed = reload(&l);
                advance(&mut l, &mut w, 1);
                advance(&mut resumed, &mut w, 1);
                assert_eq!(
                    serde_json::to_value(&l).unwrap(),
                    serde_json::to_value(&resumed).unwrap()
                );
                let raid = &l.raids.0[0];
                assert_eq!(raid.wave, round);
                assert_eq!(raid.members.len(), l.entities.len() - 1);
                assert!(raid.members.first().is_some_and(|id| *id > previous));
                previous = l.next_id;
                riders::assert_formation(&l, round);
                let n = |kind: Creature| {
                    l.entities
                        .iter()
                        .filter(|e| !l.jockeys.iter().any(|j| j.rider == e.id))
                        .filter(|e| matches!(e.body,Body::Creature(k) if k==kind))
                        .count()
                };
                let axes = n(Vindicator);
                let bows = n(Pillager);
                let captains = l
                    .entities
                    .iter()
                    .filter(|e| e.raid_captain())
                    .collect::<Vec<_>>();
                assert_eq!(captains.len(), 1);
                assert_eq!(captains[0].patrol_captain(), axes == 0);
                let wave = usize::from(round.min(groups));
                let bonus = if difficulty == Difficulty::Hard { 2 } else { 1 };
                let a = [0, 0, 2, 0, 1, 4, 2, 5][wave];
                let b = [0, 4, 3, 3, 4, 4, 4, 2][wave];
                assert!((a..=a + bonus).contains(&axes));
                assert!((b..=b + bonus).contains(&bows));
                assert_eq!(n(Evoker), [0, 0, 0, 0, 0, 1, 1, 2][wave]);
                let witches = [0, 0, 0, 0, 3, 0, 0, 1][wave];
                let extra = usize::from(groups > 3 && round > 2 && round != 4);
                assert!((witches..=witches + extra).contains(&n(Witch)));
                let beasts = [0, 0, 0, 1, 0, 1, 0, 2][wave];
                assert!(
                    (beasts..=beasts + usize::from(groups > 3 && round > groups))
                        .contains(&n(Ravager))
                );
                assert!(raid.total_health > 0);
                assert_eq!(
                    raid.total_health,
                    l.entities
                        .iter()
                        .filter(|e| raid.members.contains(&e.id))
                        .map(|e| u32::from(e.health))
                        .sum::<u32>()
                );
                let mut bodies = Vec::new();
                for e in l.entities.iter().skip(1) {
                    let mob = Mob {
                        id: e.id,
                        ..e.collision_body().unwrap()
                    };
                    assert!(l.clear_of_travelers(&w, mob, &[WATCH]));
                    assert!(!bodies.iter().any(|&other: &Mob| {
                        mob.overlaps(other)
                            && !l
                                .jockeys
                                .iter()
                                .any(|j| j.contains(e.id) && j.contains(other.id))
                    }));
                    bodies.push(mob);
                }
                for feet in [WATCH, [4., 116., 4.]] {
                    let actors = resumed.visible(feet);
                    assert_eq!(actors.iter().filter(|e| e.raid_captain()).count(), 1);
                    assert_eq!(
                        actors
                            .iter()
                            .filter(|e| raid.members.contains(&e.id))
                            .count(),
                        raid.members.len()
                    );
                }
                l = reload(&l);
                let last = l.next_id;
                l.entities
                    .retain(|e| !l.raids.contains(e.id) || e.id == last);
                l.sync_jockeys();
                advance(&mut l, &mut w, 2);
                assert_eq!(l.raids.0[0].members, BTreeSet::from([last]));
                assert_eq!(l.raids.0[0].cooldown, 0);
                clear(&mut l);
            }
            l.spawn_creature(WATCH, Vex);
            advance(&mut l, &mut w, 39);
            assert_eq!(l.raids.0[0].outcome, Outcome::Ongoing);
            advance(&mut l, &mut w, 1);
            assert_eq!(l.raids.0[0].outcome, Outcome::Victory);
            l = reload(&l);
            advance(&mut l, &mut w, 599);
            assert!(!l.raids.empty());
            advance(&mut l, &mut w, 1);
            assert!(l.raids.empty());
            assert_eq!(w.loaded_count(), loaded);
        }
    }
}

#[test]
fn disabled_unloaded_or_lost_villages_do_not_produce_a_wave() {
    let (l, mut w) = start(Difficulty::Hard, 1);
    assert!(start(Difficulty::Peaceful, 1).0.raids.empty());
    let mut unloaded = World::new(w.seed());
    let mut paused = l.clone();
    advance(&mut paused, &mut unloaded, 301);
    assert_eq!(paused.raids.0[0].cooldown, 300);
    assert_eq!(unloaded.loaded_count(), 0);
    for rule in [0, 1, 2] {
        let mut copy = l.clone();
        match rule {
            0 => copy.rules.difficulty = Difficulty::Peaceful,
            1 => copy.rules.spawn_monsters = false,
            _ => copy.raids.0[0].active_ticks = 47_999,
        }
        advance(&mut copy, &mut w, 1);
        assert!(copy.raids.empty());
        assert_eq!(copy.entities.len(), 1);
    }
    let mut during = l.clone();
    advance(&mut during, &mut w, 300);
    assert!(during.entities.len() > 1);
    w.set(0, 116, 0, Block::Air);
    advance(&mut paused, &mut w, 1);
    assert!(paused.raids.empty());
    advance(&mut during, &mut w, 1);
    assert_eq!(during.raids.0[0].outcome, Outcome::Defeat);
    let mut saved = reload(&during);
    advance(&mut saved, &mut w, 600);
    assert!(saved.raids.empty());
}

#[test]
fn sites_need_loaded_margins_and_room_for_the_whole_wave() {
    for reason in ["glass", "narrow", "capacity", "margin"] {
        let (mut l, mut w) = start(Difficulty::Normal, 2);
        advance(&mut l, &mut w, 299);
        let [x, y, z] = l.raids.0[0].site.unwrap();
        match reason {
            "glass" | "narrow" => {
                for i in 0..16 {
                    for j in 0..16 {
                        if reason == "glass" || (x, z) != (i, j) {
                            w.set(i, y - 1, j, Block::Glass);
                        }
                    }
                }
            }
            "capacity" => {
                while l.entities.len() < 253 {
                    l.drop_stack(WATCH, Stack::one(1));
                }
            }
            _ => {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        if dx != 0 || dz != 0 {
                            w.unload(ChunkPos { x: dx, z: dz });
                        }
                    }
                }
            }
        }
        let residents = l.entities.len();
        let columns = w.loaded_count();
        advance(&mut l, &mut w, 1);
        assert!(l.raids.empty(), "{reason}");
        assert_eq!(l.entities.len(), residents);
        assert_eq!(w.loaded_count(), columns);
    }
}

#[test]
fn departure_at_a_hundred_twelve_releases_only_the_distant_member() {
    let (mut l, mut w) = start(Difficulty::Hard, 1);
    advance(&mut l, &mut w, 300);
    let id = l.entities[1].id;
    l.entities[1].at = [111.9, 116., 0.];
    advance(&mut l, &mut w, 20);
    assert!(l.raids.contains(id));
    l.entities[1].at = [112., 116., 0.];
    let observer = Observer::at([250., 116., 0.5]);
    l.retire_wildlife(&w, &[observer]);
    assert!(l.entities.iter().any(|e| e.id == id));
    advance(&mut l, &mut w, 19);
    assert!(l.raids.contains(id));
    advance(&mut l, &mut w, 1);
    assert!(!l.raids.contains(id));
    assert!(!l.raids.0[0].members.is_empty());
    w.install(ChunkPos { x: 7, z: 0 }, Column::empty_for(w.generator()));
    l.retire_wildlife(&w, &[observer]);
    assert!(!l.entities.iter().any(|e| e.id == id));
    assert!(l.entities.iter().any(|e| l.raids.contains(e.id)));
}

#[test]
fn the_last_live_departure_can_launch_a_wave_on_the_range_check_itself() {
    let (mut l, mut w) = start(Difficulty::Easy, 1);
    advance(&mut l, &mut w, 319);
    let old = l.raids.0[0].members.clone();
    for (keep, range, wave, delay) in [
        (0, 113., 1, 300),
        (1, 111.9, 1, 0),
        (1, 112., 2, 0),
        (old.len(), 113., 2, 0),
    ] {
        let mut host = reload(&l);
        host.entities.truncate(1 + keep);
        for e in host.entities.iter_mut().skip(1) {
            e.at = [range, 116., 0.5];
        }
        advance(&mut host, &mut w, 1);
        let r = &host.raids.0[0];
        assert_eq!(
            (r.wave, r.cooldown),
            (wave, delay),
            "remaining {keep}, at {range}"
        );
        if wave == 2 {
            assert!(!r.members.is_empty() && r.members.is_disjoint(&old));
        }
    }
}

#[test]
fn a_range_check_does_not_count_as_an_empty_tick_for_victory() {
    let (mut l, mut w) = start(Difficulty::Easy, 1);
    advance(&mut l, &mut w, 319);
    for wave in [2, 3] {
        for e in l.entities.iter_mut().skip(1) {
            e.at = [113., 116., 0.5];
        }
        advance(&mut l, &mut w, 1);
        assert_eq!(l.raids.0[0].wave, wave);
        assert_eq!(l.raids.0[0].settling, 0);
        advance(&mut l, &mut w, 19);
    }
    for e in l.entities.iter_mut().skip(1) {
        e.at = [113., 116., 0.5];
    }
    advance(&mut l, &mut w, 1);
    assert!(l.raids.0[0].members.is_empty());
    assert_eq!(l.raids.0[0].settling, 0);
    advance(&mut l, &mut w, 40);
    assert_eq!(l.raids.0[0].outcome, Outcome::Ongoing);
    advance(&mut l, &mut w, 1);
    assert_eq!(l.raids.0[0].outcome, Outcome::Victory);
}

#[test]
fn stored_wave_members_are_unique_and_cannot_be_replayed_during_preparation() {
    let (mut l, mut w) = start(Difficulty::Easy, 1);
    advance(&mut l, &mut w, 300);
    for case in ["initial", "waiting", "duplicate"] {
        let mut state = serde_json::to_value(&l).unwrap();
        let r = &mut state["raids"][0];
        match case {
            "initial" => {
                r["wave"] = 0.into();
                r["cooldown"] = 200.into();
            }
            "waiting" => r["cooldown"] = 300.into(),
            _ => {
                let id = r["members"][0].clone();
                r["members"].as_array_mut().unwrap().push(id);
            }
        }
        assert!(serde_json::from_value::<Life>(state).is_err(), "{case}");
    }
}

#[test]
fn an_isolated_outer_pad_can_supply_the_whole_first_wave() {
    let mut entered = 0;
    for seed in (0..=172_900).step_by(1729) {
        let (mut l, mut w) = seeded(Difficulty::Normal, 1, seed);
        platform(&mut w, 6, 0, Block::Stone);
        for i in 0..16 {
            for j in 0..16 {
                w.set(i, 115, j, Block::Glass);
            }
        }
        let count = w.loaded_count();
        advance(&mut l, &mut w, 1);
        let Some([x, y, z]) = l.raids.0[0].site else {
            continue;
        };
        assert!((96..112).contains(&x) && (0..16).contains(&z) && y == 116);
        advance(&mut l, &mut w, 298);
        assert_eq!(l.entities.len(), 1);
        let mut resumed = reload(&l);
        advance(&mut resumed, &mut w, 1);
        assert!(resumed.entities.len() >= 5);
        for e in resumed.entities.iter().skip(1) {
            assert_eq!(
                ChunkPos::at(cell(e.at)[0], cell(e.at)[2]),
                ChunkPos { x: 6, z: 0 }
            );
        }
        // The same cached site becomes invalid before deployment.
        for i in 96..112 {
            for j in 0..16 {
                w.set(i, 115, j, Block::Glass);
            }
        }
        advance(&mut l, &mut w, 1);
        assert!(l.raids.empty());
        assert_eq!(l.entities.len(), 1);
        assert_eq!(w.loaded_count(), count);
        entered += 1;
    }
    assert!((1..101).contains(&entered));
}

#[test]
fn independent_villages_do_not_share_rosters_clocks_or_destinations() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    platform(&mut w, 10, 0, Block::Stone);
    w.set(160, 116, 0, Block::Bed);
    l.spawn_creature([161.5, 116., 0.5], Creature::Villager);
    l.raids.admit(
        Difficulty::Normal,
        &Village::survey(&l, &w),
        [160, 116, 0],
        2,
    );
    let count = w.loaded_count();
    advance(&mut l, &mut w, 300);
    let mut l = reload(&l);
    assert_eq!(l.raids.0.len(), 2);
    let left = l.raids.0[0].members.clone();
    let right = l.raids.0[1].members.clone();
    assert!(!left.is_empty() && !right.is_empty() && left.is_disjoint(&right));
    let mut bad = l.clone();
    bad.raids.0[1].members.insert(*left.first().unwrap());
    assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&bad).unwrap()).is_err());
    l.entities.retain(|e| !left.contains(&e.id));
    advance(&mut l, &mut w, 2);
    assert_eq!(l.raids.0[0].cooldown, 299);
    assert_eq!(l.raids.0[1].members, right);
    assert_eq!(l.raids.0[1].cooldown, 0);
    assert_eq!(w.loaded_count(), count);

    let village = Village::survey(&l, &w);
    let old = [32, 116, 0];
    let first = village.relocate(old, &BTreeSet::new()).unwrap();
    let alternative = village.relocate(old, &[first].into()).unwrap();
    assert_ne!(first, alternative);
    assert!(village.contains(first) && village.contains(alternative));
}

#[test]
fn interrupting_an_event_cannot_forge_its_progress_or_landing() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    advance(&mut l, &mut w, 299);
    for (field, value) in [
        ("cooldown", serde_json::json!(0)),
        ("active_ticks", serde_json::json!(48_000)),
        ("site", serde_json::json!([0, 116, i32::MAX])),
        ("site", serde_json::json!([0, 213, 0])),
        ("members", serde_json::json!([0])),
        ("wave", serde_json::json!(6)),
        ("settling", serde_json::json!(1)),
        ("outcome", serde_json::json!("Victory")),
        ("outcome", serde_json::json!("Defeat")),
        ("celebration", serde_json::json!(600)),
    ] {
        let mut state = serde_json::to_value(&l).unwrap();
        state["raids"][0][field] = value;
        assert!(serde_json::from_value::<Life>(state).is_err(), "{field}");
    }
}

#[test]
fn two_observers_see_one_wave_after_drinking_crossing_and_reopening() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    l.raids = Raids::default();
    l.rules.spawn_animals = false;
    l.set_world_time(6000);
    // Keep the resident near its bed while leaving both blocks above it free.
    l.entities[0].at = [2.5, 116., 0.5];
    for (x, z) in [(1, 0), (3, 0), (2, -1), (2, 1)] {
        for y in 116..=119 {
            w.set(x, y, z, Block::Stone);
        }
    }
    assert!(Village::survey(&l, &w).contains(HOME));
    let mut a = Explorer {
        owner: 24,
        ..Explorer::default()
    };
    let b = Explorer {
        owner: 25,
        ..Explorer::default()
    };
    let mut p = Player::new(77);
    p.feet = WATCH;
    let mut q = Player::new(78);
    q.feet = [5.5, 116., 5.5];
    a.pack.items.belt[0] = Some(Stack::one(677));
    let aim = Aim {
        feet: WATCH,
        slot: 0,
        direction: [1., 0., 0.],
        can_place: false,
        hit: None,
    };
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    l.time += 32;
    l.act(&mut w, &mut a, aim, false, None);
    assert!(a.pack.items.belt[0].is_none());
    for t in 1..=901 {
        l.tick_players(&mut w, [(&a, &p), (&b, &q), (&a, &p)]);
        match t {
            600 => assert!(l.raids.empty()),
            601 => assert_eq!(l.raids.0[0].cooldown, 300),
            900 => {
                assert_eq!(l.raids.0[0].cooldown, 1);
                l = reload(&l);
            }
            _ => {}
        }
    }
    assert_eq!(l.raids.0.len(), 1);
    let raid = &l.raids.0[0];
    assert_eq!(raid.wave, 1);
    assert!(raid.members.len() >= 4);
    for feet in [p.feet, q.feet] {
        let seen: BTreeSet<_> = l
            .visible(feet)
            .iter()
            .filter_map(|e| raid.members.contains(&e.id).then_some(e.id))
            .collect();
        assert_eq!(seen, raid.members);
    }
}
