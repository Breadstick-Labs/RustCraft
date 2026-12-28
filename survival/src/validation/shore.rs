//! Use the same five-unit pick ray, body check and commands as the host.
use super::record;
use crate::{
    Stack,
    life::{Aim, Body, Command, Explorer, Life, Outcome, Ride},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, player::Player, vehicles::VehicleKind};
use serde_json::json;

mod sailing;

fn use_item(
    w: &mut World,
    l: &mut Life,
    a: &mut Explorer,
    p: &Player,
    c: Option<Command>,
) -> Outcome {
    let t = placement::target(w, &a.aiming_player(p), a.pack.items.belt[p.slot]);
    l.act_from(
        w,
        a,
        Aim {
            feet: p.feet,
            direction: p.forward().into(),
            slot: p.slot,
            hit: t.map(|h| h.hit),
            can_place: t.is_some_and(|h| h.clear_of(p)),
        },
        false,
        c,
        Some(p),
    )
}

fn count(a: &Explorer, id: u16) -> usize {
    let items = &a.pack.items;
    items
        .belt
        .iter()
        .chain(&items.bag)
        .flatten()
        .filter(|s| s.id == id && s.meta == 0)
        .map(|s| usize::from(s.count))
        .sum()
}

fn loose(l: &Life, id: u16) -> usize {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == id && s.meta == 0 => Some(usize::from(s.count)),
            _ => None,
        })
        .sum()
}

fn pool(w: &mut World, block: Block, depth: i32) {
    for x in 1..=7 {
        for z in -3..=8 {
            for y in 92..=105 {
                let b = if y > 99 {
                    Block::Air
                } else if z >= 6 || y <= 99 - depth {
                    Block::Stone
                } else {
                    block
                };
                w.set(x, y, z, b);
            }
        }
    }
}

fn camera(w: &mut World, pose: &str) -> Player {
    let mut p = Player::new(w.seed());
    p.yaw = 0.;
    if pose == "bank" {
        p.relocate([4.5, 100., 6.5]);
        p.pitch = -1.72f32.atan2(2.);
        p.step(w, Default::default(), false, 0.05);
        assert!(p.grounded());
    } else {
        p.relocate([4.5, if pose == "low" { 100.1 } else { 101. }, 4.5]);
        p.pitch = -std::f32::consts::FRAC_PI_2;
    }
    p
}

#[test]
fn visible_water_controls_the_click_independently_of_depth() {
    use Block::*;
    let mut w = World::new(41);
    for mode in [Mode::Survival, Mode::Creative] {
        for pose in ["bank", "low", "high"] {
            for block in [
                Water,
                FlowingWater,
                WaterFlow7,
                FallingWater,
                Ice,
                PackedIce,
                BlueIce,
                Lava,
                Air,
            ] {
                for depth in 1..=6 {
                    for id in [111, 333, 325, 374, 1] {
                        pool(&mut w, block, depth);
                        let p = camera(&mut w, pose);
                        let mut l = Life::default();
                        let mut a = Explorer::default();
                        a.mode = mode;
                        let held = Some(Stack::one(id));
                        a.pack.items.belt[0] = held;
                        let hit = placement::target(&mut w, &p, held).map(|t| t.hit.0);
                        let edge = if pose == "bank" && block == WaterFlow7 {
                            3
                        } else {
                            4
                        };
                        let surface = [4, 99, edge];
                        if id != 1 && block != Air {
                            assert_eq!(hit, Some(surface));
                        }
                        let out = use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
                        let boat = l.fleet.views().next().map(|v| v.at);
                        let free = mode == Mode::Creative;
                        let now = a.pack.items.belt[0];
                        match id {
                            333 => {
                                let clear = pose != "low" || block == WaterFlow7;
                                let launched = (block.is_water()
                                    || matches!(block, PackedIce | BlueIce))
                                    && clear;
                                assert_eq!(boat.is_some(), launched);
                                assert_eq!(now, (free || !launched).then_some(Stack::one(333)));
                                if let Some(at) = boat {
                                    assert_eq!(at[0], 4.5);
                                    assert_eq!(at[2], edge as f32 + 0.5);
                                    if block.is_water() {
                                        assert!((99. ..100.).contains(&at[1]));
                                        assert!(
                                            (w.water_surface(at) - at[1] - 0.04).abs() < 0.0001
                                        );
                                    } else {
                                        assert_eq!(at[1], 100.);
                                    }
                                }
                                assert_eq!(out.changed, None);
                            }
                            111 => {
                                let placed = matches!(block, Water | Ice) && pose != "low";
                                assert_eq!(out.changed, placed.then_some([4, 100, 4]));
                                assert_eq!(w.get(4, 100, 4), if placed { LilyPad } else { Air });
                                assert_eq!(now, (free || !placed).then_some(Stack::one(111)));
                            }
                            325 => {
                                let filled = matches!(block, Water | Lava);
                                let result = if free || !filled {
                                    325
                                } else if block == Water {
                                    326
                                } else {
                                    327
                                };
                                assert_eq!(now, Some(Stack::one(result)));
                                assert_eq!(out.changed, filled.then_some(surface));
                            }
                            374 => {
                                let filled = block == Water;
                                assert_eq!(count(&a, 373), usize::from(filled));
                                assert_eq!(
                                    now,
                                    Some(Stack::one(if filled && !free { 373 } else { 374 }))
                                );
                                assert_eq!(out.changed, None);
                            }
                            _ => {
                                assert!(boat.is_none());
                                if let Some([x, y, z]) = out.changed {
                                    assert_eq!(w.get(x, y, z), Stone);
                                }
                                assert_eq!(
                                    now,
                                    (free || out.changed.is_none()).then_some(Stack::one(1))
                                );
                            }
                        }
                        if !matches!(id, 1 | 325) {
                            assert_eq!(w.get(4, 99, 4), block);
                        }
                        record(
                            "shore_ray",
                            format!("{mode:?}/{pose}/{block:?}/{depth}/{id}"),
                            json!({
                                "hit":hit,"edit":out.changed,"held":now.map_or(0,|s|s.id),
                                "boat":boat,"water_bottles":count(&a,373),"support":w.get(4,99,4).launch_id(),
                            }),
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn only_an_empty_bucket_can_reach_a_source_below_a_current() {
    let mut w = World::new(23);
    for flow in 1..=8 {
        pool(&mut w, Block::Water, 3);
        w.set(4, 99, 4, Block::water(flow));
        let p = camera(&mut w, "high");
        for id in [111, 374] {
            let mut l = Life::default();
            let mut a = Explorer::default();
            a.pack.items.belt[0] = Some(Stack::one(id));
            let result = use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
            assert!(result.changed.is_none());
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(id)));
            assert_eq!(count(&a, 373), 0);
            assert_eq!(w.get(4, 99, 4), Block::water(flow));
            assert_eq!(w.get(4, 98, 4), Block::Water);
        }
        // Java 26.4, X2. The empty bucket draws from the source on
        // the ray. The glass and lily pad still inspect the current.
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(325));
        let result = use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
        assert_eq!(result.changed, Some([4, 98, 4]));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
        assert_eq!(w.get(4, 99, 4), Block::water(flow));
        assert_eq!(w.get(4, 98, 4), Block::Air);
        assert_eq!(w.get(4, 97, 4), Block::Water);
    }
}

#[test]
fn filling_one_or_many_bottles_preserves_exact_counts_in_a_full_pack() {
    let mut w = World::new(5);
    pool(&mut w, Block::Water, 1);
    let mut p = camera(&mut w, "bank");
    p.slot = 5;
    for mode in [Mode::Survival, Mode::Creative] {
        for full in [false, true] {
            for glass in [1, 2, 64] {
                let mut l = Life::default();
                let mut a = Explorer::default();
                a.mode = mode;
                if full {
                    a.pack.items.belt.fill(Some(Stack::one(1)));
                    a.pack.items.bag.fill(Some(Stack::one(1)));
                }
                a.pack.items.belt[p.slot] = Some(Stack {
                    count: glass,
                    ..Stack::one(374)
                });
                for c in [Command::Use, Command::RepeatUse] {
                    use_item(&mut w, &mut l, &mut a, &p, Some(c));
                }
                if mode == Mode::Creative {
                    use_item(&mut w, &mut l, &mut a, &p, Some(Command::Use));
                    assert_eq!(count(&a, 374), usize::from(glass));
                    assert_eq!(count(&a, 373), usize::from(!full));
                    assert_eq!(loose(&l, 373), 0);
                } else {
                    assert_eq!(count(&a, 374), usize::from(glass - 1));
                    assert_eq!(count(&a, 373) + loose(&l, 373), 1);
                    assert_eq!(loose(&l, 373), usize::from(glass > 1 && full));
                    if glass == 1 {
                        assert_eq!(a.pack.items.belt[p.slot], Some(Stack::one(373)));
                    }
                }
                assert_eq!(w.get(4, 99, 4), Block::Water);
            }
        }
    }
}
