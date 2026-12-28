//! Timed controller and actor checks in a static shaft. Leave terrain
//! updates off so water, loose snow and the control rungs stay in place.
mod mattress;
use super::record;
use crate::life::{Explorer, Life};
use rustcraft_voxel::{Block, Block::*, Generator, World, player::Player};
use serde_json::json;

const X: i32 = 15;
const Y: i32 = 88;

#[test]
fn a_lava_landing_depends_on_submerged_travel_even_with_fire_resistance() {
    use crate::alchemy::{Dose, Effect};
    // Twelve blocks to the top of each pool, not to its submerged floor.
    for (liquid, depth, hp) in [
        (Air, 0, 11),
        (Water, 1, 20),
        (Lava, 1, 10),
        (Lava, 2, 16),
        (Lava, 3, 20),
        (Lava, 4, 20),
        (Lava, 5, 20),
        (Lava, 6, 20),
        (Lava, 7, 20),
        (Lava, 8, 20),
    ] {
        for samples in [1, 3, 6] {
            let (mut w, mut p, mut l, mut a) = rig((Y + depth + 12) as f32);
            for y in Y..Y + depth {
                w.set(X, y, 0, liquid);
            }
            a.gear.effects.push(Dose {
                effect: Effect::FireResistance,
                ticks: 400,
                amplifier: 0,
                splash: false,
            });
            l.tick_actor(&mut w, &mut a, p.feet, false);
            for t in 1..=250 {
                for i in 0..samples {
                    p.step(&mut w, Default::default(), false, 0.05 / samples as f32);
                    if t == 22 && samples == 6 && i == 0 {
                        restore(&mut w, &mut p, &mut l, &mut a);
                    }
                }
                l.time = t;
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                if p.grounded() {
                    break;
                }
            }
            assert_eq!(p.feet[1], Y as f32);
            assert_eq!(a.vitals.fire_ticks, 0);
            assert_eq!(
                a.vitals.health, hp,
                "{liquid:?} {depth} deep, {samples} samples, t={}",
                l.time
            );
            if liquid == Lava {
                let surface = (Y + depth) as f32 - 1. / 9.;
                for _ in 0..160 {
                    p.step(&mut w, Default::default(), true, 0.05);
                    if p.feet[1] >= surface {
                        break;
                    }
                }
                assert!(p.feet[1] >= surface, "stuck in the top layer");
            }
        }
    }
}

fn rig(start: f32) -> (World, Player, Life, Explorer) {
    let mut w = World::with_generator(77, Generator::End);
    w.set(X, Y - 1, 0, Stone);
    let mut p = Player::new(w.seed());
    p.relocate([X as f32 + 0.5, start, 0.5]);
    let mut a = Explorer::default();
    a.vitals.food = 10;
    (w, p, Life::default(), a)
}

fn restore(w: &mut World, p: &mut Player, l: &mut Life, a: &mut Explorer) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    let json = serde_json::to_vec(&(&*p, &*l, &*a)).unwrap();
    (*p, *l, *a) = serde_json::from_slice(&json).unwrap();
}

#[derive(Debug, PartialEq, Clone, Copy)]
struct Landing {
    tick: u64,
    y: f32,
    hp: u8,
}

fn descend(
    floor: Block,
    start: f32,
    cover: Block,
    band: &str,
    substeps: u32,
    reload: bool,
) -> Landing {
    let (mut w, mut p, mut life, mut actor) = rig(start);
    // An idle 24-block descent in still water outlasts a full breath.
    // Isolate landing damage in that shaft. The thin layer, gap and
    // timed drowning controls continue without a breathing effect.
    let timeout = if cover == Water && band == "all" {
        actor.gear.effects.push(crate::alchemy::Dose {
            effect: crate::alchemy::Effect::WaterBreathing,
            ticks: 1200,
            amplifier: 0,
            splash: false,
        });
        1200
    } else {
        800
    };
    w.set(X, Y, 0, floor);
    let levels = match band {
        "low" => 89..=89,
        "gap" => 97..=99,
        _ => 89..=116,
    };
    if cover != Air {
        for y in levels {
            w.set(X, y, 0, cover);
        }
    }
    life.tick_actor(&mut w, &mut actor, p.feet, false);
    let mut result: Option<Landing> = None;
    for t in 1..=timeout {
        let mut touchdown = None;
        for _ in 0..substeps {
            p.step(&mut w, Default::default(), false, 0.05 / substeps as f32);
            if p.grounded() {
                touchdown = Some(p.feet[1]);
            }
        }
        life.time = t;
        if substeps == 1 {
            life.tick_actor(&mut w, &mut actor, p.feet, false);
        } else {
            life.tick_avatar(&mut w, &mut actor, &mut p, false);
        }
        if reload && t == 5 {
            restore(&mut w, &mut p, &mut life, &mut actor);
        }
        if let Some(landed) = result {
            assert_eq!(actor.vitals.health, landed.hp);
            if t >= landed.tick + 12 {
                return landed;
            }
        } else if let Some(y) = touchdown {
            result = Some(Landing {
                tick: t,
                y,
                hp: actor.vitals.health,
            });
        } else {
            assert_eq!(
                actor.vitals.health, 20,
                "early hit on {floor:?} in {cover:?} at {}",
                p.feet[1]
            );
        }
    }
    panic!("no ground on {floor:?} in {cover:?}");
}

#[test]
fn fractional_floor_damage_is_once_at_the_physical_contact_even_across_a_save() {
    for (floor, height) in [
        (Stone, 16),
        (Slab, 8),
        (SnowLayer, 1),
        (SoulSand, 14),
        (Farmland, 15),
        (Fence, 24),
        (Chest, 14),
        (Cake, 8),
        (EnchantingTable, 12),
        (BedFootNorth, 9),
        (BedHeadNorth, 9),
        (LilyPad, 1),
        (Rail, 0),
        (StonePlate, 0),
    ] {
        let y = Y as f32 + height as f32 / 16.;
        for distance in [48, 49, 63, 64, 127, 128, 160] {
            for steps in [1, 3] {
                let start = y + distance as f32 / 16.;
                let expected = descend(floor, start, Air, "", steps, false);
                let restored = descend(floor, start, Air, "", steps, true);
                assert_eq!(expected, restored, "{floor:?} {distance} {steps}");
                assert_eq!(expected.y, y, "{floor:?}");
                let bed = floor.launch_id() == 26;
                let loss = match (distance, bed) {
                    (160, true) => 2,
                    (160, false) => 7,
                    (128, true) => 1,
                    (128, false) => 5,
                    (127, false) => 4,
                    (64, false) => 1,
                    _ => 0,
                };
                assert_eq!(expected.hp, 20 - loss, "{floor:?} {distance} {steps}");
                record(
                    "touchdown",
                    format!("{floor:?}/{distance}/{steps}"),
                    json!({"ticks":expected.tick,"height16":height,"health":expected.hp,"saved":true}),
                );
            }
        }
    }
}

#[test]
fn entering_a_slowing_cell_discards_the_previous_fall_but_a_second_drop_still_counts() {
    for b in [Ladder, Vines, Cobweb, Water] {
        for band in ["all", "low", "gap"] {
            for steps in [1, 3] {
                let expected = descend(Stone, 113., b, band, steps, false);
                let restored = descend(Stone, 113., b, band, steps, true);
                assert_eq!(expected, restored, "{b:?} {band} {steps}");
                if band == "gap" {
                    assert!(
                        (14..=17).contains(&expected.hp),
                        "{b:?} {steps} {expected:?}"
                    );
                } else {
                    assert_eq!(expected.hp, 20, "{b:?} {band} {steps}");
                }
                record(
                    "fall_break",
                    format!("{b:?}/{band}/{steps}"),
                    json!({"ticks":expected.tick,"health":expected.hp,"saved":true}),
                );
            }
        }
    }
}

#[test]
fn contact_extinguishes_at_ankle_depth_and_breath_follows_the_eyes() {
    for (base, height) in [(Stone, 16), (SoulSand, 14), (Farmland, 15), (Slab, 8)] {
        for kind in ["dry", "shallow", "thin", "deep", "edge", "lava"] {
            let y = Y as f32 + height as f32 / 16.;
            let (mut w, mut p, mut l, mut a) = rig(y);
            w.set(X, Y, 0, base);
            a.vitals.fire_ticks = 98;
            match kind {
                "deep" | "shallow" => {
                    for h in 1..=if kind == "deep" { 5 } else { 1 } {
                        w.set(X, Y + h, 0, Water);
                    }
                }
                "thin" => {
                    w.set(X, Y + 1, 0, WaterFlow7);
                }
                "edge" | "lava" => {
                    p.feet[0] += 0.49;
                    w.set(X + 1, Y, 0, if kind == "lava" { Lava } else { Water });
                }
                _ => {}
            }
            let duration = match kind {
                "deep" => 320,
                "lava" => 1,
                _ => 60,
            };
            for t in 1..=duration {
                p.step(&mut w, Default::default(), false, 0.05);
                l.time = t;
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                assert_eq!(p.feet[1], y);
                if t == 25 {
                    restore(&mut w, &mut p, &mut l, &mut a);
                }
            }
            let expected = match kind {
                "deep" => (18, 0, 0),
                "shallow" | "thin" => (20, 0, 300),
                // Either source ends at 8/9, below the farmland at 15/16.
                "edge" if height < 15 => (20, 0, 300),
                "lava" if height < 15 => (16, 300, 300),
                "lava" => (20, 97, 300),
                _ => (17, 38, 300),
            };
            let v = &a.vitals;
            assert_eq!((v.health, v.fire_ticks, v.air), expected, "{base:?}/{kind}");
            record(
                "body_contact",
                format!("{base:?}/{kind}"),
                json!({"ticks":duration,"height16":height,"health":v.health,"fire":v.fire_ticks,"air":v.air}),
            );
        }
    }
}

#[test]
fn a_slide_can_pause_then_resume_or_turn_into_a_new_fall() {
    for rung in [Ladder, Vines] {
        for exit in ["release", "broken", "side"] {
            let (mut w, mut p, mut l, mut a) = rig(113.);
            for x in X..=X + 3 {
                w.set(x, Y, 0, Stone);
            }
            for y in 97..=99 {
                w.set(X, y, -1, Stone);
                w.set(X, y, 0, rung);
            }
            p.yaw = 0.;
            p.sneaking = true;
            let mut ticks = 0;
            while p.feet[1] >= 100. {
                p.step(&mut w, Default::default(), false, 0.05);
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                ticks += 1;
                assert!(ticks < 30);
            }
            let hang = p.feet[1];
            assert!(hang > 99.5);
            for t in 0..20 {
                if t == 10 {
                    restore(&mut w, &mut p, &mut l, &mut a);
                    p.sneaking = true;
                }
                p.step(&mut w, Default::default(), false, 0.05);
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                assert_eq!(p.feet[1], hang);
                assert!(!p.grounded());
            }
            if exit == "broken" {
                for y in 97..=99 {
                    w.set(X, y, 0, Air);
                }
            }
            p.sneaking = false;
            let mut duration = 0;
            while !p.grounded() {
                let side = exit == "side" && duration < 5;
                let walk = if side {
                    [1., 0.].into()
                } else {
                    Default::default()
                };
                p.step(&mut w, walk, false, 0.05);
                l.tick_avatar(&mut w, &mut a, &mut p, side);
                assert!(p.feet[1] < hang);
                duration += 1;
                assert!(duration < 80);
            }
            assert_eq!(p.feet[1], 89.);
            assert_eq!(a.vitals.health, if exit == "release" { 16 } else { 13 });
            record(
                "slide_exit",
                format!("{rung:?}/{exit}"),
                json!({"catch":ticks,"held":20,"ticks":duration,"health":a.vitals.health}),
            );
        }
    }
}

#[test]
fn walking_off_snow_cannot_deliver_a_delayed_hit() {
    for reload in [false, true] {
        let (mut w, mut p, mut l, mut a) = rig(98.0625);
        p.yaw = 0.;
        for x in X..=X + 9 {
            w.set(x, Y - 1, 0, Stone);
            if x <= X + 1 {
                w.set(x, Y, 0, SnowLayer);
            }
        }
        for _ in 0..100 {
            p.step(&mut w, Default::default(), false, 0.05);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
        }
        assert_eq!(a.vitals.health, 13);
        if reload {
            restore(&mut w, &mut p, &mut l, &mut a);
        }
        for tick in 1..=30 {
            p.step(&mut w, [1., 0.].into(), false, 0.05);
            l.tick_avatar(&mut w, &mut a, &mut p, true);
            if tick == 8 {
                // Center beyond the edge, heel still on the layer.
                assert!(p.feet[0] > (X + 2) as f32);
                assert_eq!(p.feet[1], 88.0625);
                assert!(p.grounded());
            }
            assert_eq!(a.vitals.health, 13);
        }
        assert_eq!(p.feet[1], 88.);
        record(
            "touchdown_exit",
            format!("snow/{reload}"),
            json!({"walk":30,"health":a.vitals.health}),
        );
    }
}

#[test]
fn held_jump_cannot_erase_an_impact_between_actor_ticks() {
    for reload in [false, true] {
        let (mut w, mut p, mut l, mut a) = rig(99.);
        w.set(X, Y, 0, Stone);
        for step in 1..=120 {
            p.step(&mut w, Default::default(), step <= 57, 1. / 60.);
            if step == 55 {
                assert!(p.grounded());
                if reload {
                    restore(&mut w, &mut p, &mut l, &mut a);
                }
            }
            if step % 3 == 0 {
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                assert_eq!(a.vitals.health, if step < 57 { 20 } else { 13 });
                if step == 57 {
                    assert!(!p.grounded());
                    assert!(p.feet[1] > 89.);
                }
            }
        }
        assert!(p.grounded());
        record(
            "touchdown_exit",
            format!("jump/{reload}"),
            json!({"impact_step":55,"actor_tick":19,"health":a.vitals.health}),
        );
    }
}

#[test]
fn only_the_eye_under_the_stream_costs_air() {
    let (mut w, mut p, mut l, mut a) = rig(88.5);
    w.set(X, Y, 0, Slab);
    w.set(X, Y + 2, 0, WaterFlow7);
    let surface = w.water_surface([p.feet[0], 90., p.feet[2]]);
    assert!((90.01..90.12).contains(&surface));
    for (sneak, air) in [(false, 300), (true, 299), (false, 300)] {
        p.sneaking = sneak;
        p.step(&mut w, Default::default(), false, 0.05);
        assert_eq!(w.medium(p.eye().to_array()).is_water(), sneak);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(a.vitals.air, air);
    }
}

#[test]
fn old_json_without_motion_starts_a_fresh_descent() {
    let (mut w, _, mut l, a) = rig(88.);
    let mut p: Player =
        serde_json::from_value(json!({"feet":[15.5,98.,0.5],"yaw":0.,"pitch":0.,"slot":0}))
            .unwrap();
    let mut old = serde_json::to_value(a).unwrap();
    old.as_object_mut().unwrap().remove("last_height");
    let mut a: Explorer = serde_json::from_value(old).unwrap();
    for _ in 0..30 {
        p.step(&mut w, Default::default(), false, 0.05);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
    }
    assert_eq!(a.vitals.health, 13);
}

#[test]
fn hay_bales_reduce_landing_damage_in_all_axes_after_reload() {
    for steps in [1, 3] {
        for floor in [HayBlock, HayBlockX, HayBlockZ] {
            for (height, damage) in [(7., 0), (8., 1), (12., 1), (13., 2), (17., 2), (100., 19)] {
                let result = descend(floor, 89. + height, Air, "all", steps, true);
                assert_eq!(result.hp, 20 - damage, "{floor:?} {height} {steps}");
            }
        }
        let control = descend(DriedKelpBlock, 102., Air, "all", steps, false);
        assert_eq!(control.hp, 10);
    }
}

#[test]
fn hay_bale_touchdown_survives_a_save_and_jump_before_the_actor_tick() {
    let (mut w, mut p, mut life, mut actor) = rig(101.);
    w.set(X, Y, 0, HayBlockX);
    for _ in 0..60 {
        p.step(&mut w, Default::default(), false, 0.05);
        if p.grounded() {
            break;
        }
    }
    assert!(p.grounded());
    restore(&mut w, &mut p, &mut life, &mut actor);
    p.step(&mut w, Default::default(), true, 0.05);
    assert!(!p.grounded());
    life.tick_avatar(&mut w, &mut actor, &mut p, false);
    assert_eq!(actor.vitals.health, 19);
}

#[test]
fn trampling_a_wet_field_lifts_the_player_and_releases_one_harvest() {
    use crate::life::Body;
    let surface = Y as f32 + 15. / 16.;
    for (crop, item) in [(Wheat, 296), (Beetroots3, crate::orchard::BEETROOT)] {
        let (mut w, mut player, mut life, mut actor) = rig(surface + 4.);
        let soil = [X, Y, 0];
        w.set(X, Y, 0, Farmland);
        w.set(X, Y + 1, 0, crop);
        w.set(X + 1, Y, 0, Water);
        w.set(X + 1, Y + 1, 0, Glowstone);
        life.environment.plant_tick(&mut w, 0, 0, soil);
        for t in 1..=40 {
            player.step(&mut w, Default::default(), false, 0.05);
            life.tick_players(&mut w, [(&actor, &player)]);
            life.tick_avatar(&mut w, &mut actor, &mut player, false);
            if t == 3 {
                restore(&mut w, &mut player, &mut life, &mut actor);
            }
            if player.grounded() {
                break;
            }
        }
        assert_eq!(w.get(X, Y, 0), Dirt);
        assert_eq!(player.feet, [15.5, Y as f32 + 1., 0.5]);
        assert!(!player.obstructed_by_edit(&w));
        assert_eq!(actor.vitals.health, 19);
        restore(&mut w, &mut player, &mut life, &mut actor);
        for _ in 0..2 {
            life.tick_players(&mut w, [(&actor, &player)]);
            life.tick_avatar(&mut w, &mut actor, &mut player, false);
            assert_eq!(w.get(X, Y + 1, 0), Air);
            let produce: u8 = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == item => Some(s.count),
                    _ => None,
                })
                .sum();
            assert_eq!(produce, 1);
            assert_eq!(actor.vitals.health, 19);
        }
    }
}

#[test]
fn field_trampling_uses_fall_distance_once_per_landing() {
    let surface = Y as f32 + 15. / 16.;
    let (mut w, mut player, mut life, mut actor) = rig(surface);
    for (distance, expected) in [(0., 0..=0), (0.5, 0..=0), (1., 96..=160), (1.5, 256..=256)] {
        let mut trampled = 0;
        for attempt in 0..256 {
            actor.reset_fall();
            player.relocate([15.5, surface + distance, 0.5]);
            w.set(X, Y, 0, Farmland);
            for t in 1..=24 {
                player.step(&mut w, Default::default(), false, 0.05);
                life.time = attempt * 32 + t;
                life.tick_avatar(&mut w, &mut actor, &mut player, false);
                if player.grounded() {
                    break;
                }
            }
            assert!(player.grounded());
            let result = w.get(X, Y, 0);
            trampled += i32::from(result == Dirt);
            life.time += 1;
            life.tick_avatar(&mut w, &mut actor, &mut player, false);
            assert_eq!(w.get(X, Y, 0), result);
        }
        assert!(expected.contains(&trampled), "{distance} -> {trampled}");
    }
}

#[test]
fn held_jump_does_not_skip_trampling_between_actor_ticks() {
    let (mut w, mut p, mut life, mut actor) = rig(99.);
    w.set(X, Y, 0, Farmland);
    for step in 1..=60 {
        p.step(&mut w, Default::default(), true, 1. / 60.);
        if step % 3 == 0 {
            life.time += 1;
            life.tick_avatar(&mut w, &mut actor, &mut p, false);
        }
    }
    assert_eq!(w.get(X, Y, 0), Dirt);
    assert!(!p.grounded());
    assert!(p.feet[1] > Y as f32 + 1.);
    assert_eq!(actor.vitals.health, 13);
}

#[test]
fn trampling_cannot_bury_a_second_player() {
    let surface = Y as f32 + 15. / 16.;
    let (mut w, mut p, mut life, mut actor) = rig(surface + 2.);
    let mut other = Explorer::default();
    other.owner = actor.owner + 1;
    let mut nearby = p;
    nearby.relocate([15.5, surface, 0.5]);
    w.set(X, Y, 0, Farmland);
    w.set(X, Y + 1, 0, Wheat);
    for _ in 0..24 {
        p.step(&mut w, Default::default(), false, 0.05);
        life.tick_players(&mut w, [(&actor, &p), (&other, &nearby)]);
        life.tick_avatar(&mut w, &mut actor, &mut p, false);
        if p.grounded() {
            break;
        }
    }
    assert!(p.grounded());
    assert_eq!(w.get(X, Y, 0), Farmland);
    assert_eq!(w.get(X, Y + 1, 0), Wheat);
    assert!(!nearby.obstructed_by_edit(&w));
}

#[test]
fn creative_players_can_trample_only_on_foot() {
    let surface = Y as f32 + 15. / 16.;
    for flying in [false, true] {
        let (mut w, mut p, mut life, mut actor) = rig(surface + 4.);
        actor.mode = crate::progress::Mode::Creative;
        actor.flying = flying;
        w.set(X, Y, 0, Farmland);
        for _ in 0..24 {
            p.step(&mut w, Default::default(), false, 0.05);
            life.time += 1;
            life.tick_avatar(&mut w, &mut actor, &mut p, false);
            if p.grounded() {
                break;
            }
        }
        assert!(p.grounded());
        assert_eq!(w.get(X, Y, 0), if flying { Farmland } else { Dirt });
        assert_eq!(actor.vitals.health, 20);
    }
}

#[test]
fn jumping_from_a_row_can_trample_it_on_landing() {
    let surface = Y as f32 + 15. / 16.;
    let (mut w, mut p, mut life, mut actor) = rig(surface);
    w.set(X, Y, 0, Farmland);
    p.step(&mut w, Default::default(), false, 0.05);
    life.tick_avatar(&mut w, &mut actor, &mut p, false);
    assert!(p.grounded());
    assert_eq!(w.get(X, Y, 0), Farmland);
    for _ in 0..24 {
        for step in 0..30 {
            p.step(&mut w, Default::default(), step == 0, 0.05);
            life.time += 1;
            life.tick_avatar(&mut w, &mut actor, &mut p, false);
            if p.grounded() {
                assert_ne!(step, 0);
                break;
            }
            assert_eq!(w.get(X, Y, 0), Farmland);
        }
        assert!(p.grounded());
        if w.get(X, Y, 0) == Dirt {
            break;
        }
    }
    assert_eq!(w.get(X, Y, 0), Dirt);
    assert_eq!(actor.vitals.health, 20);
}

#[derive(Clone, Copy)]
enum Arrival {
    Respawn,
    Ejection,
    Fruit,
}

#[test]
fn trampling_checks_the_other_players_new_landing_in_either_turn_order() {
    check_arrival(Arrival::Fruit);
}

#[test]
fn trampling_checks_a_respawn_beside_a_bed_in_either_turn_order() {
    check_arrival(Arrival::Respawn);
}

#[test]
fn trampling_checks_an_ejected_passenger_in_either_turn_order() {
    check_arrival(Arrival::Ejection);
}

fn check_arrival(arrival: Arrival) {
    use crate::{
        Stack,
        life::{Aim, Command},
    };
    for arrive_first in [true, false] {
        let mut w = World::with_generator(23, Generator::Void);
        let mut life = Life::default();
        let mut visitor = Explorer::default();
        let mut jumper = Explorer::default();
        visitor.owner = 42;
        jumper.owner = 43;
        w.set(100, 114, 100, Stone);
        w.set(108, 114, 94, Farmland);
        let mut a = Player::new(23);
        a.relocate([100.5, 115., 100.5]);
        let mut b = Player::new(23);
        b.relocate([108.5, 116.9375, 94.5]);
        let action = match arrival {
            Arrival::Respawn => {
                w.set(107, 114, 94, Stone);
                w.set(107, 115, 94, Bed);
                visitor.bed = Some([107, 115, 94]);
                visitor.vitals.health = 0;
                Some(Command::Respawn)
            }
            Arrival::Ejection => {
                // A vanished cart leaves the seated rider under a low roof.
                a.relocate([107.5, 115.5, 94.5]);
                w.set(107, 117, 94, Stone);
                visitor.mount = Some(crate::life::Ride::Craft(1));
                None
            }
            Arrival::Fruit => {
                visitor.pack.items.belt[0] = Some(Stack::one(650));
                Some(Command::EndMeal)
            }
        };
        let aim = Aim {
            feet: a.feet,
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        if matches!(arrival, Arrival::Fruit) {
            life.act(&mut w, &mut visitor, aim, false, Some(Command::Eat));
        }
        for _ in 0..30 {
            b.step(&mut w, Default::default(), false, 0.05);
            if b.grounded() {
                break;
            }
        }
        assert!(b.grounded());
        life.time = 31;
        life.tick_players(&mut w, [(&visitor, &a), (&jumper, &b)]);
        if !arrive_first {
            life.tick_avatar(&mut w, &mut jumper, &mut b, false);
        }
        life.tick_avatar(&mut w, &mut visitor, &mut a, false);
        if let Some(cmd) = action {
            let outcome = life.act_from(&mut w, &mut visitor, aim, false, Some(cmd), Some(&a));
            a.relocate(outcome.teleport.unwrap());
        }
        assert_eq!([a.feet[0], a.feet[2]], [108.5, 94.5]);
        if arrive_first {
            life.tick_avatar(&mut w, &mut jumper, &mut b, false);
        }
        assert!(!a.obstructed_by_edit(&w), "{:?}", a.feet);
        assert!(!b.obstructed_by_edit(&w));
        assert_eq!(
            w.get(108, 114, 94),
            if arrive_first { Farmland } else { Dirt }
        );
    }
}
