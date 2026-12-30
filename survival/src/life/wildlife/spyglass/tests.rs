use super::*;
use crate::dragon::Dragon;
use Achievement::{SpyDragon, SpyGhast, SpyParrot};
use rustcraft_voxel::Block;

const AIM: Aim = Aim {
    feet: [0.5, 116., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: true,
};

fn observation() -> (Life, World, Explorer) {
    let mut w = World::with_generator(15, Generator::Void);
    for z in -7..=0 {
        w.get(0, 116, z * 16);
    }
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(840));
    (Life::default(), w, a)
}

#[test]
fn first_press_and_held_scope_use_the_same_seated_eyes() {
    let (mut l, mut w, mut a) = observation();
    a.mount = Some(crate::life::Ride::Cushion([0, 116, 0]));
    let player = Player::from_pose(AIM.feet, 0., 0., AIM.slot);
    l.entity([0.5, 116., -12.], Body::Creature(Creature::Parrot), 6);
    l.act_from(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::Use),
        Some(&player),
    );
    assert!(!a.journal.has(SpyParrot));
    l.act_from(&mut w, &mut a, AIM, false, None, Some(&player));
    assert!(!a.journal.has(SpyParrot));
    l.entities[0].at[1] += 1.;
    l.act_from(
        &mut w,
        &mut a,
        AIM,
        false,
        Some(Command::Use),
        Some(&player),
    );
    assert!(a.journal.has(SpyParrot));
}

#[test]
fn the_first_creature_in_view_must_be_alive_and_visible() {
    let (mut l, mut w, mut a) = observation();
    l.entity([0.5, 116., -30.], Body::Creature(Creature::Ghast), 10);
    l.entity([0.5, 117., -19.], Body::Creature(Creature::Parrot), 6);
    l.entity([0.5, 116., -9.], Body::Creature(Creature::Villager), 20);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(!a.journal.has(SpyParrot));
    assert!(!a.journal.has(SpyGhast));
    l.entities.pop();
    w.set(0, 117, -12, Block::Stone);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(!a.journal.has(SpyParrot));
    w.set(0, 117, -12, Block::Water);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert!(a.journal.has(SpyParrot));
    assert!(!a.journal.has(SpyGhast));
    l.entities[1].health = 0;
    l.act(&mut w, &mut a, AIM, false, None);
    assert!(a.journal.has(SpyGhast));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(840)));
}

#[test]
fn the_target_must_enter_view_before_the_host_ends_the_hold() {
    let away = Aim {
        direction: [0., 0., 1.],
        ..AIM
    };
    for (delay, command, earns) in [
        (1199, None, true),
        (1200, None, false),
        (1, Some(Command::Attack), false),
        (1, Some(Command::CancelWeapon), false),
        (1, Some(Command::ReleaseWeapon), false),
    ] {
        let (mut l, mut w, mut a) = observation();
        l.entity([0.5, 116., -30.], Body::Creature(Creature::Ghast), 10);
        l.act(&mut w, &mut a, away, false, Some(Command::Use));
        assert!(a.using_spyglass(0) && !a.journal.has(SpyGhast));
        l.time += delay;
        l.act(&mut w, &mut a, AIM, false, command);
        assert_eq!(a.journal.has(SpyGhast), earns);
    }
}

#[test]
fn range_is_to_the_near_face_and_a_spyglass_cannot_load_remote_terrain() {
    for (distance, earns) in [(99.9, true), (100., true), (100.1, false)] {
        let (mut l, mut w, mut a) = observation();
        l.entity(
            [0.5, 116., 0.5 - distance - 2.],
            Body::Creature(Creature::Ghast),
            10,
        );
        let mut unloaded = World::with_generator(15, Generator::Void);
        unloaded.get(0, 116, 0);
        let count = unloaded.loaded_count();
        l.act(&mut unloaded, &mut a, AIM, false, Some(Command::Use));
        assert!(!a.journal.has(SpyGhast));
        assert_eq!(unloaded.loaded_count(), count);
        l.act(&mut w, &mut a, AIM, false, None);
        assert_eq!(a.journal.has(SpyGhast), earns, "{distance}");
    }
}

#[test]
fn a_death_between_turns_ends_only_that_witnesses_view_and_blocking_body() {
    let (mut life, mut world, mut viewer) = observation();
    let mut blocker = Explorer {
        owner: 11,
        ..Default::default()
    };
    let mut neighbor = Explorer {
        owner: 12,
        ..Default::default()
    };
    let feet = [0.5, 116., -12.];
    life.witnesses_at(&[
        (blocker.owner, Some(feet)),
        (neighbor.owner, Some([2.5, 116., -12.])),
    ]);
    life.entity([0.5, 116., -30.], Body::Creature(Creature::Ghast), 10);
    life.act(&mut world, &mut viewer, AIM, false, Some(Command::Use));
    assert!(!viewer.journal.has(SpyGhast));

    life.constructed(Creature::IronGolem, feet);
    assert!(life.hit_player(&mut blocker, feet, 50, false));
    life.constructed(Creature::Wither, feet);
    life.act(&mut world, &mut viewer, AIM, false, None);
    assert!(viewer.journal.has(SpyGhast));
    life.deliver_progress(&mut blocker);
    life.deliver_progress(&mut neighbor);
    assert!(blocker.journal.has(Achievement::SummonGolem));
    assert!(!blocker.journal.has(Achievement::SummonWither));
    assert!(neighbor.journal.has(Achievement::SummonGolem));
    assert!(neighbor.journal.has(Achievement::SummonWither));
}

#[test]
fn a_pearl_landing_restores_the_blockers_standing_height_before_the_next_turn() {
    let (mut l, mut w, mut viewer) = observation();
    let mut traveler = Explorer {
        owner: 11,
        ..Default::default()
    };
    traveler.interaction.crawling = true;
    let mut body = Observer::at([4.5, 116., -12.]);
    body.owner = traveler.owner;
    body.height = traveler.body_height();
    body.position_only = false;
    assert_eq!(body.height, rustcraft_voxel::player::PRONE_HEIGHT);
    l.observe_bodies(&[body]);
    let landing = [0.5, 116., -12.];
    l.arrivals.insert(traveler.owner, landing);
    let aim = Aim {
        feet: body.feet,
        ..AIM
    };
    let outcome = l.act(&mut w, &mut traveler, aim, false, None);
    assert_eq!(outcome.teleport, Some(landing));

    l.entity([0.5, 116., -30.], Body::Creature(Creature::Ghast), 10);
    l.act(&mut w, &mut viewer, AIM, false, Some(Command::Use));
    assert!(!viewer.journal.has(SpyGhast));
    l.observe_bodies(&[]);
    l.act(&mut w, &mut viewer, AIM, false, None);
    assert!(viewer.journal.has(SpyGhast));
}

#[test]
fn an_active_spyglass_in_either_hand_can_see_the_island_or_summoned_dragon() {
    for summoned in [false, true] {
        let (mut l, mut w, mut a) = observation();
        let mut dragon = Dragon::new(3);
        dragon.position = [0.5, 117., -45.];
        if summoned {
            l.encounter.summons.push(dragon);
            a.gear.offhand = a.pack.items.belt[0].take();
            a.pack.items.belt[0] = Some(Stack::one(4));
            l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
            assert!(!a.journal.has(SpyDragon));
            a.pack.items.belt[0] = None;
        } else {
            l.encounter.dragon = Some(dragon);
        }
        a.station = Station::Pack;
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(!a.journal.has(SpyDragon));
        a.station = Station::Closed;
        let mut blocker = Observer::at([0.5, 116., -12.]);
        blocker.owner = 11;
        blocker.position_only = false;
        l.observe_bodies(&[blocker]);
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(!a.journal.has(SpyDragon));
        // Crawling or gliding below the ray no longer obscures the dragon.
        blocker.height = rustcraft_voxel::player::PRONE_HEIGHT;
        l.observe_bodies(&[blocker]);
        l.act(&mut w, &mut a, AIM, false, None);
        assert!(a.journal.has(SpyDragon));
        assert!(!a.journal.has(SpyGhast));
        assert!(!a.journal.has(SpyParrot));
    }
}
