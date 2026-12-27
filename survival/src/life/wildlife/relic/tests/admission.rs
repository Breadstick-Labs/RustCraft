use super::*;
use rustcraft_voxel::{ChunkPos, Column};

fn home(g: Generator) -> (Life, World) {
    let mut l = Life::default();
    let mut w = World::with_generator(94, g);
    w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(g));
    w.set(0, 115, 0, Block::Stone);
    w.set(0, 116, 0, Block::Bed);
    l.spawn_creature([1.5, 116., 0.5], Creature::Villager);
    (l, w)
}

fn drink(l: &mut Life, w: &mut World, actor: &mut Explorer, id: u16) {
    actor.pack.items.belt[0] = Some(Stack::one(id));
    let aim = Aim { hit: None, ..aim() };
    l.act(w, actor, aim, false, Some(Command::Use));
    l.time += 32;
    l.act(w, actor, aim, false, None);
    assert!(!actor.pack.items.belt[0].is_some_and(|s| s.id == id));
}

#[test]
fn entering_claimed_sections_uses_bad_omen_before_a_trial_can_spend_it() {
    let (mut l, mut w) = home(Generator::CURRENT);
    let mut actor = player(33);
    drink(&mut l, &mut w, &mut actor, 677);
    let mut watch = observer(33);
    watch.feet = [32., 116., 0.5];
    step(&mut l, &mut w, &[watch]);
    assert!(l.relics.omens.contains_key(&33));
    watch.feet = [31.5, 116., 0.5];
    step(&mut l, &mut w, &[watch]);
    assert!(!l.relics.omens.contains_key(&33));
    assert!(l.change(&mut w, P, Block::TrialBreezeSpawner.trial_pose(false, 1)));
    assert_eq!(
        step(&mut l, &mut w, &[observer(33)]),
        Block::TrialBreezeSpawner.trial_pose(false, 2)
    );
}

fn bottle(l: &mut Life, actor: &mut Explorer, meta: u64) {
    actor.pack.items.belt[0] = Some(Stack {
        meta,
        ..Stack::one(677)
    });
    l.drink_omen(actor, aim());
}

fn saved(l: &Life) -> serde_json::Value {
    serde_json::to_value(l).unwrap()
}

fn advance(l: &mut Life, w: &mut World, observers: &[Observer], ticks: usize) {
    for _ in 0..ticks {
        l.time += 1;
        l.tick_spawners(w, observers);
    }
}

#[test]
fn admission_uses_the_original_entry_and_six_hundred_online_ticks_even_after_reload() {
    let (mut l, mut w) = home(Generator::CURRENT);
    drink(&mut l, &mut w, &mut player(33), 677);
    advance(&mut l, &mut w, &[observer(33)], 1);
    let pending = &l.relics.raid_omens[&33];
    assert_eq!((pending.entry, pending.remaining), ([8, 116, 10], 600));
    let mut away = observer(33);
    away.feet = [105.5, 116., 0.5];
    let loaded = w.loaded_count();
    advance(&mut l, &mut w, &[away, away], 300);
    advance(&mut l, &mut w, &[observer(22)], 301);
    assert_eq!(l.relics.raid_omens[&33].remaining, 300);
    assert!(l.raids.empty());
    assert_eq!(w.loaded_count(), loaded);
    reload(&mut l, &mut w);
    // Resident columns are loaded on demand after restoring the world.
    assert_eq!(w.get(0, 116, 0), Block::Bed);
    let loaded = w.loaded_count();
    advance(&mut l, &mut w, &[away], 299);
    assert!(l.raids.empty());
    assert_eq!(l.relics.raid_omens[&33].remaining, 1);
    advance(&mut l, &mut w, &[away], 1);
    assert!(l.relics.raid_omens.is_empty());
    let save = saved(&l);
    let raids = save["raids"].as_array().unwrap();
    assert_eq!(raids.len(), 1);
    assert_eq!(raids[0]["center"], serde_json::json!([0, 116, 0]));
    assert_eq!(raids[0]["groups"], 5);
    assert_eq!(raids[0]["cooldown"], 300);
    assert_eq!(w.loaded_count(), loaded);
    assert_eq!(
        saved(&serde_json::from_value::<Life>(save.clone()).unwrap())["raids"],
        save["raids"]
    );
}

#[test]
fn village_rewards_follow_pending_omens_and_keep_their_own_online_clock() {
    use crate::travel::Dimension;
    let (mut l, mut w) = home(Generator::CURRENT);
    let (mut nether, mut dark) = home(Generator::Nether);
    nether.time = 70_000;
    let mut a = player(33);
    let mut watch = observer(33);
    watch.position_only = false;
    bottle(&mut l, &mut a, 0);
    l.relics.award_hero(33, 5);
    advance(&mut l, &mut w, &[watch, watch], 2);
    assert_eq!(l.relics.raid_omens[&33].remaining, 599);
    assert_eq!(saved(&l)["relics"]["heroes"]["33"][4], 47_998);
    l.relics.award_hero(33, 1);
    let check = |l: &Life, n: &Life, a: &Explorer| {
        Life::check_custody(
            [(Dimension::Overworld, l), (Dimension::Nether, n)].into_iter(),
            [a].into_iter(),
        )
    };
    assert!(check(&l, &nether, &a).is_ok());
    nether.bring_homes(l.take_homes(&a));
    nether.bring_homes(l.take_homes(&a));
    assert_eq!(l.relics.hero_level(33), 0);
    assert!(check(&l, &nether, &a).is_err());
    a.journey.dimension = Dimension::Nether;
    assert!(check(&l, &nether, &a).is_ok());
    assert_eq!(nether.relics.hero_level(33), 5);
    advance(&mut nether, &mut dark, &[observer(12)], 3);
    assert_eq!(saved(&nether)["relics"]["heroes"]["33"][4], 47_998);
    advance(&mut nether, &mut dark, &[watch], 1);
    l.bring_homes(nether.take_homes(&a));
    assert!(nether.relics.empty());
    assert_eq!(l.relics.raid_omens[&33].remaining, 598);
    assert_eq!(saved(&l)["relics"]["heroes"]["33"][4], 47_997);
    for _ in 0..47_996 {
        l.relics.tick_heroes(&[watch, watch]);
    }
    assert_eq!(l.relics.hero_level(33), 5);
    l.relics.tick_heroes(&[watch]);
    assert_eq!(l.relics.hero_level(33), 1);
    l.relics.tick_heroes(&[watch]);
    assert_eq!(l.relics.hero_level(33), 1);
    l.relics.tick_heroes(&[watch]);
    assert_eq!(l.relics.hero_level(33), 0);
}

#[test]
fn milk_and_death_cancel_only_their_own_raid_omen() {
    let (mut l, mut w) = home(Generator::CURRENT);
    let (mut a, mut b, mut c) = (player(33), player(22), player(11));
    for actor in [&mut a, &mut b, &mut c] {
        drink(&mut l, &mut w, actor, 677);
        l.relics.award_hero(actor.owner, 4);
    }
    let watch = [observer(11), observer(22), observer(33)];
    advance(&mut l, &mut w, &watch, 600);
    assert!(l.raids.empty());
    assert_eq!(l.relics.raid_omens.len(), 3);
    drink(&mut l, &mut w, &mut b, 335);
    assert!(l.hit_player(&mut a, FEET, 100, false));
    assert!(!l.relics.raid_omens.contains_key(&33));
    assert!(!l.relics.raid_omens.contains_key(&22));
    assert_eq!(l.relics.hero_level(33), 0);
    assert_eq!(l.relics.hero_level(22), 0);
    assert_eq!(l.relics.hero_level(11), 4);
    advance(&mut l, &mut w, &watch, 1);
    assert_eq!(saved(&l)["raids"][0]["level"], 1);
    drink(&mut l, &mut w, &mut c, 335);
    assert!(!l.raids.empty());
}

#[test]
fn simultaneous_omens_share_a_raid_up_to_level_five() {
    let (mut l, mut w) = home(Generator::CURRENT);
    let mut a = player(33);
    let mut b = player(22);
    bottle(&mut l, &mut a, 2);
    bottle(&mut l, &mut b, 3);
    let mut creative = observer(22);
    creative.vulnerable = false;
    advance(&mut l, &mut w, &[creative, observer(33)], 601);
    let save = saved(&l);
    assert_eq!(save["raids"].as_array().unwrap().len(), 1);
    assert_eq!(save["raids"][0]["level"], 5);
    bottle(&mut l, &mut a, 0);
    advance(&mut l, &mut w, &[observer(33)], 1);
    assert!(l.relics.omens.contains_key(&33));
    assert!(l.relics.raid_omens.is_empty());
}

#[test]
fn travel_moves_each_owner_once_and_keeps_the_capture_across_clocks() {
    let (mut l, mut w) = home(Generator::CURRENT);
    let (mut nether, mut dark) = home(Generator::Nether);
    nether.time = 30_000;
    let mut a = player(33);
    let mut b = player(22);
    bottle(&mut l, &mut a, 2);
    bottle(&mut l, &mut b, 0);
    advance(&mut l, &mut w, &[observer(33)], 101);
    // A destination occupied at every candidate denies the host's gate preflight.
    let trip = crate::travel::Travel {
        from: [0, 116, 0],
        dest: crate::travel::Dimension::Nether,
        return_home: false,
    };
    let residents = [0, 1, 2, 4, 8, 16].into_iter().flat_map(|r| {
        [-r, 0, r].into_iter().flat_map(move |x| {
            [-r, 0, r].into_iter().flat_map(move |z| {
                (0..128)
                    .step_by(2)
                    .map(move |y| [x as f32 + 0.5, y as f32, z as f32 + 0.5])
            })
        })
    });
    assert!(!nether.ensure_gate(&mut dark, trip, residents));
    assert!(nether.relics.empty());
    assert_eq!(l.relics.raid_omens[&33].remaining, 500);
    assert!(nether.ensure_gate(&mut dark, trip, std::iter::empty()));
    l.depart_world(&mut w, &mut a, FEET);
    assert_eq!(l.relics.raid_omens[&33].remaining, 500);
    assert!(nether.relics.empty());
    nether.bring_homes(l.take_homes(&a));
    nether.bring_homes(l.take_homes(&a));
    assert!(l.relics.raid_omens.is_empty());
    assert_eq!(nether.relics.raid_omens.len(), 1);
    assert!(l.relics.omens.contains_key(&22));
    assert!(!nether.relics.omens.contains_key(&22));
    advance(&mut nether, &mut dark, &[observer(33)], 499);
    let mut branch = nether.clone();
    advance(&mut branch, &mut dark, &[observer(33)], 1);
    assert!(branch.raids.empty());
    assert!(branch.relics.raid_omens.is_empty());
    l.bring_homes(nether.take_homes(&a));
    assert!(nether.relics.empty());
    advance(&mut l, &mut w, &[observer(33)], 1);
    assert_eq!(saved(&l)["raids"][0]["level"], 3);
    let left = l.relics.omens[&22].bad_until.into_iter().max().unwrap() - l.time;
    nether.bring_homes(l.take_homes(&b));
    assert_eq!(
        nether.relics.omens[&22]
            .bad_until
            .into_iter()
            .max()
            .unwrap()
            - nether.time,
        left
    );
    assert!(!l.raids.empty());
    assert!(nether.raids.empty());
}

#[test]
fn admission_needs_an_active_player_monsters_and_claimed_sites() {
    let (mut l, mut w) = home(Generator::CURRENT);
    bottle(&mut l, &mut player(33), 0);
    let mut inactive = observer(33);
    inactive.active = false;
    advance(&mut l, &mut w, &[inactive], 1);
    l.rules.difficulty = Difficulty::Peaceful;
    advance(&mut l, &mut w, &[observer(33)], 1);
    l.rules.difficulty = Difficulty::Hard;
    l.rules.spawn_monsters = false;
    advance(&mut l, &mut w, &[observer(33)], 1);
    l.rules.spawn_monsters = true;
    w.set(0, 116, 0, Block::Air);
    advance(&mut l, &mut w, &[observer(33)], 1);
    w.set(0, 116, 0, Block::Bed);
    l.entities.clear();
    advance(&mut l, &mut w, &[observer(33)], 1);
    assert!(l.relics.raid_omens.is_empty());
    assert!(l.relics.omens.contains_key(&33));
    l.spawn_creature([1.5, 116., 0.5], Creature::Villager);
    advance(&mut l, &mut w, &[observer(33)], 600);
    assert_eq!(l.relics.raid_omens[&33].remaining, 1);
    l.rules.difficulty = Difficulty::Peaceful;
    advance(&mut l, &mut w, &[observer(33)], 1);
    assert!(l.relics.empty());
    assert!(l.raids.empty());
}

#[test]
fn valid_omen_levels_survive_saves_and_weak_bottles_do_not_refresh_them() {
    let (mut l, mut w) = home(Generator::CURRENT);
    let mut a = player(33);
    bottle(&mut l, &mut a, 3);
    l.time = 1;
    bottle(&mut l, &mut a, 1);
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(l.relics.omens[&33].bad_until[3], 120_000);
    assert_eq!(l.relics.omens[&33].bad_level(l.time), Some(4));
    bottle(&mut l, &mut a, 4);
    assert_eq!(l.relics.omens[&33].bad_until[4], 120_001);
    let mut legacy = saved(&l);
    legacy["relics"]["omens"]["33"] = serde_json::json!({"trial":false,"until":120001});
    let old = serde_json::from_value::<Life>(legacy).unwrap();
    assert_eq!(old.relics.omens[&33].bad_level(old.time), Some(1));
    advance(&mut l, &mut w, &[observer(33)], 1);
    for (field, value) in [("amplifier", 5), ("remaining", 0), ("remaining", 601)] {
        let mut broken = saved(&l);
        broken["relics"]["raid_omens"]["33"][field] = value.into();
        assert!(serde_json::from_value::<Life>(broken).is_err());
    }
    advance(&mut l, &mut w, &[observer(33)], 600);
    for (field, value) in [("level", 0), ("level", 6), ("groups", 4), ("cooldown", 301)] {
        let mut broken = saved(&l);
        broken["raids"][0][field] = value.into();
        assert!(serde_json::from_value::<Life>(broken).is_err());
    }
}

#[test]
fn raid_entries_and_centers_must_be_reachable_and_centers_unique() {
    let (mut l, mut w) = home(Generator::CURRENT);
    bottle(&mut l, &mut player(33), 0);
    advance(&mut l, &mut w, &[observer(33)], 1);
    let pending = saved(&l);
    advance(&mut l, &mut w, &[observer(33)], 600);
    let admitted = saved(&l);
    for (point, legal) in [
        ([i32::MAX, i32::MIN, i32::MIN], false),
        ([-16_000_000, 116, 0], false),
        ([0, 116, 16_000_000], false),
        ([0, -81, 0], false),
        ([0, 336, 0], false),
        ([15_999_999, -80, -15_999_999], true),
        ([-15_999_999, 335, 15_999_999], true),
    ] {
        let mut state = pending.clone();
        state["relics"]["raid_omens"]["33"]["entry"] = serde_json::json!(point);
        assert_eq!(
            serde_json::from_value::<Life>(state).is_ok(),
            legal,
            "{point:?}"
        );
        let mut state = admitted.clone();
        state["raids"][0]["center"] = serde_json::json!(point);
        assert_eq!(
            serde_json::from_value::<Life>(state).is_ok(),
            legal,
            "{point:?}"
        );
    }
    let mut state = admitted.clone();
    state["raids"]
        .as_array_mut()
        .unwrap()
        .push(admitted["raids"][0].clone());
    assert!(serde_json::from_value::<Life>(state.clone()).is_err());
    // Relocated centers may be closer than the initial admission radius.
    state["raids"][1]["center"][0] = 1.into();
    assert!(serde_json::from_value::<Life>(state).is_ok());
}

#[test]
fn a_pending_raid_omen_belongs_to_only_one_layer_per_player() {
    use crate::travel::Dimension;

    let (mut l, mut w) = home(Generator::CURRENT);
    let mut a = player(33);
    let mut b = player(22);
    bottle(&mut l, &mut a, 0);
    advance(&mut l, &mut w, &[observer(33)], 1);
    let mut end = l.clone();
    let check = |end: &Life, b: &Explorer| {
        Life::check_custody(
            [(Dimension::Overworld, &l), (Dimension::End, end)].into_iter(),
            [&a, b].into_iter(),
        )
    };
    assert!(check(&end, &b).is_err());
    let moved = end.relics.raid_omens.remove(&33).unwrap();
    end.relics.raid_omens.insert(22, moved);
    assert!(check(&end, &b).is_err());
    b.journey.dimension = Dimension::End;
    assert!(check(&end, &b).is_ok());
}

#[test]
fn trial_omen_keeps_its_own_duration_and_cannot_start_a_raid() {
    let (mut l, mut w) = home(Generator::CURRENT);
    l.entities.clear();
    assert!(l.change(&mut w, P, Block::TrialBreezeSpawner.trial_pose(false, 1)));
    bottle(&mut l, &mut player(33), 2);
    advance(&mut l, &mut w, &[observer(33)], 1);
    assert!(l.relics.omens[&33].bad_level(l.time).is_none());
    assert_eq!(l.relics.omens[&33].trial_until - l.time, 54_000);
    l.spawn_creature([1.5, 116., 0.5], Creature::Villager);
    advance(&mut l, &mut w, &[observer(33)], 1);
    assert!(l.relics.raid_omens.is_empty());
}
