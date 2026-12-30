use super::*;

fn crosses(e: &Entity, age: u32, side: f32, height: f32) -> bool {
    let target = ProjectileTarget::new(e, &Default::default()).unwrap();
    let mut shot = Sweep::new([side, height, 4.], [0., 0., -8.], age, None);
    target.test(&mut shot, None);
    shot.hit == Some(BodyHit::Creature(e.id))
}

#[test]
fn fast_shots_clip_each_creature_at_its_own_edges() {
    for (body, radius, height) in [
        (Body::Creature(Creature::Villager), 0.3, 1.95),
        (Body::Young(Creature::Villager), 0.245, 0.98),
        (Body::Creature(Creature::Vex), 0.2, 0.8),
        (Body::Creature(Creature::Skeleton), 0.3, 1.99),
        (Body::Creature(Creature::Breeze), 0.3, 1.77),
        (Body::Young(Creature::GlowSquid), 0.25, 0.5),
        (Body::Creature(Creature::Turtle), 0.6, 0.4),
    ] {
        let mut l = Life::default();
        l.entity([0.; 3], body, 1);
        let e = &l.entities[0];
        for (age, extra) in [
            (0, 0.),
            (1, 0.),
            (2, 0.05),
            (6, 0.25),
            (7, 0.30),
            (120, 0.30),
        ] {
            let side = radius + extra;
            let top = height + extra;
            assert!(
                crosses(e, age, side - 0.001, top - 0.001),
                "{body:?} age {age}"
            );
            assert!(crosses(e, age, -side + 0.001, -extra + 0.001));
            assert!(!crosses(e, age, side + 0.001, height * 0.5));
            assert!(!crosses(e, age, -side - 0.001, height * 0.5));
            assert!(!crosses(e, age, 0., top + 0.001));
            assert!(!crosses(e, age, 0., -extra - 0.001));
        }
    }
}

#[test]
fn changing_cube_sizes_move_the_arrow_contact_surface() {
    let mut l = Life::default();
    l.entity([0.; 3], Body::Creature(Creature::Slime), 4);
    let e = &mut l.entities[0];
    for size in [4, 1, 3, 2] {
        assert!(e.set_cube_size(size));
        let span = 0.52 * f32::from(size);
        assert!(crosses(e, 0, span * 0.5 - 0.001, span - 0.001));
        assert!(!crosses(e, 0, span * 0.5 + 0.001, 0.1));
        assert!(!crosses(e, 0, 0., span + 0.001));
    }
}

#[test]
fn a_short_throw_cannot_step_over_a_villager() {
    for offset in [0., 1.1] {
        let mut l = Life::default();
        let mut w = World::with_generator(1, rustcraft_voxel::Generator::FurnishedEnd);
        l.spawn_creature([0.33, 116., offset], Creature::Villager);
        let egg = l.throw_item([0., 116.7, 0.], [1., 0., 0.], 344, Some(99));
        l.tick(&mut w, &[[3., 116., 0.]]);
        assert_eq!(
            l.entities.iter().any(|e| e.id == egg && e.health > 0),
            offset > 0.
        );
    }
}

#[test]
fn ender_pearl_delay_follows_the_player_across_hands_and_reload() {
    use crate::progress::Mode;
    for mode in [Mode::Survival, Mode::Creative] {
        let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
        let mut l = Life::default();
        let mut a = Explorer {
            mode,
            ..Default::default()
        };
        let aim = Aim {
            feet: [1.5, 116., 1.5],
            direction: [0., 0., 1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        let cast = |l: &mut Life, w: &mut World, a: &mut Explorer, slot| {
            l.act(w, a, Aim { slot, ..aim }, false, Some(Command::Use));
        };
        let pearl = Stack::one(368);
        // A rejected use must not lock either hand. Old saves omit the timer.
        a.pack.items.belt[0] = Some(Stack { meta: 1, ..pearl });
        cast(&mut l, &mut w, &mut a, 0);
        assert!(l.entities.is_empty() && a.pearl_cooldown.ready());
        a.pack.items.belt[0] = Some(pearl);
        a.gear.offhand = Some(pearl);
        let old = serde_json::to_value(&a).unwrap();
        assert!(old.get("pearl_cooldown").is_none());
        a = serde_json::from_value(old).unwrap();

        cast(&mut l, &mut w, &mut a, 0);
        let kept = (mode == Mode::Creative).then_some(pearl);
        assert_eq!(a.pack.items.belt[0], kept);
        assert!(a.wind_cooldown.ready() && a.fruit_cooldown.ready());
        let mut saved = serde_json::to_value(&a).unwrap();
        assert_eq!(saved["pearl_cooldown"], 20);
        a = serde_json::from_value(saved.clone()).unwrap();
        saved["pearl_cooldown"] = 21.into();
        assert!(serde_json::from_value::<Explorer>(saved).is_err());

        // An empty main hand selects the offhand. Neither extra commands
        // nor the flight (still airborne here) own the reuse delay.
        for _ in 0..20 {
            cast(&mut l, &mut w, &mut a, 1);
            assert_eq!(a.gear.offhand, Some(pearl));
            assert_eq!(a.journal.used[&368], 1);
            assert_eq!(l.entities.len(), 1);
            l.tick_actor(&mut w, &mut a, aim.feet, false);
        }
        cast(&mut l, &mut w, &mut a, 1);
        assert_eq!(a.gear.offhand, kept);
        assert_eq!(a.journal.used[&368], 2);
        assert_eq!(l.entities.len(), 2);
        assert!(
            l.entities
                .iter()
                .all(|e| matches!(e.body, Body::Thrown { item: 368, .. }))
        );
    }
}

#[test]
fn a_cooling_item_passes_use_to_a_different_offhand_stack() {
    use crate::progress::Mode;
    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    let aim = Aim {
        feet: [1.5, 116., 1.5],
        direction: [0., 0., 1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    for mode in [Mode::Survival, Mode::Creative] {
        for main in [
            Stack {
                count: 2,
                ..Stack::one(368)
            },
            Stack {
                count: 2,
                ..Stack::one(wind::CHARGE)
            },
            GoatHorn::ALL[0].stack(),
        ] {
            let mut l = Life::default();
            let mut a = Explorer {
                mode,
                owner: 57,
                ..Default::default()
            };
            let other = Stack::one(332);
            a.pack.items.belt[0] = Some(main);
            a.gear.offhand = Some(other);
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(a.interaction.hand, Hand::Main);
            assert_eq!(a.gear.offhand, Some(other));
            let remaining = a.pack.items.belt[0].expect("main item still held");
            let launched = l.entities.len();
            match main.id {
                368 => assert!(!a.pearl_cooldown.ready()),
                wind::CHARGE => assert!(!a.wind_cooldown.ready()),
                _ => assert!(!a.horn_cooldown.ready()),
            }

            // The delay belongs to the player and survives a restore. A
            // second valid stack of the same kind cannot evade it either.
            a = serde_json::from_value(serde_json::to_value(&a).unwrap()).unwrap();
            a.gear.offhand = Some(main);
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(a.gear.offhand, Some(main));
            assert_eq!(l.entities.len(), launched);
            a.gear.offhand = Some(other);
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(a.interaction.hand, Hand::Off);
            assert_eq!(a.pack.items.belt[0], Some(remaining));
            assert_eq!(a.gear.offhand, (mode == Mode::Creative).then_some(other));
            assert_eq!(a.journal.used[&332], 1);
            assert_eq!(l.entities.len(), launched + 1);
            let shot = l.entities.last().unwrap();
            assert!(matches!(shot.body, Body::Thrown { item: 332, .. }));
            assert_eq!(l.throwers.get(&shot.id), Some(&a.owner));
        }
    }
}

#[test]
fn a_returned_pearl_uses_loaded_room_on_the_incoming_side_only() {
    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    let hit = [15.9999, 116., 8.5];
    let start = [15.9, 116., 8.5];
    w.set(15, 115, 8, Block::Stone);
    let near = pearl_arrival(&w, start, hit, true).unwrap();
    assert!((15.5..=15.7).contains(&near[0]));
    assert_eq!(pearl_arrival(&w, hit, hit, true), None);
    assert_eq!(pearl_arrival(&w, [16.1, 116., 8.5], hit, true), None);
    assert_eq!(w.loaded_count(), 1);
    w.set(16, 115, 8, Block::Stone);
    assert_eq!(pearl_arrival(&w, start, hit, true), Some(hit));
    w.set(16, 116, 8, Block::Stone);
    assert_eq!(pearl_arrival(&w, start, hit, true), Some(near));
    w.set(15, 117, 8, Block::Stone);
    assert_eq!(pearl_arrival(&w, start, hit, true), None);
}

#[test]
fn rockets_bottles_and_snowballs_clear_a_glider_but_low_shots_still_hit() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    use crate::fireworks::ROCKET;
    use rustcraft_voxel::player::Player;

    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    let mut player = Player::from_pose([6.5, 116., 6.5], 0., 0., 0);
    assert!(
        player
            .glide_step(&mut w, true, false, false)
            .unwrap()
            .airborne
    );
    let low = wildlife::Observer::new(&Explorer::default(), &player);
    let [x, y, z] = low.feet;
    let gliding: &[wildlife::Observer] = &[low];
    let standing: &[wildlife::Observer] = &[wildlife::Observer::at(low.feet)];
    let potion = Formula::find(Kind::NightVision, Grade::Long).unwrap();
    for stack in [
        Stack::one(ROCKET),
        Stack::one(841),
        potion.stack(Delivery::Splash),
        Stack::one(332),
        Stack::one(ICE_BALL),
    ] {
        for (observers, height, hits) in [
            (gliding, 1.5, false),
            (gliding, 0.45, true),
            (standing, 1.5, true),
            (&[], 1.5, true),
        ] {
            let mut l = Life::default();
            let start = [x - 0.85, y + height, z];
            let east = [1., 0., 0.];
            match stack.id {
                ROCKET => l.fire_rocket(stack, start, [1.6, 0., 0.], None),
                332 => l.throw_stack(start, east, [0.; 3], stack, None),
                ICE_BALL => {
                    l.cast_ice(start, east, [0.; 3], None);
                }
                _ => l.cast_bottle(start, east, stack, None, [0.; 3]),
            }
            l.dispenser_flight(&mut w, &[low.feet], observers);
            let shot = &l.entities[0];
            assert_eq!(shot.health == 0, hits, "{stack:?} at {height}");
            if !hits {
                assert!(shot.at[0] > x && l.impacts.is_empty());
            }
        }
    }
}

#[test]
fn experience_bottles_fall_faster_than_potions_from_either_source() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    let potion = Formula::find(Kind::NightVision, Grade::Long).unwrap();
    for owner in [None, Some(71)] {
        for (stack, gravity) in [
            (Stack::one(841), 0.07),
            (potion.stack(Delivery::Splash), 0.05),
            (potion.stack(Delivery::Lingering), 0.05),
        ] {
            let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
            w.set(8, 110, 8, Block::Stone);
            let mut l = Life::default();
            let start = [8.5, 116., 8.5];
            l.cast_bottle(start, [0., 0., -1.], stack, owner, [0.; 3]);
            let Body::Thrown { mut velocity, .. } = l.entities[0].body else {
                unreachable!()
            };
            velocity[1] -= gravity;
            let expected = velocity.map(|v| v * 0.99);
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.step_machines(&mut w, &[[2.5, 116., 2.5]]);
            let Body::Thrown { velocity, .. } = l.entities[0].body else {
                unreachable!()
            };
            assert_eq!(velocity, expected);
            assert_eq!(
                l.entities[0].at,
                std::array::from_fn(|i| start[i] + expected[i])
            );
            assert!(l.impacts.is_empty());
        }
    }
}

#[test]
fn a_bottle_releases_experience_once_at_impact_across_a_save() {
    use crate::progress::Mode;
    for mode in [Mode::Survival, Mode::Creative] {
        let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
        w.set(6, 115, 7, Block::Stone);
        let mut l = Life::default();
        let mut a = Explorer {
            mode,
            ..Default::default()
        };
        let aim = Aim {
            feet: [6.5, 116., 7.5],
            direction: [0., -1., 0.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        a.pack.items.belt[0] = Stack::checked(841, 0, 2);
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        let count = if mode == Mode::Creative { 2 } else { 1 };
        assert_eq!(a.pack.items.belt[0], Stack::checked(841, 0, count));
        assert!(l.encounter.view(aim.feet).rewards.is_empty());
        assert!(
            l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Thrown { item: 841, .. }))
        );
        let mut restored: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for _ in 0..6 {
            restored.step_machines(&mut w, &[aim.feet]);
        }
        let orbs = restored.encounter.view(aim.feet).rewards;
        assert_eq!(orbs.len(), 1);
        assert!((orbs[0][1] - 116.).abs() < 0.01);
        restored.collect_experience(&mut a, aim.feet);
        let xp = 7 * a.gear.levels + a.gear.progress;
        assert!((3..=11).contains(&xp));
        restored.step_machines(&mut w, &[aim.feet]);
        assert!(restored.encounter.view(aim.feet).rewards.is_empty());
    }
}

#[test]
fn an_expired_bottle_cannot_release_experience() {
    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    let mut l = Life::default();
    let feet = [1.5, 116., 1.5];
    w.set(1, 115, 1, Block::Stone);
    l.throw_item(feet, [0., -1., 0.], 841, None);
    l.entities.last_mut().unwrap().age = 120;
    l.step_machines(&mut w, &[feet]);
    assert!(l.encounter.view(feet).rewards.is_empty());
}

#[test]
fn a_spyglass_needs_a_tall_workbench_grid_and_survives_use() {
    let mut grid = crate::CraftGrid::default();
    grid.slots[1] = Some(Stack::one(655));
    grid.slots[4] = Some(Stack::one(605));
    grid.slots[7] = Some(Stack::one(605));
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.result(true), Some(Stack::one(840)));
    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let aim = Aim {
        feet: [1.5, 116., 1.5],
        direction: [0., 0., 1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    a.pack.items.belt[0] = grid.result(true);
    a.gear.offhand = Some(Stack::one(841));
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(840)));
    assert_eq!(a.gear.offhand, Some(Stack::one(841)));
    assert!(l.entities.is_empty());
}
