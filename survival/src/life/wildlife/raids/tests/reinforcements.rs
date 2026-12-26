use super::*;
use Creature::*;
use brain::Focus;

#[test]
fn local_adults_can_join_before_the_first_wave_even_after_a_restart() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    platform(&mut w, 6, 0, Block::Stone);
    let mut expected = BTreeSet::new();
    for (x, k) in [
        (10, Pillager),
        (95, Pillager),
        (4, Vindicator),
        (5, Evoker),
        (6, Illusioner),
        (7, Ravager),
        (8, Witch),
    ] {
        l.spawn_creature([x as f32 + 0.5, 116., 0.5], k);
        expected.insert(l.next_id);
    }
    for (x, k) in [(96, Pillager), (64, Vindicator), (3, Vex)] {
        l.spawn_creature([x as f32 + 0.5, 116., 0.5], k);
    }
    l.spawn_creature([6.5, 116., 3.5], Pillager);
    l.entities.last_mut().unwrap().health = 0;
    l.spawn_creature([7.5, 116., 3.5], Pillager);
    l.entities.last_mut().unwrap().body = Body::Young(Pillager);
    l.admit_natural(&w, [8.5, 116., 3.5], Witch, 4);
    let count = w.loaded_count();
    advance(&mut l, &mut w, 19);
    assert!(l.raids.0[0].members.is_empty());
    let mut copy = reload(&l);
    for host in [&mut l, &mut copy] {
        advance(host, &mut w, 1);
        let raid = &host.raids.0[0];
        assert_eq!(raid.members, expected);
        assert_eq!(raid.cooldown, 280);
        let hp = host
            .entities
            .iter()
            .filter(|e| expected.contains(&e.id))
            .map(|e| u32::from(e.health))
            .sum::<u32>();
        assert_eq!(raid.total_health, hp);
        *host = reload(host);
        assert_eq!(host.raids.0[0].volunteers, expected);
        advance(host, &mut w, 40);
        assert_eq!(host.raids.0[0].cooldown, 280);
        assert_eq!(host.raids.0[0].total_health, hp);
        clear(host);
        advance(host, &mut w, 1);
        assert_eq!(host.raids.0[0].cooldown, 279);
    }
    assert_eq!(w.loaded_count(), count);
    assert_eq!(
        serde_json::to_value(l).unwrap(),
        serde_json::to_value(copy).unwrap()
    );
}

#[test]
fn a_healed_volunteer_can_leave_without_erasing_the_rest_of_the_raid() {
    for (departing, survivor, expected) in [(1, 1, 1), (4, 1, 1), (4, 6, 6)] {
        let (mut l, mut w) = start(Difficulty::Easy, 1);
        for (x, k) in [(3.5, Pillager), (8.5, Vindicator)] {
            l.spawn_creature([x, 116., 1.5], k);
            l.entities.last_mut().unwrap().health = 1;
        }
        advance(&mut l, &mut w, 20);
        assert_eq!(l.raids.0[0].total_health, 2);
        l.entities[1].health = departing;
        l.entities[1].at[0] = 112.5;
        l.entities[2].health = survivor;
        advance(&mut l, &mut w, 20);
        let resumed = reload(&l);
        let raid = &resumed.raids.0[0];
        assert_eq!(raid.members, BTreeSet::from([l.entities[2].id]));
        assert_eq!(raid.volunteers, raid.members);
        assert_eq!(raid.total_health, expected);
    }
}

#[test]
fn existing_trial_and_nearer_village_take_precedence_without_transferring_live_members() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    platform(&mut w, 6, 0, Block::Stone);
    w.set(96, 116, 0, Block::Bed);
    l.spawn_creature([97.5, 116., 0.5], Villager);
    let village = Village::survey(&l, &w);
    l.raids.admit(Difficulty::Normal, &village, [96, 116, 0], 1);
    assert_eq!(l.raids.0.len(), 2);
    l.spawn_creature([91.5, 116., 1.5], Vindicator);
    let volunteer = l.next_id;
    l.spawn_creature([7.5, 116., 1.5], Pillager);
    let trial = l.next_id;
    // Force a conflicting trial claim in the save. Current cages don't
    // normally offer this species.
    let mut saved = serde_json::to_value(&l).unwrap();
    saved["relics"] = serde_json::json!({"waves":[[[8,116,8],{"players":[1],"living":[trial],"spawned":1,"next":42,"cooldown":0,"reward":0}]],"eggs":[],"vaults":[],"claims":[],"omens":{}});
    l = serde_json::from_value(saved).unwrap();
    advance(&mut l, &mut w, 20);
    assert_eq!(l.raids.0[1].members, BTreeSet::from([volunteer]));
    assert!(l.raids.0[0].members.is_empty());
    l.entities
        .iter_mut()
        .find(|e| e.id == volunteer)
        .unwrap()
        .at = [5.5, 116., 3.5];
    advance(&mut l, &mut w, 20);
    assert_eq!(l.raids.0[1].members, BTreeSet::from([volunteer]));
    assert!(l.raids.0[0].members.is_empty());
}

#[test]
fn stale_wild_raiders_need_to_reactivate_and_patrol_roles_end_on_join() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    platform(&mut w, 6, 0, Block::Stone);
    l.time = 1219;
    for (x, since) in [(90.5, 20), (92.5, 19)] {
        l.admit_natural(&w, [x, 116., 1.5], Pillager, 5);
        l.wild_since.insert(l.next_id, since);
    }
    let stale = l.next_id;
    let mob = l.entities[1].collision_body().unwrap();
    let mut b = Brain::new(mob, l.time);
    b.patrol = Some(Box::default());
    let fresh = l.entities[1].id;
    l.brains.insert(fresh, b);
    advance(&mut l, &mut w, 1);
    assert_eq!(l.raids.0[0].members, BTreeSet::from([fresh]));
    assert!(l.brains[&fresh].patrol.is_none());
    advance(&mut l, &mut w, 19);
    l.time += 1;
    l.tick_spawners(&mut w, &[Observer::at([94., 116., 3.])]);
    assert_eq!(l.raids.0[0].members, BTreeSet::from([fresh, stale]));
    let mut forged = l.clone();
    forged.raids.0[0].volunteers.insert(777);
    assert!(serde_json::from_value::<Life>(serde_json::to_value(forged).unwrap()).is_err());
}

#[test]
fn a_distant_member_leaves_a_loaded_spawn_ring_and_engages_before_reaching_center() {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    for x in 2..=7 {
        for z in -1..=1 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in 16..112 {
        for z in 0..16 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    let at = [102.5, 116., 7.5];
    l.spawn_creature(at, Pillager);
    let id = l.next_id;
    l.raids.0[0].members.insert(id);
    l.raids.0[0].volunteers.insert(id);
    l.raids.0[0].total_health = 24;
    let loaded = w.loaded_count();
    let step = |l: &mut Life, w: &mut World, o: Observer| {
        l.time += 1;
        l.tick_spawners(w, &[o]);
        l.wildlife_step(w, &[o]);
    };
    let edge = ChunkPos { x: 7, z: 1 };
    w.unload(edge);
    let mut paused = reload(&l);
    step(&mut paused, &mut w, Observer::at(WATCH));
    assert!(!paused.brains.contains_key(&id));
    assert!(w.loaded(edge).is_none());
    w.install(edge, Column::empty_for(w.generator()));
    for _ in 0..40 {
        step(&mut l, &mut w, Observer::at(WATCH));
    }
    let now = l.entities.iter().find(|e| e.id == id).unwrap().at;
    assert!(now[0] < 95., "{now:?}");
    assert_eq!(l.brains[&id].plan.goal, Goal::Investigate);
    assert_eq!(w.loaded_count(), loaded);
    let target = Observer {
        owner: 72,
        ..Observer::at([now[0], 116., now[2] + 6.])
    };
    step(&mut l, &mut w, target);
    assert_eq!(l.brains[&id].plan.focus, Some(Focus::Player(72)));
}
