use super::*;

fn raise() -> (Life, Explorer, Aim) {
    let mut life = Life {
        time: 120,
        ..Life::default()
    };
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(SHIELD));
    let aim = Aim {
        feet: [0.5, 116., 0.5],
        direction: [0., 0., -1.],
        hit: None,
        can_place: true,
        slot: 0,
    };
    life.act(&mut World::new(64), &mut a, aim, false, Some(Command::Use));
    (life, a, aim)
}

#[test]
fn workbench_guard_accepts_mixed_planks_and_checks_the_iron_position() {
    let p = Some(Stack::one(5));
    let iron = Some(Stack::one(265));
    let mut grid = crate::CraftGrid {
        slots: [p, iron, p, p, p, p, None, p, None],
    };
    grid.slots[5].as_mut().unwrap().meta = 2;
    let shield = Stack::one(SHIELD);
    assert_eq!(grid.result(true), Some(shield));
    assert_eq!(grid.result(false), None);
    grid.slots.swap(1, 4);
    assert_eq!(grid.result(true), None);
    assert!(crate::creative::search("shield").any(|(_, item, _)| item == shield));
    assert!(
        Stack {
            meta: 335,
            ..shield
        }
        .valid()
    );
    assert!(
        !Stack {
            meta: 336,
            ..shield
        }
        .valid()
    );
    assert!(!Stack { count: 2, ..shield }.valid());
}

#[test]
fn guard_delay_and_contact_half_plane_are_authoritative() {
    let (mut l, mut a, aim) = raise();
    let front = [0., -0.25, 1.];
    for age in 0..5 {
        assert_eq!(guard_lift(a.weapon_progress(l.time + age)), age as f32 / 5.);
        assert!(!a.guard_hit(l.time + age, front, 4));
    }
    assert_eq!(a.interaction.last_sound, None);
    assert!(a.guard_hit(125, front, 2));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(SHIELD)));
    assert_eq!(a.weapon_progress(125), Some(0));
    assert!(!a.guard_hit(126, [1., 0., -0.001], 4));
    assert!(!a.guard_hit(126, [0., 1., 0.], 4));
    assert!(a.guard_hit(126, [1., 0., 0.], 3));
    assert!(a.guard_hit(127, [-1., 0., 0.001], 4));
    assert_eq!(a.pack.items.belt[0].unwrap().meta, 9);
    assert_eq!(
        a.interaction.last_sound,
        Some((127, ActionSound::ShieldBlock))
    );
    let cue = a.interaction.gesture(129);
    assert_eq!(
        cue.audible(126, 129, 8.),
        Some((ActionSound::ShieldBlock, 0.5))
    );
    assert_eq!(cue.audible(127, 129, 8.), None);
    assert_eq!(cue.audible(126, 129, 16.), None);
    a.guard_facing = [0., 1.];
    assert!(!a.guard_hit(128, front, 4));
    assert!(a.guard_hit(128, [0., 0., -1.], 4));
    l.time = 129;
    l.act(
        &mut World::new(64),
        &mut a,
        aim,
        false,
        Some(Command::ReleaseWeapon),
    );
    assert!(!a.guard_hit(130, [0., 0., -1.], 4));
    assert_eq!(a.weapon_progress(130), None);
    assert!(l.entities.is_empty());
}

#[test]
fn blocking_melee_starts_the_personal_combat_window_without_taking_damage() {
    use crate::progress::Goal;
    for age in [100, 101] {
        let (mut life, mut actor, aim) = raise();
        let mut player = Player::new(64);
        player.relocate(aim.feet);
        player.yaw = 0.;
        life.time += u64::from(GUARD_DELAY);
        assert!(!life.hit_player_melee(&mut actor, &player, [0.5, 116., -2.5], 6, false, 77));
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 7);
        assert!(!actor.journal.has(Goal::Adventure));
        actor.journal.ticks += age;
        assert!(life.hit_player(&mut actor, aim.feet, 50, false));
        assert_eq!(actor.journal.has(Goal::Adventure), age == 100);
        let mut attacker = Explorer {
            owner: 77,
            ..Default::default()
        };
        life.deliver_progress(&mut attacker);
        assert_eq!(attacker.journal.has(Goal::Adventure), age == 100);
        assert!(!attacker.journal.has(Goal::Enemy));
    }
}

#[test]
fn all_axes_disable_a_ready_player_shield_for_one_hundred_ticks() {
    for id in [258, 271, 275, 279, 286, 666, 764] {
        let (mut life, mut actor, aim) = raise();
        let mut attacker = Explorer::default();
        attacker.pack.items.belt[0] = Some(Stack::one(id));
        assert!(attacker.melee_disables_shield(0));
        assert!(!attacker.melee_disables_shield(1));
        let mut player = Player::new(64);
        player.relocate(aim.feet);
        player.yaw = 0.;
        // The melee pass immediately precedes the fifth tick of use.
        life.time = 124;
        assert!(!life.hit_player_melee(&mut actor, &player, [0.5, 116., -2.5], 9, true, 77));
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 10);
        assert_eq!(
            actor.interaction.last_sound,
            Some((125, ActionSound::ShieldBlock))
        );
        assert!(actor.weapon.is_none() && actor.weapon_pose.is_none());
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let mut world = World::new(64);
        for now in [125, 224, 225] {
            life.time = now;
            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(actor.weapon.is_some(), now == 225, "axe {id}, tick {now}");
        }
    }
}

#[test]
fn an_axe_does_not_disable_shields_while_using_the_other_hand() {
    let (_, _, aim) = raise();
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(258));
    actor.gear.offhand = Some(Stack::one(SHIELD));
    assert!(actor.melee_disables_shield(0));
    life.act(
        &mut World::new(64),
        &mut actor,
        aim,
        false,
        Some(Command::Use),
    );
    assert!(actor.offhand_view().unwrap().active);
    assert!(!actor.melee_disables_shield(0));
}

#[test]
fn stale_selection_early_contact_and_a_broken_guard_never_absorb_twice() {
    for (elapsed, selected, blocked) in [(3, 0, false), (8, 1, false), (8, 0, true)] {
        let (mut life, mut actor, aim) = raise();
        life.time += elapsed;
        let mut player = Player::new(64);
        player.relocate(aim.feet);
        player.slot = selected;
        player.yaw = 0.;
        actor.pack.items.belt[0] = Some(Stack {
            meta: 335,
            ..Stack::one(SHIELD)
        });
        let origin = [0.5, 116., -2.5];
        assert_eq!(
            life.hit_player_melee(&mut actor, &player, origin, 6, true, 77),
            !blocked
        );
        assert_eq!(actor.pack.items.belt[0].is_none(), blocked);
        if blocked {
            assert_eq!(
                actor.interaction.last_sound,
                Some((129, ActionSound::ShieldBreak))
            );
            assert!(life.hit_player_melee(&mut actor, &player, origin, 6, true, 77));
        } else {
            assert!(!life.afflictions.disabled(actor.owner, life.time + 1));
        }
        assert_eq!(actor.vitals.health, 14);
    }
}

#[test]
fn last_guard_absorbs_the_hit_then_breaks_and_invalid_hands_never_defend() {
    let (_, mut a, _) = raise();
    let front = [0., 0., 1.];
    a.pack.items.belt[0] = Some(Stack::one(267));
    assert!(!a.guard_hit(130, front, 4));
    a.pack.items.belt[0] = Some(Stack {
        meta: 331,
        ..Stack::one(SHIELD)
    });
    let mut reload: Explorer = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    assert!(!reload.guard_hit(130, front, 4));
    assert!(a.guard_hit(130, front, 4));
    assert_eq!(
        a.interaction.last_sound,
        Some((130, ActionSound::ShieldBreak))
    );
    assert_eq!(a.pack.items.belt[0], None);
    assert!(!a.guard_hit(131, front, 4));
    assert_eq!(a.weapon_progress(131), None);
}

#[test]
fn selection_changes_end_a_ready_guard_before_the_action_phase() {
    for switched in [true, false] {
        let (mut life, mut actor, aim) = raise();
        let mut player = Player::new(64);
        player.feet = aim.feet;
        player.yaw = 0.;
        life.time += u64::from(GUARD_DELAY);
        let mut world = World::new(64);
        life.tick_avatar(&mut world, &mut actor, &mut player, false);
        assert_eq!(actor.weapon_pose, Some(0));
        life.time += 1;
        if switched {
            player.slot = 1;
            actor.pack.items.belt[1] = Some(Stack::one(SHIELD));
        } else {
            actor.pack.items.belt[0] = None;
        }
        life.tick_avatar(&mut world, &mut actor, &mut player, false);
        assert!(!actor.guard_hit(life.time, [0., 0., 1.], 5));
        assert_eq!(actor.weapon_pose, None);
        assert!(actor.weapon.is_none());
    }
}

#[test]
fn blast_guard_preserves_pressure_with_exact_delay_wear_and_facing() {
    let mut world = World::new(64);
    for (power, wear, impulse) in [
        (3, 21, [0.31722, 0.48954]),
        (4, 34, [0.37387, 0.57696]),
        (6, 61, [0.43051, 0.66437]),
    ] {
        for age in [0, 4, 5, 12] {
            for sign in [-1., 1.] {
                let (mut life, mut actor, _) = raise();
                let mut player = Player::new(64);
                player.feet = [0.5, 116.5, 0.5 + 2.5 * sign];
                player.yaw = 0.;
                life.time += age;
                let burst = life
                    .machines
                    .detonate(&mut world, [0, 116, 0], power, life.time);
                life.apply_blast(&mut world, burst);
                life.tick_avatar(&mut world, &mut actor, &mut player, false);
                let guarded = age >= 5 && sign > 0.;
                assert_eq!(
                    actor.vitals.health,
                    if guarded { 20 } else { 0 },
                    "age {age} sign {sign} power {power}"
                );
                if guarded {
                    assert_eq!(actor.pack.items.belt[0].unwrap().meta, wear);
                    let [x, y, z] = player.launch_velocity().unwrap();
                    assert_eq!(x, 0.);
                    assert!((y / 20. - impulse[0]).abs() < 0.0001);
                    assert!((z / 20. - impulse[1]).abs() < 0.0001);
                    assert!(!player.grounded());
                }
            }
        }
    }
}

#[test]
fn destroyed_cover_still_shelters_the_defender_and_action_blasts_consume_one_guard() {
    let (mut life, mut actor, aim) = raise();
    life.time += 6;
    let mut world = World::new(64);
    for y in 115..=118 {
        world.set(0, y, -1, Block::Dirt);
    }
    let mut player = Player::new(64);
    player.feet = aim.feet;
    player.yaw = 0.;
    let burst = life
        .machines
        .detonate(&mut world, [0, 116, -2], 4, life.time);
    assert!(burst.broken.contains_key(&[0, 116, -1]));
    life.apply_blast(&mut world, burst);
    life.tick_avatar(&mut world, &mut actor, &mut player, false);
    assert_eq!(actor.vitals.health, 20);
    assert_eq!(actor.pack.items.belt[0].unwrap().meta, 0);
    assert_eq!(player.launch_velocity(), None);

    let start = life.blasts.len();
    let burst = life
        .machines
        .detonate(&mut world, [0, 116, -2], 4, life.time);
    life.apply_blast_from(&mut world, burst, mechanisms::BlastSource::BlockOrMob);
    life.action_damage(&mut world, &mut actor, aim.feet, start);
    assert_eq!(actor.vitals.health, 20);
    assert!(actor.pack.items.belt[0].unwrap().meta > 0);
}

#[test]
fn weaker_unshielded_blast_still_hits_on_the_same_tick() {
    let (mut life, mut actor, aim) = raise();
    life.time += 6;
    let mut world = World::new(64);
    for (z, power) in [(-2, 6), (5, 3)] {
        let burst = life
            .machines
            .detonate(&mut world, [0, 116, z], power, life.time);
        life.apply_blast(&mut world, burst);
    }
    life.tick_actor(&mut world, &mut actor, aim.feet, false);
    assert!((1..20).contains(&actor.vitals.health));
    assert!(actor.pack.items.belt[0].unwrap().meta > 0);
}

#[test]
fn player_blast_damage_respects_difficulty_on_contact_and_during_actions() {
    use Difficulty::*;
    let mut world = World::new(64);
    for power in [3, 6] {
        for action in [false, true] {
            let mut losses = Vec::new();
            for difficulty in [Peaceful, Easy, Normal, Hard] {
                let mut life = Life::default();
                life.rules.difficulty = difficulty;
                let feet = [0.5, 116.5, 0.5 + f32::from(power) * 4. / 3.];
                let burst = life
                    .machines
                    .detonate(&mut world, [0, 116, 0], power, life.time);
                let normal = burst.player_impact(&mut world, feet).0;
                assert_eq!(normal, if power == 3 { 10 } else { 19 });
                life.apply_blast_from(&mut world, burst, mechanisms::BlastSource::BlockOrMob);
                let mut actor = Explorer::default();
                if action {
                    life.action_damage(&mut world, &mut actor, feet, 0);
                } else {
                    life.tick_actor(&mut world, &mut actor, feet, false);
                }
                losses.push(20 - actor.vitals.health);
            }
            assert_eq!(
                losses,
                if power == 3 {
                    [0, 6, 10, 15]
                } else {
                    [0, 10, 19, 20]
                },
                "power {power}, action {action}"
            );
        }
    }
}

#[test]
fn blast_difficulty_affects_guard_wear_but_not_knockback() {
    use Difficulty::*;
    let mut world = World::new(64);
    let mut launches = Vec::new();
    for (difficulty, wear) in [(Peaceful, 0), (Easy, 7), (Normal, 11), (Hard, 16)] {
        let (mut life, mut actor, _) = raise();
        life.time += u64::from(GUARD_DELAY);
        life.rules.difficulty = difficulty;
        let mut player = Player::new(64);
        player.feet = [0.5, 116.5, 4.5];
        player.yaw = 0.;
        let burst = life
            .machines
            .detonate(&mut world, [0, 116, 0], 3, life.time);
        life.apply_blast(&mut world, burst);
        life.tick_avatar(&mut world, &mut actor, &mut player, false);
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.pack.items.belt[0].unwrap().meta, wear);
        launches.push(player.launch_velocity().unwrap());
    }
    assert!(launches.windows(2).all(|pair| pair[0] == pair[1]));
}

#[test]
fn blast_protection_stacks_on_the_impulse_without_erasing_existing_motion() {
    let mut world = World::new(64);
    let mut life = Life::default();
    let burst = life.machines.detonate(&mut world, [0, 116, 0], 3, 0);
    let feet = [0.5, 116.5, 4.5];
    let moving = [1., 2., -1.];
    let mut reference = Player::new(64);
    reference.feet = feet;
    reference.blast_impulse(burst.origin(), burst.player_impact(&mut world, feet).1);
    let impulse = reference.launch_velocity().unwrap();
    assert!(impulse[2] > 0.);
    for (spell, levels, scale) in [
        (4, [4, 4], 1.),
        (3, [1, 0], 0.85),
        (3, [4, 0], 0.40),
        (3, [2, 4], 0.10),
        (3, [4, 3], 0.),
    ] {
        let mut actor = Explorer::default();
        for (i, level) in levels.into_iter().enumerate() {
            let mut piece = Stack::one(310 + i as u16);
            let mut enchants = piece.spells();
            if level != 0 {
                enchants.add(spell, level);
                piece.enchant(enchants);
            }
            actor.gear.armor[i] = Some(piece);
        }
        let mut player = Player::new(64);
        player.feet = feet;
        if scale == 0. {
            let mut still = actor.clone();
            still.blast_hit(
                0,
                Difficulty::Normal,
                &mut world,
                feet,
                (&burst, None),
                |impulse| impulse.apply(&mut player),
            );
            assert!(player.launch_velocity().is_none());
        }
        player.reconcile_launch(Some(moving));
        assert_eq!(
            actor.blast_hit(
                0,
                Difficulty::Normal,
                &mut world,
                feet,
                (&burst, None),
                |impulse| { impulse.apply(&mut player) }
            ),
            10
        );
        let after = player.launch_velocity().unwrap();
        for i in 0..3 {
            assert!(
                (after[i] - moving[i] - impulse[i] * scale).abs() < 1e-5,
                "{spell} {levels:?} {after:?}"
            );
        }
    }
}

#[test]
fn hardcore_explosions_use_hard_damage_even_with_legacy_normal_rules() {
    for action in [false, true] {
        let mut world = World::new(64);
        let mut life = Life::default();
        let mut actor = Explorer {
            mode: crate::progress::Mode::Hardcore,
            ..Explorer::default()
        };
        let feet = [0.5, 116.5, 4.5];
        let burst = life
            .machines
            .detonate(&mut world, [0, 116, 0], 3, life.time);
        life.apply_blast(&mut world, burst);
        if action {
            life.action_damage(&mut world, &mut actor, feet, 0);
        } else {
            life.tick_actor(&mut world, &mut actor, feet, false);
        }
        assert_eq!(actor.vitals.health, 5, "action {action}");
    }
}
