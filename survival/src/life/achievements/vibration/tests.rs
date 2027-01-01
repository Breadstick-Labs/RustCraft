use super::*;
use crate::{
    Stack,
    life::{Aim, Command},
};
use rustcraft_voxel::{Block, Block::*};

const SITE: Cell = [8, 116, 8];
const AIM: Aim = Aim {
    feet: [8.5, 115., 11.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: true,
};

fn land(l: &mut Life, w: &mut World, a: &mut Explorer, height: f32, sneak: bool) {
    let mut p = Player::from_pose([8.5, height, 8.5], 0., 0., 0);
    p.sneaking = sneak;
    l.tick_avatar(w, a, &mut p, false);
    for _ in 0..20 {
        assert!(!a.journal.has(Goal::AvoidVibration), "still in the air");
        p.step(w, Default::default(), false, 0.05);
        l.tick_avatar(w, a, &mut p, false);
        if p.grounded() {
            return;
        }
    }
    panic!("never landed: {:?}", p.feet);
}

#[test]
fn a_quiet_landing_checks_the_listener_before_its_cooldown() {
    for (block, range, sneak, earns) in [
        (SculkSensor, 8, true, true),
        (SculkSensor, 9, true, false),
        (SculkShrieker, 1, true, false),
        (CalibratedSculkSensor, 16, true, true),
        (CalibratedSculkSensor, 17, true, false),
        (SculkSensorActive, 1, true, true),
        (SculkSensor, 2, false, false),
        (Air, 2, true, false),
    ] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut w = World::new(7);
        w.set(8, 115, 8, Stone);
        w.set(8 + range, 116, 8, block);
        land(&mut l, &mut w, &mut a, 116.25, sneak);
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{block:?} {range} {sneak}"
        );
        if earns {
            assert!(l.machines.listens_for_player(&w, SITE));
        }
    }
}

#[test]
fn crossing_cells_in_a_flat_crouch_emits_no_step() {
    for floor in [Stone, BlackWool] {
        let mut l = Life::default();
        let mut w = World::new(7);
        for x in 6..=14 {
            w.set(x, 115, 8, floor);
        }
        w.set(9, 116, 10, SculkSensor);
        let mut a = Explorer::default();
        let mut p = Player::from_pose([7.95, 116., 8.5], 0., 0., 0);
        p.sneaking = true;
        for _ in 0..40 {
            p.step(&mut w, [1., 0.].into(), false, 0.05);
            assert!(p.grounded());
            l.tick_avatar(&mut w, &mut a, &mut p, true);
            assert!(!a.journal.has(Goal::AvoidVibration));
        }
        assert!(p.feet[0] > 10.);
        assert!(l.machines.listens_for_player(&w, cell(p.feet)));
    }
}

#[test]
fn an_in_flight_vibration_keeps_a_listener_busy() {
    let mut l = Life::default();
    let mut a = Explorer::default();
    let mut w = World::new(7);
    w.set(8, 115, 8, Stone);
    w.set(12, 116, 8, SculkSensor);
    l.machines.vibrate(&mut w, SITE, l.time, 6, false);
    assert!(!l.machines.listens_for_player(&w, SITE));
    land(&mut l, &mut w, &mut a, 118., true);
    assert!(!a.journal.has(Goal::AvoidVibration));
    for _ in 0..5 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(l.machines.sculk_frequency([12, 116, 8]), 6);
}

#[test]
fn swimming_and_climbing_count_distance_even_between_blocks() {
    for climb in [false, true] {
        let mut l = Life::default();
        let mut w = World::new(7);
        for x in 7..=10 {
            for y in 110..=122 {
                w.set(x, y, 8, if climb { Ladder } else { Water });
            }
        }
        w.set(9, 116, 10, SculkSensor);
        let mut a = Explorer::default();
        let start = [7.95, 118.05, 8.5];
        let mut p = Player::from_pose(start, 0., 0., 0);
        p.sneaking = true;
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        let input = if climb { [0., 0.] } else { [1., 0.] };
        for _ in 0..50 {
            p.step(&mut w, input.into(), climb, 0.05);
            assert!(!p.grounded(), "climb={climb} at {:?}", p.feet);
            l.tick_avatar(&mut w, &mut a, &mut p, !climb);
            let axis = usize::from(climb);
            let distance = (p.feet[axis] - start[axis]).abs();
            assert_eq!(
                a.journal.has(Goal::AvoidVibration),
                distance > 5. / 3.,
                "climb {climb} after {distance}"
            );
            if distance > 5. / 3. {
                break;
            }
        }
        assert!(a.journal.has(Goal::AvoidVibration), "{:?}", p.feet);
        assert!(l.machines.listens_for_player(&w, cell(p.feet)));
    }
}

#[test]
fn descending_scaffolding_checks_the_first_deck_that_catches_you() {
    let mut l = Life::default();
    let mut w = World::new(7);
    for y in 110..=120 {
        w.set(8, y, 8, Block::scaffold(0, false, false));
    }
    w.set(9, 116, 10, SculkSensor);
    let mut a = Explorer::default();
    let mut p = Player::from_pose([8.5, 118.05, 8.5], 0., 0., 0);
    p.sneaking = true;
    l.tick_avatar(&mut w, &mut a, &mut p, false);
    for _ in 0..10 {
        p.step(&mut w, Default::default(), false, 0.05);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.journal.has(Goal::AvoidVibration), p.grounded());
        if p.grounded() {
            assert_eq!(p.feet[1], 117.);
            return;
        }
    }
    panic!("never landed at the first deck");
}

#[test]
fn moving_into_water_or_relocating_never_invents_a_landing() {
    for change in ["water", "join", "teleport", "death"] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut w = World::new(7);
        w.set(8, 115, 8, Stone);
        w.set(10, 116, 8, SculkSensor);
        let mut p = Player::from_pose([8.5, 118., 8.5], 0., 0., 0);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        match change {
            "water" => {
                w.set(8, 116, 8, Water);
            }
            "join" => a = serde_json::from_value(serde_json::to_value(a).unwrap()).unwrap(),
            "teleport" => a.reset_fall(),
            "death" => a.vitals.health = 0,
            _ => unreachable!(),
        }
        p.relocate([8.5, 116., 8.5]);
        p.sneaking = true;
        p.step(&mut w, Default::default(), false, 0.05);
        assert!(p.grounded(), "{change}");
        for _ in 0..2 {
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            assert!(!a.journal.has(Goal::AvoidVibration), "{change}");
        }
    }
}

#[test]
fn quiet_item_use_requires_a_real_start_finish_or_projectile() {
    for (item, released, sneak, earns) in [
        (261, false, true, false), // No arrows.
        (260, false, true, false), // Full hunger.
        (536, false, true, false), // Charging a spear is silent.
        (536, true, true, false),
        (677, false, true, true),
        (677, false, false, false),
        (677, true, true, true),
        (332, false, true, true),
        (332, false, false, false),
        (4, false, true, false),
    ] {
        let mut l = Life::default();
        let mut w = World::new(7);
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(item));
        let mut p = Player::new(7);
        p.relocate(AIM.feet);
        let aim = AIM;
        w.set(10, 115, 11, SculkSensor);
        if released {
            l.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
            assert!(a.interaction.eating() || a.charging_spear(aim.slot));
            assert!(!a.journal.has(Goal::AvoidVibration));
            l.time += 1;
        }
        p.sneaking = sneak;
        let cmd = if released && item == 536 {
            Command::ReleaseWeapon
        } else if released {
            Command::EndMeal
        } else {
            Command::Use
        };
        l.act_from(&mut w, &mut a, aim, false, Some(cmd), Some(&p));
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{item} {released} {sneak}"
        );
    }
}

#[test]
fn a_quiet_landing_counts_before_wool_can_dampen_it() {
    let sensor = [10, 116, 8];
    for floor in [
        Stone,
        BlackWool,
        UpperWhiteWoolSlab,
        UpperWhiteWoolStairs,
        WhiteCarpet,
    ] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut w = World::new(7);
        w.set(8, 115, 8, Stone);
        w.set(8, if floor == WhiteCarpet { 116 } else { 115 }, 8, floor);
        w.set(10, 115, 8, Stone);
        w.set(10, 116, 8, SculkSensor);
        land(&mut l, &mut w, &mut a, 118., true);
        assert!(a.journal.has(Goal::AvoidVibration), "{floor:?}");
        assert!(l.machines.listens_for_player(&w, SITE));
        for _ in 0..3 {
            l.tick(&mut w, &[]);
        }
        assert_eq!(l.machines.sculk_frequency(sensor), 0);
    }
}

#[test]
fn a_warden_in_earshot_counts_without_a_sensor_even_through_a_wall() {
    for (range, height, health, earns) in [
        (16, 114., 500, true),
        (16, 116., 500, false),
        (5, 116., 500, true),
        (5, 116., 0, false),
    ] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut w = World::new(7);
        w.set(8, 115, 8, Stone);
        w.set(10, 116, 8, Wool);
        l.entity(
            [8.5 + range as f32, height, 8.5],
            Body::Creature(Creature::Warden),
            health,
        );
        land(&mut l, &mut w, &mut a, 116.25, true);
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{range} {height} {health}"
        );
    }
}

#[test]
fn throws_use_the_shot_cell_and_held_uses_the_player_cell() {
    for (item, sensor_y, earns) in [
        (332, 116, true),
        (332, 115, false),
        (677, 116, false),
        (677, 115, true),
        (780, 115, true),
    ] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut w = World::new(7);
        a.pack.items.belt[0] = Some(Stack::one(item));
        let mut p = Player::from_pose(AIM.feet, 0., 0., 0);
        p.sneaking = true;
        w.set(16, sensor_y, 11, SculkSensor);
        l.act_from(&mut w, &mut a, AIM, false, Some(Command::Use), Some(&p));
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{item} {sensor_y}"
        );
    }
}

#[test]
fn bone_meal_only_vibrates_when_growth_leaves_some_in_the_hand() {
    for (off, count, grows, creative, sneak) in [
        (false, 1, true, false, true),
        (false, 2, true, false, true),
        (true, 1, true, false, true),
        (true, 2, true, false, true),
        (false, 2, false, false, true),
        (false, 2, true, false, false),
        (false, 1, true, true, true),
        (false, 2, true, true, true),
    ] {
        let mut l = Life::default();
        let mut w = World::new(7);
        let mut a = Explorer::default();
        if creative {
            a.mode = crate::progress::Mode::Creative;
        }
        let meal = Some(Stack {
            id: 351,
            meta: 15,
            count,
        });
        if off {
            a.gear.offhand = meal;
        } else {
            a.pack.items.belt[0] = meal;
        }
        w.set(8, 115, 8, Dirt);
        w.set(8, 116, 8, if grows { SweetBerryBush } else { Stone });
        w.set(10, 115, 11, SculkSensor);
        let mut p = Player::from_pose(AIM.feet, 0., 0., 0);
        p.sneaking = sneak;
        let aim = Aim {
            hit: Some((SITE, [8, 117, 8])),
            ..AIM
        };
        let result = l.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
        assert_eq!(
            matches!(result.field_action, Some(crate::life::FieldAction::Grow)),
            grows,
            "growth off={off} {count} creative={creative} sneak={sneak}"
        );
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            count > 1 && grows && sneak,
            "off={off} {count} creative={creative} sneak={sneak}"
        );
    }
}

#[test]
fn a_crossbow_finishes_loading_on_the_tick_that_consumes_the_arrow() {
    for sneak in [false, true] {
        let mut l = Life::default();
        let mut w = World::new(7);
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(532));
        a.pack.items.belt[1] = Some(Stack::one(262));
        let mut p = Player::from_pose(AIM.feet, 0., 0., 0);
        w.set(10, 115, 11, SculkSensor);
        l.act_from(&mut w, &mut a, AIM, false, Some(Command::Use), Some(&p));
        p.sneaking = sneak;
        l.time += 24;
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert!(a.pack.items.belt[1].is_some());
        assert!(!a.journal.has(Goal::AvoidVibration));
        l.time += 1;
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(
            a.pack.items.belt[0].unwrap().loaded_arrow(),
            Some(Stack::one(262))
        );
        assert_eq!(a.journal.has(Goal::AvoidVibration), sneak);
    }
}

#[test]
fn a_held_totem_fires_once_for_a_rescued_player() {
    for (damage, sneak) in [(30, true), (30, false), (4, true)] {
        let mut l = Life::default();
        let mut w = World::new(7);
        let mut a = Explorer::default();
        let mut p = Player::from_pose(AIM.feet, 0., 0., 0);
        a.gear.offhand = Some(Stack::one(705));
        w.set(10, 115, 11, SculkSensor);
        p.sneaking = sneak;
        assert!(l.hit_player(&mut a, [0.; 3], damage, false));
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.journal.has(Goal::Totem), damage == 30);
        assert_eq!(a.journal.has(Goal::AvoidVibration), damage == 30 && sneak);
        p.sneaking = true;
        l.time += 1;
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.journal.has(Goal::AvoidVibration), damage == 30 && sneak);
    }
}
