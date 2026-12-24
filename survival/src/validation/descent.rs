//! Timed controller and actor checks in a static shaft. Leave terrain
//! updates off so water, loose snow and the control rungs stay in place.
mod mattress;
use super::record;
use crate::life::{Explorer, Life};
use rustcraft_voxel::{Block, Block::*, Generator, World, player::Player};
use serde_json::json;

const X: i32 = 15;
const Y: i32 = 88;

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
    for t in 1..=800 {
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
                // Water ends below farmland. The adjacent lava occupies a full cell.
                "edge" if height < 15 => (20, 0, 300),
                "lava" if height < 16 => (16, 300, 300),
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
