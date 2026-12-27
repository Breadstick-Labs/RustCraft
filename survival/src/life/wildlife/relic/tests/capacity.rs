//! Exercise cage timing without running unrelated AI or natural spawns.
use super::*;
use rustcraft_voxel::ChunkPos;

const CAGE: Block = Block::TrialBreezeSpawner;

fn start() -> (Life, World) {
    let (mut l, mut w) = (Life::default(), World::new(64));
    assert!(l.change(&mut w, P, CAGE.trial_pose(false, 1)));
    assert_eq!(
        step(&mut l, &mut w, &[observer(1)]),
        CAGE.trial_pose(false, 2)
    );
    (l, w)
}

fn active_for(l: &mut Life, w: &mut World, ticks: u64) {
    for _ in 0..ticks {
        assert_eq!(step(l, w, &[]), CAGE.trial_pose(false, 2));
    }
}

// Target each actual spawn by ID. Use normal melee damage, hit recovery and
// removal, without requiring the player to travel between the test columns.
fn defeat(l: &mut Life, w: &mut World, actor: &mut Explorer, id: u64) {
    for hit in 0..4 {
        if hit > 0 {
            // Allow a full sword charge between strikes.
            active_for(l, w, 12);
        }
        let i = l.entities.iter().position(|e| e.id == id).unwrap();
        assert!(matches!(
            l.entities[i].body,
            Body::Creature(Creature::Breeze)
        ));
        assert!(l.attack(w, aim(), 663, actor, i));
    }
    assert!(!l.entities.iter().any(|e| e.id == id));
    // Each sword kill pays immediately. Check and collect its rods so
    // the separate, delayed trial reward still has to appear exactly once.
    let loot = drops(l);
    assert_eq!(loot.len(), 1);
    assert_eq!(loot[0].id, crate::alchemy::BREEZE_ROD);
    assert!((1..=2).contains(&loot[0].count));
    assert!(actor.pack.items.insert(loot[0]).is_none());
    l.entities
        .retain(|e| !matches!(e.body, Body::Drop(s) if s == loot[0]));
}

#[test]
fn unloaded_breezes_release_slots_but_both_deaths_are_required_for_one_reward() {
    let (mut l, mut w) = start();
    active_for(&mut l, &mut w, 20);
    assert_eq!(l.entities.len(), 1);
    let first = l.entities[0].id;
    // Distance alone must not free a slot. The negative fractional X
    // belongs to the column west of the -80 boundary.
    let west = ChunkPos::at(-81, 8);
    w.column(west);
    l.entities[0].at = [-80.25, 116., 8.5];
    active_for(&mut l, &mut w, 20);
    assert_eq!(l.entities.len(), 1);
    w.unload(west);
    active_for(&mut l, &mut w, 1);
    assert!(w.loaded(west).is_none());
    assert_eq!(l.entities.len(), 2);
    let second = l.entities[1].id;
    assert_ne!(first, second);

    // Leave both mobs outside the resident set after restoring the cage.
    // Neither the total spawn budget nor the victory test may reset.
    let east = ChunkPos::at(88, 8);
    w.column(east);
    l.entities[1].at = [88.5, 116., 8.5];
    w.unload(east);
    reload(&mut l, &mut w);
    active_for(&mut l, &mut w, 40);
    assert_eq!(l.entities.len(), 2);
    assert!(w.loaded(west).is_none() && w.loaded(east).is_none());

    let mut actor = player(1);
    actor.pack.items.belt[0] = Some(Stack::one(663));
    w.column(east);
    defeat(&mut l, &mut w, &mut actor, second);
    active_for(&mut l, &mut w, 40);
    assert!(w.loaded(west).is_none());
    assert_eq!(l.entities.len(), 1);
    w.column(west);
    defeat(&mut l, &mut w, &mut actor, first);
    assert_eq!(actor.journal.kills, 2);
    assert_eq!(step(&mut l, &mut w, &[]), CAGE.trial_pose(false, 3));
    for _ in 0..69 {
        step(&mut l, &mut w, &[]);
    }
    assert!(drops(&l).is_empty());
    reload(&mut l, &mut w);
    assert_eq!(step(&mut l, &mut w, &[]), CAGE.trial_pose(false, 5));
    assert_eq!(drops(&l).len(), 1);
    reload(&mut l, &mut w);
    for _ in 0..60 {
        assert_eq!(step(&mut l, &mut w, &[]), CAGE.trial_pose(false, 5));
    }
    assert_eq!(drops(&l).len(), 1);
}

#[test]
fn trial_retries_on_schedule_after_global_entity_capacity_returns() {
    let (mut l, mut w) = start();
    for _ in 0..256 {
        l.entity([88.5, 116., 8.5], Body::Creature(Creature::Cow), 10);
    }
    active_for(&mut l, &mut w, 40);
    assert_eq!(l.entities.len(), 256);
    reload(&mut l, &mut w);
    l.entities.pop().unwrap();
    active_for(&mut l, &mut w, 19);
    assert_eq!(l.entities.len(), 255);
    active_for(&mut l, &mut w, 1);
    assert_eq!(l.entities.len(), 256);
    assert!(matches!(
        l.entities[255].body,
        Body::Creature(Creature::Breeze)
    ));
    assert!(drops(&l).is_empty());
    assert!(w.loaded(ChunkPos::at(88, 8)).is_none());
}
