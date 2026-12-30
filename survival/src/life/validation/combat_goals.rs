//! Reach the same journal through the real world and actor boundaries.
use super::*;
use crate::progress::Goal;
use rustcraft_voxel::player::Player;

fn player(owner: u64) -> Explorer {
    Explorer {
        owner,
        ..Default::default()
    }
}

fn range() -> World {
    let mut w = World::with_generator(71, Generator::End);
    for z in -6..=1 {
        w.set(0, 115, z, Block::Stone);
        for y in 116..=118 {
            w.set(0, y, z, Block::Air);
        }
    }
    w
}

#[test]
fn a_posthumous_ranged_kill_credits_on_impact_and_pays_once_after_respawn() {
    for reconnect in [false, true] {
        let mut life = Life::default();
        let mut world = range();
        let mut owner = player(42);
        owner.recover_inventory_progress();
        owner.gear.gain(75);
        assert!(life.hit_player(&mut owner, AIM.feet, 50, false));
        assert_eq!(owner.vitals.health, 0);
        for _ in 0..2 {
            life.ranged_kills.insert(owner.owner, (1, false, true));
            life.deliver_progress(&mut owner);
            assert!(owner.public_achievements().has(Goal::ReturnFire));
            assert_eq!((owner.gear.levels, owner.gear.progress), (0, 0));
        }
        if reconnect {
            owner = reload(&owner);
            owner.recover_inventory_progress();
            assert_eq!((owner.gear.levels, owner.gear.progress), (0, 0));
        }
        life.act(&mut world, &mut owner, AIM, false, Some(Command::Respawn));
        let mut expected = Explorer::default();
        expected.gear.gain(50);
        assert_eq!(
            (owner.gear.levels, owner.gear.progress),
            (expected.gear.levels, expected.gear.progress)
        );
        let mut owner = reload(&owner);
        assert!(life.hit_player(&mut owner, AIM.feet, 50, false));
        life.act(&mut world, &mut owner, AIM, false, Some(Command::Respawn));
        assert_eq!((owner.gear.levels, owner.gear.progress), (0, 0));
        assert!(owner.journal.has(Goal::ReturnFire));
    }
}

#[test]
fn a_player_death_credits_the_last_attacker_for_one_hundred_ticks_even_across_reload() {
    for age in [0, 100, 101] {
        let mut l = Life::default();
        let mut victim = player(1);
        assert!(l.hit_player_from(&mut victim, AIM.feet, 2, false, Some(2)));
        // Hurt recovery blocks the weaker hit. Only an accepted hit can
        // replace the attacker.
        assert!(!l.hit_player_from(&mut victim, AIM.feet, 1, false, Some(3)));
        assert!(!victim.journal.has(Goal::Adventure));
        let mut victim = reload(&victim);
        victim.journal.ticks += age;
        assert!(l.hit_player(&mut victim, AIM.feet, 50, false));
        assert_eq!(victim.journal.has(Goal::Adventure), age <= 100);
        let mut l = reload(&l);
        for owner in [3, 2] {
            let mut attacker = player(owner);
            l.record_progress(&mut attacker, AIM.feet);
            assert_eq!(
                attacker.journal.has(Goal::Adventure),
                owner == 2 && age <= 100
            );
            assert!(!attacker.journal.has(Goal::Enemy));
        }
    }
}

#[test]
fn a_catalyst_only_credits_the_killer_once_it_takes_player_experience() {
    for (level, catalyst, killer) in [
        (0, true, Some(2)),
        (1, false, Some(2)),
        (1, true, None),
        (1, true, Some(2)),
    ] {
        let mut life = Life::default();
        let mut world = range();
        if catalyst {
            world.set(1, 116, 0, Block::SculkCatalyst);
        }
        let mut victim = player(1);
        victim.gear.levels = level;
        let mut attacker = player(2);
        assert!(life.hit_player_from(&mut victim, AIM.feet, 50, false, killer));
        life.record_progress(&mut attacker, AIM.feet);
        assert!(!attacker.journal.has(Goal::SculkKill));
        let mut life = reload(&life);
        life.tick(&mut world, &[AIM.feet]);
        life.record_progress(&mut attacker, AIM.feet);
        assert_eq!(
            attacker.journal.has(Goal::SculkKill),
            level > 0 && catalyst && killer.is_some()
        );
        assert!(!victim.journal.has(Goal::SculkKill));
        assert!(life.environment.player_deaths.is_empty());
    }

    let death: crate::environment::PlayerDeath =
        serde_json::from_value(json!([[0, 116, 0], 14])).unwrap();
    assert_eq!((death.0, death.1, death.2), ([0, 116, 0], 14, None));
}

#[test]
fn a_late_guest_death_follows_the_new_local_owner_without_double_counting_ticks() {
    let mut life = Life::default();
    let mut w = range();
    w.set(1, 116, 0, Block::SculkCatalyst);
    let mut host = player(0);
    let mut guest = player(1);
    guest.gear.levels = 1;
    assert!(life.hit_player_from(&mut guest, AIM.feet, 1, false, Some(host.owner)));
    // The host tames a pet on their turn. The guest still has an old
    // attacker ID until the end of this shared tick.
    host.owner = 77;
    life.assign_solo_owner(host.owner);
    assert!(life.hit_player(&mut guest, AIM.feet, 50, false));
    life.assign_solo_owner(host.owner);
    assert!(life.has_pending_progress());
    life.deliver_progress(&mut host);
    assert!(host.journal.has(Goal::Adventure));
    assert!(!host.journal.has(Goal::SculkKill));
    assert!(!life.has_pending_progress());

    let mut life = reload(&life);
    life.tick(&mut w, &[AIM.feet]);
    life.deliver_progress(&mut host);
    assert!(host.journal.has(Goal::SculkKill));
    assert_eq!(host.journal.ticks, 0);
    assert!(!life.has_pending_progress());
}

#[test]
fn only_an_entity_kill_counts_even_when_a_totem_saved_the_first_hit() {
    for source in [None, Some(1), Some(2)] {
        let mut l = Life::default();
        let mut victim = player(1);
        victim.gear.offhand = Some(Stack::one(705));
        assert!(l.hit_player_from(&mut victim, AIM.feet, 30, false, source));
        assert!(victim.journal.has(Goal::Totem));
        assert!(!victim.journal.has(Goal::Adventure));
        let mut attacker = player(2);
        l.record_progress(&mut attacker, AIM.feet);
        assert!(!attacker.journal.has(Goal::Adventure));
        assert!(l.hit_player_from(&mut victim, AIM.feet, 100, false, source));
        l.record_progress(&mut attacker, AIM.feet);
        assert_eq!(victim.vitals.health, 0);
        assert_eq!(victim.journal.has(Goal::Adventure), source == Some(2));
        assert_eq!(attacker.journal.has(Goal::Adventure), source == Some(2));
    }
}

#[test]
fn a_nine_heart_critical_hit_counts_without_an_enchanting_table_or_a_kill() {
    use crate::alchemy::{Dose, Effect};
    let mut w = range();
    for falling in [false, true] {
        let mut l = Life::default();
        let mut a = player(17);
        a.falling = falling;
        a.apply(Dose {
            effect: Effect::Strength,
            amplifier: 0,
            ticks: 200,
            splash: false,
        });
        l.entity([0.5, 116., -1.5], Body::Creature(Creature::Cow), 30);
        a.pack.items.belt[0] = Some(Stack::one(279));
        assert!(l.attack(&mut w, AIM, 279, &mut a, 0));
        assert_eq!(l.entities[0].health, if falling { 12 } else { 18 });
        assert_eq!(a.journal.has(Goal::HeavyHit), falling);
        assert!(!a.journal.has(Goal::Table));
        assert!(!a.journal.has(Goal::Adventure));
    }
}

#[test]
fn melee_counts_only_a_real_death_and_a_catalyst_needs_experience() {
    let mut w = range();
    w.set(1, 116, -1, Block::SculkCatalyst);
    for (body, enemy, catalyst) in [
        (Body::Creature(Creature::Pillager), true, true),
        (Body::Young(Creature::Pig), false, false),
        (Body::Creature(Creature::Pig), false, true),
    ] {
        let mut l = Life::default();
        let mut a = player(2);
        l.entity([0.5, 116., -1.5], body, 2);
        assert!(l.attack(&mut w, AIM, 0, &mut a, 0));
        assert!(!a.journal.has(Goal::Adventure));
        assert!(!a.journal.has(Goal::SculkKill));
        l.time += 30;
        assert!(l.attack(&mut w, AIM, 276, &mut a, 0));
        assert!(a.journal.has(Goal::Adventure));
        assert_eq!(a.journal.has(Goal::Enemy), enemy);
        assert_eq!(a.journal.has(Goal::SculkKill), catalyst, "{body:?}");
        assert!(!a.journal.has(Goal::PillagerShot));
    }
}

#[test]
fn a_mob_blast_replaces_the_last_direct_attacker_for_the_catalyst_only() {
    use crate::life::mechanisms::BlastSource;
    for (source, direct) in [
        (BlastSource::Tnt, true),
        (BlastSource::OtherMob, false),
        (BlastSource::Charged(123), false),
    ] {
        let mut life = Life::default();
        let mut w = range();
        let at = [0.5, 116., -1.5];
        w.set(1, 116, -1, Block::SculkCatalyst);
        life.entity(at, Body::Creature(Creature::Zombie), 1);
        life.recent_hits
            .credit(life.next_id, life.time, 17, true, false);
        life.apply_blast_from(
            &mut w,
            rustcraft_voxel::machines::Blast {
                at: cell(at),
                center: [0.5, 116.5, -1.5],
                power: 2.,
                ..Default::default()
            },
            source,
        );
        let victim = life.entities.remove(0);
        assert_eq!(victim.health, 0);
        life.finish_creature(&mut w, victim, 0);
        let mut actor = player(17);
        life.record_progress(&mut actor, AIM.feet);
        assert!(actor.journal.has(Goal::Enemy));
        assert_eq!(actor.journal.has(Goal::SculkKill), direct);
    }
}

#[test]
fn a_returned_fireball_does_not_revert_to_the_ghast_after_disconnect() {
    use crate::life::mechanisms::BlastSource;
    for (deflector, expected) in [(None, None), (Some(8), Some(8)), (Some(9), Some(17))] {
        let mut life = Life::default();
        let mut w = range();
        let mut victim = player(11);
        let mut avatar = Player::new(7);
        avatar.feet = AIM.feet;
        victim.vitals.health = 5;
        life.set_combat_roster([victim.owner, 17, 8].into_iter());
        assert!(life.hit_player_from(&mut victim, avatar.feet, 1, false, Some(17)));
        life.apply_blast_from(
            &mut w,
            rustcraft_voxel::machines::Blast {
                at: cell(avatar.feet),
                center: avatar.feet,
                power: 2.,
                player: deflector,
                ..Default::default()
            },
            BlastSource::OtherMob,
        );
        life.tick_avatar(&mut w, &mut victim, &mut avatar, false);
        assert_eq!(victim.vitals.health, 0);
        for id in [8, 9, 17] {
            let mut attacker = player(id);
            life.deliver_progress(&mut attacker);
            assert_eq!(
                attacker.journal.has(Goal::Adventure),
                expected == Some(id),
                "{deflector:?} {id}"
            );
        }
    }
}

#[test]
fn a_saved_fire_death_uses_the_last_player_within_the_reward_window() {
    for (age, mob_hit) in [(99, false), (99, true), (100, false)] {
        let mut w = range();
        w.set(1, 116, -1, Block::SculkCatalyst);
        let mut l = Life::default();
        let mut a = player(17);
        l.entity([0.5, 116., -1.5], Body::Creature(Creature::Zombie), 20);
        assert!(l.attack(&mut w, AIM, 276, &mut a, 0));
        assert!(!a.journal.has(Goal::Enemy));
        let mut l = reload(&l);
        let mut e = l.entities.remove(0);
        l.time += age;
        if mob_hit {
            l.recent_hits.mob_hit(e.id);
        }
        e.health = 0;
        l.finish_creature(&mut w, e, 0);
        let mut witness = player(18);
        l.record_progress(&mut witness, AIM.feet);
        assert!(!witness.journal.has(Goal::Enemy));
        l.record_progress(&mut a, AIM.feet);
        assert_eq!(a.journal.has(Goal::Enemy), age < 100);
        assert_eq!(a.journal.has(Goal::SculkKill), age < 100 && !mob_hit);
    }
    let mut l = Life::default();
    l.entity([0.; 3], Body::Creature(Creature::Pig), 1);
    let mut old = serde_json::to_value(&l).unwrap();
    old["recent_hits"] = json!({"1":42});
    let mut l: Life = serde_json::from_value(old).unwrap();
    assert!(l.recent_hits.take(1, 50));
}

#[test]
fn skeleton_distance_is_horizontal_and_measured_at_impact() {
    for distance in [0., 49.9, 50., 51.] {
        let mut w = range();
        let mut l = Life::default();
        let mut a = player(17);
        let mut avatar = Player::new(7);
        avatar.feet = [0.5, 130., distance - 2.5];
        l.entity([0.5, 116., -2.5], Body::Creature(Creature::Skeleton), 1);
        l.launch_projectile([0.5, 117., 0.5], [0., 0., -4.], 262, Some(17));
        l.tick_players(&mut w, [(&a, &avatar)]);
        let mut l = reload(&l);
        assert!(!a.journal.has(Goal::ShootArrow));
        l.record_progress(&mut a, avatar.feet);
        assert!(a.journal.has(Goal::ShootArrow));
        assert!(a.journal.has(Goal::Enemy));
        assert_eq!(a.journal.has(Goal::Snipe), distance >= 50.);
        a.gear.assert_xp(if distance >= 50. { 50 } else { 0 });
    }
}

#[test]
fn a_projectile_can_finish_a_recent_hunters_skeleton_without_becoming_their_arrow() {
    for missile in [false, true] {
        for (age, distance, earns) in [(99, 50., true), (99, 49., false), (100, 50., false)] {
            let mut w = range();
            let mut l = Life {
                time: 199,
                ..Default::default()
            };
            let mut a = player(17);
            let mut avatar = Player::new(7);
            avatar.feet = [0.5, 116., distance - 2.5];
            l.entity([0.5, 116., -2.5], Body::Creature(Creature::Skeleton), 1);
            l.recent_hits
                .credit(l.next_id, 200 - age, a.owner, true, false);
            let at = [0.5, 117., 0.5];
            let velocity = [0., 0., -4.];
            if missile {
                l.entity(
                    at,
                    Body::Missile {
                        velocity,
                        arrow: true,
                    },
                    1,
                );
            } else {
                l.launch_projectile(at, velocity, 262, None);
            }
            let mut l = reload(&l);
            l.tick_players(&mut w, [(&a, &avatar)]);
            l.record_progress(&mut a, avatar.feet);
            assert_eq!(a.journal.has(Goal::Enemy), age < 100, "{missile} {age}");
            assert_eq!(
                a.journal.has(Goal::Snipe),
                earns,
                "{missile} {age} {distance}"
            );
            assert!(!a.journal.has(Goal::ShootArrow));
            a.gear.assert_xp(if earns { 50 } else { 0 });
        }
    }
}

#[test]
fn the_wind_charge_bullseye_needs_a_distant_player_owner() {
    for (owner, distance, earns) in [
        (Some(17), 31., true),
        (None, 31., false),
        (Some(17), 29., false),
    ] {
        let mut w = range();
        let mut l = Life::default();
        let mut a = player(17);
        let mut avatar = Player::new(7);
        avatar.feet = [0.5, 116., distance - 2.];
        w.set(0, 117, -3, Block::target(0));
        let id = l.cast_wind([0.5, 117.5, 0.5], [0., 0., -1.], owner);
        l.entities.iter_mut().find(|e| e.id == id).unwrap().body = Body::Shot {
            kind: ShotKind::WindCharge,
            velocity: [0., 0., -4.],
        };
        let mut l = reload(&l);
        l.tick_players(&mut w, [(&a, &avatar)]);
        l.record_progress(&mut a, avatar.feet);
        assert_eq!(w.loaded_block([0, 117, -3]), Some(Block::target(15)));
        assert_eq!(a.journal.has(Goal::Bullseye), earns, "{owner:?} {distance}");
        a.gear.assert_xp(if earns { 50 } else { 0 });
    }
}

#[test]
fn only_a_live_center_hit_from_thirty_metres_triggers_the_target() {
    for (d, y, expected) in [
        (29.9, 117.5, false),
        (30., 117.5, true),
        (31., 117.3, false),
    ] {
        let mut w = range();
        let mut l = Life::default();
        let mut a = player(17);
        let mut avatar = Player::new(7);
        avatar.feet = [0.5, 116., d - 2.];
        w.set(0, 117, -3, Block::target(0));
        l.launch_projectile([0.5, y, 0.5], [0., 0., -4.], 262, Some(17));
        l.tick_players(&mut w, [(&a, &avatar)]);
        l.record_progress(&mut a, avatar.feet);
        assert_eq!(a.journal.has(Goal::Bullseye), expected, "{d} {y}");
        a.gear.assert_xp(if expected { 50 } else { 0 });
        assert!(!a.journal.has(Goal::ShootArrow));
    }
}

#[test]
fn crossbow_rockets_score_at_the_target_face_before_their_burst() {
    use crate::fireworks::ROCKET;
    for (owner, distance, starred, earns) in [
        (Some(17), 30., false, true),
        (Some(17), 30., true, true),
        (Some(17), 29.99, false, false),
        (None, 30., true, false),
    ] {
        let mut w = range();
        w.set(0, 117, -3, Block::target(0));
        let mut l = Life::default();
        let mut a = player(17);
        let mut avatar = Player::new(71);
        avatar.feet = [0.5, 116., distance - 2.];
        let meta = if starred { (1 << 37) | (2 << 5) | 4 } else { 0 };
        l.fire_rocket(
            Stack::checked(ROCKET, meta, 1).unwrap(),
            [0.5, 117.5, 0.5],
            [0., 0., -4.],
            owner,
        );
        let mut l = reload(&l);
        l.tick_players(&mut w, [(&a, &avatar)]);
        l.record_progress(&mut a, avatar.feet);
        assert_eq!(w.loaded_block([0, 117, -3]), Some(Block::target(15)));
        assert_eq!(a.journal.has(Goal::Bullseye), earns);
        a.gear.assert_xp(if earns { 50 } else { 0 });
        assert!(!a.journal.has(Goal::ShootArrow));
    }
}

#[test]
fn a_flight_one_rocket_can_reach_the_bullseye_at_crossbow_speed() {
    let mut w = World::with_generator(71, Generator::Void);
    w.set(0, 117, -3, Block::target(0));
    let mut l = Life::default();
    let mut a = player(17);
    let mut avatar = Player::new(71);
    avatar.feet = [0.5, 116., 28.];
    l.fire_rocket(
        Stack::one(crate::fireworks::ROCKET),
        [0.5, 117.5, 28.],
        [0., 0., -1.6],
        Some(17),
    );
    for tick in 1..=19 {
        l.tick_players(&mut w, [(&a, &avatar)]);
        l.record_progress(&mut a, avatar.feet);
        assert_eq!(a.journal.has(Goal::Bullseye), tick == 19, "tick {tick}");
        if tick == 18 {
            l = reload(&l);
        }
    }
    assert_eq!(w.loaded_block([0, 117, -3]), Some(Block::target(15)));
}

#[test]
fn ice_damage_uses_the_payload_and_the_correct_victim() {
    for (kind, ice) in [
        (Creature::Frostbite, true),
        (Creature::Frostbite, false),
        (Creature::Zombie, true),
    ] {
        let mut w = range();
        let mut l = Life::default();
        let mut a = player(17);
        l.entity([0.5, 116., -1.5], Body::Creature(kind), 1);
        let id = l.launch_projectile([0.5, 116.8, 0.5], [0., 0., -3.5], 332, Some(17));
        if ice {
            l.alchemy
                .payloads
                .insert(id, Stack::one(crate::alchemy::ICE_BALL));
        }
        l.step_machines(&mut w, &[AIM.feet]);
        l.record_progress(&mut a, AIM.feet);
        assert_eq!(
            a.journal.has(Goal::IceReturn),
            kind == Creature::Frostbite && ice
        );
        assert!(!a.journal.has(Goal::ShootArrow));
    }
}
