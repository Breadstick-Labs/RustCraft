use super::*;

#[test]
fn wild_cats_hunt_rabbits_and_ocelots_hunt_chickens() {
    let (base, mut w) = arena();
    for (kind, prey) in [(Cat, Rabbit), (Ocelot, Chicken)] {
        let mut life = base.clone();
        let id = add(&mut life, kind, 0, 0);
        let food = add(&mut life, prey, 1, 0);
        life.entities[1].health = prey.max_hp();
        life.tick(&mut w, &[point(0, -5)]);
        assert_eq!(life.brains[&id].plan.goal, Goal::Pursue);
        assert_eq!(
            life.entities
                .iter()
                .find(|e| e.id == food)
                .map_or(0, |e| e.health),
            prey.max_hp().saturating_sub(3)
        );
        assert_eq!(view(&life, id).mob_signal(), MobSignal::Strike(0));
    }
}

#[test]
fn wildlife_stalks_only_eligible_visible_prey_and_abandons_a_submerged_hatchling() {
    let (base, mut w) = arena();
    for (kind, prey) in [(Cat, Rabbit), (Ocelot, Chicken)] {
        for (victim, young, at, hunts) in [
            (prey, false, 16., true),
            (prey, false, 16.01, false),
            (Turtle, true, 6., true),
            (Turtle, false, 6., false),
            (if kind == Cat { Chicken } else { Rabbit }, false, 6., false),
            (Fox, false, 6., false),
        ] {
            let mut life = base.clone();
            let id = add(&mut life, kind, 0, 0);
            add(&mut life, victim, 0, 0);
            life.entities[1].at[0] += at;
            if young {
                life.entities[1].body = Body::Young(victim);
            }
            if kind == Ocelot {
                life.families.trust.insert(id, [74; 2]);
            }
            life.tick(&mut w, &[point(0, -5)]);
            assert_eq!(
                life.brains[&id].plan.goal == Goal::Pursue,
                hunts,
                "{kind:?} {victim:?} {at}"
            );
            if !hunts {
                continue;
            }
            if young {
                assert_eq!(view(&life, id).feline_pose(), FelinePose::Stalk);
                w.set(6, Y, 0, Block::Water);
                life = reload(&life);
                life.tick(&mut w, &[point(0, -5)]);
                assert_ne!(life.brains[&id].plan.goal, Goal::Pursue);
                w.set(6, Y, 0, Block::Air);
            } else {
                w.set(2, Y, 0, Block::Stone);
                life.tick(&mut w, &[point(0, -5)]);
                assert_ne!(life.brains[&id].plan.goal, Goal::Pursue);
                w.set(2, Y, 0, Block::Air);
            }
        }
    }
}

#[test]
fn fish_stalking_rechecks_the_actual_hand_motion_and_holder_and_delays_a_second_try() {
    let (base, mut w) = arena();
    for kind in [Ocelot, Cat] {
        for cause in 0..4 {
            let mut life = base.clone();
            let (mut owner, mut p) = player(74, 4);
            let (mut peer, q) = player(75, -4);
            owner.pack.items.belt[0] = Some(Stack::one(349));
            let id = add(&mut life, kind, 0, 0);
            life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
            assert_eq!(life.brains[&id].plan.focus, Some(brain::Focus::Player(74)));
            assert_eq!(view(&life, id).feline_pose(), FelinePose::Stalk);
            match cause {
                0 => p.yaw += 0.1,
                1 => p.feet[0] += 0.15,
                2 => owner.pack.items.belt[0] = None,
                _ => peer.pack.items.belt[0] = owner.pack.items.belt[0].take(),
            }
            life = reload(&life);
            life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
            assert_eq!(life.brains[&id].plan.goal, Goal::Flee);
            assert_eq!(view(&life, id).feline_pose(), FelinePose::Sprint);
            peer.pack.items.belt[0] = None;
            owner.pack.items.belt[0] = Some(Stack::one(crate::fish::RAW_SALMON));
            life = reload(&life);
            for elapsed in 1..=100 {
                life.entities[0].at = point(0, 0);
                life.tick_players(&mut w, [(&owner, &p), (&peer, &q)]);
                assert_eq!(
                    life.brains[&id].plan.goal,
                    if elapsed < 100 {
                        Goal::Flee
                    } else {
                        Goal::Follow
                    }
                );
            }
        }
    }
}

#[test]
fn flee_and_temptation_are_bounded_and_trust_does_not_make_a_pet() {
    let (base, mut w) = arena();
    for kind in [Cat, Ocelot] {
        for (d, fish, expected, pose) in [
            (6.99, false, Some(Goal::Flee), FelinePose::Sprint),
            (7., false, Some(Goal::Flee), FelinePose::Idle),
            (16., false, Some(Goal::Flee), FelinePose::Idle),
            (16.01, false, None, FelinePose::Idle),
            (10., true, Some(Goal::Follow), FelinePose::Stalk),
            (10.01, true, Some(Goal::Flee), FelinePose::Idle),
        ] {
            let mut life = base.clone();
            let id = add(&mut life, kind, 0, 0);
            let (mut owner, mut p) = player(74, 0);
            p.feet[0] += d;
            owner.pack.items.belt[0] = fish.then_some(Stack::one(349));
            life.tick_players(&mut w, [(&owner, &p)]);
            assert_eq!(view(&life, id).feline_pose(), pose, "{kind:?} {d}");
            if let Some(goal) = expected {
                assert_eq!(life.brains[&id].plan.goal, goal)
            } else {
                assert_ne!(life.brains[&id].plan.goal, Goal::Flee)
            }
        }
    }
    let mut life = base;
    let id = add(&mut life, Ocelot, 0, 0);
    life.families.trust.insert(id, [73; 2]);
    let (mut owner, mut p) = player(74, 4);
    owner.pack.items.belt[0] = Some(Stack::one(349));
    for yaw in [0., 1., 2.] {
        p.yaw = yaw;
        life.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(life.brains[&id].plan.goal, Goal::Follow);
        assert!(!view(&life, id).seated());
    }
}

#[test]
fn primed_creeper_stays_primed_but_idle_one_moves_away_from_either_feline() {
    let (base, mut w) = arena();
    for kind in [Cat, Ocelot] {
        for d in [2, 5] {
            let mut life = base.clone();
            let id = add(&mut life, Creeper, 0, 0);
            add(&mut life, kind, -3, 0);
            let (actor, p) = player(74, d);
            life.tick_players(&mut w, [(&actor, &p)]);
            if d == 2 {
                assert_eq!(view(&life, id).mob_signal(), MobSignal::Fuse(0));
                life = reload(&life);
                life.tick_players(&mut w, [(&actor, &p)]);
                assert_eq!(view(&life, id).mob_signal(), MobSignal::Fuse(1));
            } else {
                assert_eq!(life.brains[&id].plan.goal, Goal::Flee);
                assert!(mob(&life, id).at[0] > 0.5);
            }
        }
    }
}

#[test]
fn stalking_charge_and_recovery_are_authoritative() {
    let (base, mut w) = arena();
    for (kind, prey) in [(Cat, Rabbit), (Ocelot, Chicken)] {
        for d in [6, 10] {
            let mut life = base.clone();
            let id = add(&mut life, kind, 0, 0);
            let food = add(&mut life, prey, d, 0);
            let mut flank = false;
            let mut peak = 0_f32;
            let mut impacts = Vec::new();
            for tick in 1..=142 {
                let victim = life.entities.iter_mut().find(|e| e.id == food).unwrap();
                victim.at = point(d, 0);
                life.tick(&mut w, &[point(0, -5)]);
                peak = peak.max(mob(&life, id).at[1] - Y as f32);
                let frame = view(&life, id);
                if tick == 1 {
                    assert_eq!(frame.feline_pose(), FelinePose::Stalk);
                }
                flank |= frame.feline_pose() == FelinePose::Sprint;
                if frame.mob_signal() == MobSignal::Strike(0) {
                    impacts.push(tick);
                    if impacts.len() == 2 {
                        break;
                    }
                    life = reload(&life);
                }
            }
            assert!(flank && peak < 0.77, "{kind:?} d{d} peak {peak}");
            assert_eq!(impacts.len(), 2, "{kind:?} d{d} {impacts:?}");
            assert_eq!(impacts[1] - impacts[0], 20);
            assert!(
                (if d == 6 { 40..=52 } else { 92..=109 }).contains(&impacts[0]),
                "{kind:?} d{d} {impacts:?}"
            );
            assert_eq!(mob(&life, food).health, 14);
        }
    }
}

#[test]
fn cat_collar_and_voice_survive_every_view_pose_and_real_kit_does_not_change() {
    let (mut life, mut w) = arena();
    let (owner, mut p) = player(55, 6);
    let id = add(&mut life, Cat, 0, 0);
    life.entities[0].fleece = 10 | 2 << 5;
    life.environment.owner.insert(id, owner.owner);
    add(&mut life, Rabbit, -1, 0);
    for (d, expected) in [
        (6, Goal::Rest),
        (10, Goal::Follow),
        (6, Goal::Follow),
        (5, Goal::Rest),
    ] {
        p.feet = point(d, 0);
        life.entities[0].at = point(0, 0);
        life.tick_players(&mut w, [(&owner, &p)]);
        assert_eq!(life.brains[&id].plan.goal, expected);
    }
    for dye in 0..16 {
        life.families.collars.insert(id, dye);
        for pose in [
            FelinePose::Idle,
            FelinePose::Stalk,
            FelinePose::Sprint,
            FelinePose::Lying,
            FelinePose::Relax,
            FelinePose::Hiss,
        ] {
            let mut frame = view(&life, id).with_feline_pose(pose);
            assert_eq!(frame.feline_pose(), pose);
            assert_eq!(frame.fleece, 10 | 16 | 2 << 5);
            assert_eq!(frame.collar_dye(), Some(dye));
            assert_eq!(MobKit::try_from(u32::from(frame.kit)).unwrap(), frame.kit);
            frame.health = 0;
            assert_eq!(frame.feline_pose(), FelinePose::Idle);
        }
    }
    assert_eq!(mob(&reload(&life), id).kit, MobKit::default());
}
