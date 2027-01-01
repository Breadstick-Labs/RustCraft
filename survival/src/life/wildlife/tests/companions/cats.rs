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
            (prey, false, 14.99, true),
            (prey, false, 15.01, true),
            (prey, false, 15.99, true),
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
                assert_eq!(
                    view(&life, id).feline_pose(),
                    if at < 15. {
                        FelinePose::Stalk
                    } else {
                        FelinePose::Idle
                    }
                );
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
            assert_eq!(
                view(&life, id).cat_begging(),
                kind == Cat && expected == Some(Goal::Follow)
            );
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
fn an_ocelot_trust_roll_requires_a_close_approach_to_the_same_holder() {
    let (base, mut w) = arena();
    for (range, approached, swap, accepted) in [
        (2.9_f32, false, false, false),
        (2.9, true, true, false),
        (3.1, true, false, false),
        (2.9, true, false, true),
    ] {
        let mut life = base.clone();
        let id = add(&mut life, Ocelot, 0, -2);
        let (mut actor, mut p) = player(74, 0);
        let (mut guest, _) = player(75, 0);
        p.feet[2] = point(0, -2)[2] + range;
        p.yaw = 0.;
        p.pitch = (0.35 - 1.62_f32).atan2(range);
        let fish = Stack::one(349);
        actor.pack.items.belt[0] = Some(fish);
        if approached {
            life.tick_players(&mut w, [(&actor, &p)]);
            assert_eq!(life.brains[&id].plan.focus, Some(brain::Focus::Player(74)));
            life.entities[0].at = point(0, -2);
        }
        if swap {
            guest.pack.items.belt[0] = actor.pack.items.belt[0].take();
        }
        let hand = if swap { &mut guest } else { &mut actor };
        outcome(&mut life, id, 3, true);
        life.act(
            &mut w,
            hand,
            Aim {
                feet: p.feet,
                direction: p.forward().to_array(),
                ..aim(0.)
            },
            false,
            Some(Command::Use),
        );
        assert!(hand.pack.items.belt[0].is_none());
        assert_eq!(life.families.trust.contains_key(&id), accepted);
        assert_eq!(life.environment.love.contains_key(&id), !accepted);
        assert!(life.environment.owner.is_empty());
    }
}

#[test]
fn ocelots_can_court_after_the_main_hand_fish_is_switched_out() {
    let (base, mut w) = arena();
    for trusted in [false, true] {
        let mut life = base.clone();
        let a = add(&mut life, Ocelot, -1, -2);
        let b = add(&mut life, Ocelot, 1, -2);
        let (mut actor, p) = player(74, 0);
        actor.mode = Mode::Creative;
        if trusted {
            for id in [a, b] {
                life.families.trust.insert(id, [74; 2]);
            }
        }
        for (index, id) in [a, b].into_iter().enumerate() {
            actor.pack.items.belt[0] = Some(Stack::one(349));
            life.environment.cooldown.insert(id, life.time + 1);
            assert!(life.pet_use(&mut actor, 0, index, 349));
            assert!(actor.pack.items.belt[0].is_some());
            life.environment.cooldown.remove(&id);
            assert!(life.pet_use(&mut actor, 0, index, 349));
            assert!(actor.pack.items.belt[0].is_none());
            assert!(life.environment.love.contains_key(&id));
        }
        life = reload(&life);
        actor.pack.items.belt[0] = Some(Stack::one(349));
        for _ in 0..60 {
            life.tick_players(&mut w, [(&actor, &p)]);
        }
        assert_eq!(life.entities.len(), 2);
        assert!(
            [a, b]
                .into_iter()
                .all(|id| life.brains[&id].plan.goal == Goal::Follow)
        );
        actor.pack.items.belt[0] = Some(Stack::one(280));
        for _ in 0..75 {
            life.tick_players(&mut w, [(&actor, &p)]);
        }
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Young(Ocelot)))
                .count(),
            1
        );
        assert!(life.environment.cooldown.contains_key(&a));
        assert!(life.environment.cooldown.contains_key(&b));
        assert_eq!(life.families.trust.len(), 2 * usize::from(trusted));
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
fn feline_claws_reach_through_a_fence_gate_or_door_only_at_contact() {
    let (base, mut w) = arena();
    for (kind, prey) in [(Cat, Rabbit), (Ocelot, Chicken)] {
        for (barrier, strike) in [
            (Block::Air, true),
            (Block::Fence, true),
            (Block::FenceGate, true),
            (Block::WoodDoorEast, true),
            (Block::Stone, false),
        ] {
            for (gap, contact) in [(1.1_f32, true), (1.3, false)] {
                let mut life = base.clone();
                let hunter = add(&mut life, kind, 0, 0);
                let victim = add(&mut life, prey, 0, 0);
                life.entities[0].at[0] = 0.95;
                life.entities[1].at[0] = 0.95 + gap;
                w.set(1, Y, 0, barrier);
                life.tick(&mut w, &[point(0, -5)]);
                assert_eq!(
                    view(&life, hunter).mob_signal() == MobSignal::Strike(0),
                    contact && strike,
                    "{kind:?}, {barrier:?}, {gap}"
                );
                assert_eq!(
                    mob(&life, victim).health,
                    if contact && strike { 17 } else { 20 }
                );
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
    life.entities[0].form = Form::breed(Creature::Cat, 10, 1);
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
            assert!(frame.bonded());
            assert_eq!(frame.form, Form::breed(Creature::Cat, 10, 1));
            assert_eq!(frame.form, mob(&life, id).form);
            assert_eq!(frame.collar_dye(), Some(dye));
            assert_eq!(MobKit::try_from(u32::from(frame.kit)).unwrap(), frame.kit);
            frame.health = 0;
            assert_eq!(frame.feline_pose(), FelinePose::Idle);
        }
    }
    assert_eq!(mob(&reload(&life), id).kit, MobKit::default());
}

#[test]
fn a_perched_cat_blocks_both_lids_but_not_automation_and_never_leaves_a_stale_lock() {
    let (mut life, mut w) = arena();
    let (mut a, p) = player(33, -1);
    let id = add(&mut life, Cat, 0, 0);
    life.environment.owner.insert(id, a.owner);
    let pos = [2, Y, 0];
    w.set(2, Y, 0, Block::Chest);
    w.set(3, Y, 0, Block::Chest);
    life.time = 39 - id;
    for _ in 0..35 {
        life.tick_players(&mut w, [(&a, &p)]);
    }
    let cat = mob(&life, id);
    assert!(
        view(&life, id).seated(),
        "{:?} {:?}",
        cat.at,
        life.brains[&id].plan
    );
    assert!(!life.environment.sitting.contains(&id));
    life = reload(&life);
    for x in [2, 3] {
        assert!(life.accessible_halves(&mut w, [x, Y, 0]).is_none());
        assert!(life.hopper_chest(&mut w, [x, Y, 0]).is_some());
    }
    let mut displaced = life.clone();
    displaced.entities[0].at = point(0, 0);
    assert!(displaced.accessible_halves(&mut w, pos).is_some());
    let mut dead = life.clone();
    dead.entities[0].health = 0;
    assert!(dead.accessible_halves(&mut w, pos).is_some());
    let mut seated = life.clone();
    seated.command_pet(id);
    assert!(seated.accessible_halves(&mut w, pos).is_none());
    seated.command_pet(id);
    assert!(seated.accessible_halves(&mut w, pos).is_some());
    a.pack.items.belt[0] = Some(Stack::one(349));
    life.tick_players(&mut w, [(&a, &p)]);
    assert!(life.accessible_halves(&mut w, pos).is_some());
    assert!(!view(&life, id).seated());
}

#[test]
fn only_uncovered_warm_furniture_and_beds_invite_a_standing_cat() {
    let (base, mut w) = arena();
    let (a, p) = player(33, -1);
    for block in [
        Block::LitFurnace,
        Block::Furnace,
        Block::Bed,
        Block::Chest,
        Block::Stone,
    ] {
        for covered in [true, false] {
            let mut life = base.clone();
            let id = add(&mut life, Cat, 0, 0);
            life.environment.owner.insert(id, a.owner);
            w.set(2, Y, 0, block);
            w.set(2, Y + 1, 0, if covered { Block::Glass } else { Block::Air });
            life.time = 39 - id;
            for _ in 0..32 {
                life.tick_players(&mut w, [(&a, &p)]);
            }
            let frame = view(&life, id);
            assert_eq!(
                frame.seated(),
                !covered && matches!(block, Block::LitFurnace | Block::Chest),
                "{block:?} covered={covered} at={:?}",
                frame.at
            );
            assert_eq!(
                frame.feline_pose() == FelinePose::Lying,
                !covered && block == Block::Bed
            );
            w.set(2, Y, 0, Block::Air);
            life.tick_players(&mut w, [(&a, &p)]);
            assert!(!view(&life, id).seated());
            assert_ne!(view(&life, id).feline_pose(), FelinePose::Lying);
        }
    }
}

fn gifts(l: &Life) -> Vec<u16> {
    l.entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(item) = e.body {
                Some(item.id)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn one_sleeping_cat_can_bring_a_morning_gift_to_its_own_rested_player_only() {
    let (mut base, mut w) = arena();
    let bed = [0, Y, 0];
    w.set(0, Y, 0, Block::Bed);
    let (actor, p) = player(82, -1);
    let id = add(&mut base, Cat, 3, 0);
    base.environment.owner.insert(id, actor.owner);
    for case in [
        "night",
        "twins",
        "declined",
        "stale",
        "day",
        "sit",
        "interrupted",
        "other",
        "late",
        "obstructed",
    ] {
        let mut life = base.clone();
        let mut a = actor.clone();
        if case == "sit" {
            life.command_pet(id);
        }
        if case == "other" {
            life.environment.owner.insert(id, 33);
        }
        if case == "obstructed" {
            w.set(0, Y + 1, 0, Block::Glass);
        }
        if case == "twins" {
            let other = add(&mut life, Cat, 4, 0);
            life.environment.owner.insert(other, actor.owner);
        }
        // Fix the random draw before sleeping. A failed roll and an old goal
        // must each prevent a gift even after a successful night.
        let skip = if case == "stale" { 3 } else { 0 };
        while (mix(w.seed() ^ mix(id) ^ (life.time + REST_TICKS + skip)) % 10 >= 7)
            != (case == "declined")
        {
            life.time += 1;
        }
        life.set_world_time(if case == "day" { 6_000 } else { 15_000 });
        life.environment.weather = crate::environment::Weather::Thunder;
        life.start_rest(
            &mut w,
            &mut a,
            bed,
            Aim {
                feet: p.feet,
                ..aim(0.)
            },
        );
        assert!(
            matches!(a.interaction.activity, Activity::Resting { .. }),
            "{case}"
        );
        let mut relaxed = 0;
        for t in 1..=REST_TICKS {
            life.tick_players(&mut w, [(&a, &p)]);
            if t == 65 {
                life = reload(&life);
            }
            if view(&life, id).feline_pose() == FelinePose::Relax {
                relaxed += 1;
            }
        }
        if case == "night" {
            assert_eq!(
                relaxed,
                16,
                "{:?} {:?}",
                mob(&life, id).at,
                life.brains[&id].plan
            );
            assert_eq!(view(&life, id).feline_pose(), FelinePose::Lying);
        }
        if case == "interrupted" {
            a.vitals.damaged_since_rest = true;
        }
        if case == "late" {
            life.command_pet(id);
        }
        life.time += skip;
        life.finish_sleep_tick(&mut w, std::iter::once(&mut a));
        life.finish_sleep_tick(&mut w, std::iter::once(&mut a));
        let found = gifts(&reload(&life));
        assert_eq!(
            found.len(),
            usize::from(matches!(case, "night" | "twins")),
            "{case}"
        );
        if let Some(item) = found.first() {
            assert!(matches!(item, 586 | 415 | 287 | 367 | 288 | 365 | 587));
        }
        w.set(0, Y + 1, 0, Block::Air);
    }
}

#[test]
fn only_cats_hiss_during_an_actual_phantom_dive() {
    let (base, mut w) = arena();
    let (actor, p) = player(1, -2);
    for kind in [Cat, Ocelot] {
        let mut life = base.clone();
        let id = add(&mut life, kind, 0, 0);
        if kind == Cat {
            life.environment.owner.insert(id, actor.owner);
        }
        add(&mut life, Phantom, 4, 0);
        life.entities[1].at[1] += 4.;
        for t in 1..=20 {
            life.tick_players(&mut w, [(&actor, &p)]);
            if matches!(t, 11 | 14) {
                life = reload(&life);
            }
            assert_eq!(
                view(&life, id).feline_pose() == FelinePose::Hiss,
                kind == Cat && (12..20).contains(&t),
                "{kind:?} {t}"
            );
        }
    }
}

#[test]
fn an_unlit_creeper_only_avoids_live_visible_felines_through_six_blocks() {
    let (base, mut w) = arena();
    let (actor, p) = player(74, 5);
    for kind in [Cat, Ocelot] {
        for (d, alive, cover, flee) in [
            (5.999, true, false, true),
            (6., true, false, true),
            (6.001, true, false, false),
            (5., false, false, false),
            (5., true, true, false),
        ] {
            for y in Y..Y + 3 {
                w.set(-3, y, 0, if cover { Block::Stone } else { Block::Air });
            }
            let mut life = base.clone();
            let id = add(&mut life, Creeper, 0, 0);
            add(&mut life, kind, -6, 0);
            life.entities[1].at[0] = 0.5 - d;
            if !alive {
                life.entities[1].health = 0;
            }
            life.tick_players(&mut w, [(&actor, &p)]);
            assert_eq!(
                life.brains[&id].plan.goal == Goal::Flee,
                flee,
                "{kind:?} at {d}, alive={alive}, cover={cover}"
            );
        }
    }
}

mod morning;
