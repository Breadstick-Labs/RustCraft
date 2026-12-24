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
