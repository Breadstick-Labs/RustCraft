use super::*;
use crate::{Block::*, shape};

#[test]
fn every_connection_and_cover_obeys_post_and_height_rules() {
    for arms in 0..16 {
        for through in 0..16 {
            for middle in [false, true] {
                for force in [false, true] {
                    let form = Cover {
                        through,
                        middle,
                        force,
                    }
                    .below(arms);
                    let opposite = (arms & through & 3) == 3 || (arms & through & 12) == 12;
                    let post = force || ![3, 12, 15].contains(&arms) || middle && !opposite;
                    assert_eq!(form.post, post);
                    for collision in [false, true] {
                        let s = form.geometry(collision);
                        assert_eq!(s.parts().len(), 1 + arms.count_ones() as usize);
                        assert_eq!(s.parts()[0].min[0], if post { 4 } else { 5 });
                        for (i, b) in s.parts().iter().enumerate() {
                            assert_eq!(b.min[1], 0);
                            if collision {
                                assert_eq!(b.max[1], 24);
                            } else {
                                assert!(matches!(b.max[1], 14 | 16));
                            }
                            for prev in &s.parts()[..i] {
                                assert!((0..3).any(|axis| b.max[axis] <= prev.min[axis]
                                    || b.min[axis] >= prev.max[axis]));
                            }
                        }
                        for i in 0..4 {
                            let d = if i < 2 { 0 } else { 2 };
                            let arm = s.parts().iter().find(|b| {
                                if i % 2 == 0 {
                                    b.min[d] == 0
                                } else {
                                    b.max[d] == 16
                                }
                            });
                            assert_eq!(arm.is_some(), arms & (1 << i) != 0);
                            if let Some(side) = arm {
                                assert_eq!(
                                    side.max[1],
                                    if collision {
                                        24
                                    } else if through & (1 << i) != 0 {
                                        16
                                    } else {
                                        14
                                    }
                                );
                                assert_eq!((side.min[2 - d], side.max[2 - d]), (5, 11));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn wall_axes_join_bars_and_glass_reciprocally_and_lower_spanning_gates() {
    for side in 0..4 {
        for b in [
            BrickWall,
            WetMossyStoneBrickWall,
            Stone,
            IronBars,
            GlassPane,
            WhiteStainedGlassPane,
            WhiteStainedGlassPaneWaterlogged,
            Fence,
            NetherFence,
            FenceGate,
            CrossGate,
            OpenGate,
            OpenCrossGate,
        ] {
            let mut around = [Air; 4];
            around[side] = b;
            let joined = match b.launch_id() {
                85 | 113 => false,
                107 => b.rotation() == side / 2,
                _ => true,
            };
            let arms = links(around, |_| [Air; 4]);
            assert_eq!(arms, if joined { 1 << side } else { 0 }, "{b:?} {side}");
            let mut back = [Air; 4];
            back[side ^ 1] = WetBrickWall;
            let other = shape::at(b, back, false);
            match b.launch_id() {
                85 | 113 => assert_eq!(other.parts().len(), 1),
                101 | 102 | 150 | 160 => assert_eq!(other.parts().len(), 2),
                107 => {
                    assert_eq!(other.bounds().unwrap().max[1], if joined { 13 } else { 16 });
                    assert_eq!(
                        shape::at(b, back, true).parts().is_empty(),
                        b.is_open_gate()
                    );
                }
                _ => {}
            }
        }
    }
}

#[test]
fn top_change_reaches_the_foot_of_a_full_height_wall_run_without_recursion() {
    for cover in [
        Air,
        Stone,
        BrickWall,
        StonePlate,
        Torch,
        CopperTorch,
        CopperWallTorchNorth,
        Slab,
        UpperSlab,
    ] {
        let read = |[x, y, z]: [i32; 3]| {
            assert!((crate::Generator::Tall.min_y()..crate::Generator::Tall.max_y()).contains(&y));
            if y == crate::Generator::Tall.max_y() - 1 {
                return if x == 0 { cover } else { Air };
            }
            if z == 0 {
                if x == 0 {
                    WetBrickWall
                } else {
                    CobblestoneWall
                }
            } else {
                Air
            }
        };
        let mut descending = Vec::new();
        let base = wall_stack([0, crate::Generator::Tall.min_y(), 0], read, |p, s| {
            descending.push((p, s))
        });
        assert_eq!(base.arms, 3);
        assert_eq!(base.high, 3);
        assert_eq!(
            base.post,
            matches!(cover, StonePlate | Torch | CopperTorch | BrickWall)
        );
        for (p, form) in descending {
            let expected = shape::resolve(read(p), p, false, read);
            assert_eq!(form.geometry(false).parts(), expected.parts());
            if p[1] == crate::Generator::Tall.max_y() - 2 {
                assert_eq!(form.high, if matches!(cover, Stone | Slab) { 3 } else { 0 });
            }
        }
    }
}

#[test]
fn every_pressure_plate_keeps_a_post_under_its_base() {
    for &plate in Block::ALL {
        if plate.plate_signal().is_none() {
            continue;
        }
        let cover = Cover::from_bottom(plate, at(plate, [Air; 4], true));
        for arms in [3, 12, 15] {
            let top = cover.below(arms);
            assert_eq!(top.high, 0, "{plate:?}");
            assert_eq!(
                top.geometry(false).bounds().unwrap().max[1],
                16,
                "{plate:?}"
            );
            assert!(top.cover().below(arms).post, "{plate:?}");
        }
    }
}

#[test]
fn stairs_need_a_full_face_and_can_cover_a_single_strip() {
    let stairs = Block::StoneStairs.stair().unwrap();
    for d in 0..4 {
        for upper in [false, true] {
            let b = stairs.block(d, upper, true);
            let sides = links([b; 4], |_| [Air; 4]);
            assert_eq!(sides.count_ones(), 1);
            for (i, side) in SIDES.into_iter().enumerate() {
                assert_eq!(sides & (1 << i) != 0, shape::full_face(b, side));
            }
            let roof = Cover::from_bottom(b, shape::at(b, [Air; 4], true));
            assert_eq!(roof.through, if upper { 0 } else { 15 });
        }
    }
    let mut s = Shape::empty();
    s.add([0, 0, 7], [8, 2, 9]);
    s.add([8, 0, 7], [9, 2, 9]);
    let c = Cover::from_bottom(Stone, s);
    assert_eq!(c.through, 1);
    assert!(c.middle);
    assert!(c.below(3).post);
}

#[test]
fn fluid_fills_the_exact_complement_including_caps_over_low_arms() {
    for arms in 0..16 {
        for through in 0..16 {
            for force in [false, true] {
                let form = Cover {
                    through,
                    middle: true,
                    force,
                }
                .below(arms);
                let mut cells = [0u8; 4096];
                for part in form
                    .geometry(false)
                    .parts()
                    .iter()
                    .copied()
                    .chain(form.water())
                {
                    for y in part.min[1]..part.max[1] {
                        for z in part.min[2]..part.max[2] {
                            for x in part.min[0]..part.max[0] {
                                cells[usize::from(x)
                                    + 16 * usize::from(z)
                                    + 256 * usize::from(y)] += 1;
                            }
                        }
                    }
                }
                assert!(cells.iter().all(|&n| n == 1), "{form:?}");
            }
        }
    }
}

#[test]
fn projected_growth_includes_only_the_space_added_to_neighboring_runs() {
    use super::WallGrowth;
    let at = [0, 5, 0];
    for (side, [x, _, z]) in SIDES.into_iter().enumerate() {
        for mask in 0..16 {
            for next in [
                WetBrickWall,
                Stone,
                IronBars,
                BlueStainedGlassPane,
                StonePlate,
            ] {
                let read = |q @ [u, y, v]: [i32; 3]| {
                    if q == at {
                        return Air;
                    }
                    if (1..=5).contains(&y) {
                        if [u, v] == [x, z] {
                            return CobblestoneWall;
                        }
                        for (bit, [dx, _, dz]) in SIDES.into_iter().enumerate() {
                            if [x + dx, z + dz] == [u, v] && mask & (1 << bit) != 0 {
                                return Stone;
                            }
                        }
                    }
                    Air
                };
                let growth = WallGrowth::project(at, next, read);
                for y in 1..=5 {
                    let p = [x, y, z];
                    let before = shape::resolve(read(p), p, true, read);
                    let after =
                        shape::resolve(read(p), p, true, |q| if q == at { next } else { read(q) });
                    for a in 0..16 {
                        for b in 0..16 {
                            let occupied = |s: &Shape| {
                                s.parts().iter().any(|r| {
                                    (r.min[0]..r.max[0]).contains(&a)
                                        && (r.min[2]..r.max[2]).contains(&b)
                                })
                            };
                            if occupied(&before) {
                                continue;
                            }
                            let blocked = growth.blocked(at, |q, s| q == p && occupied(s));
                            assert_eq!(
                                blocked,
                                occupied(&after),
                                "{next:?} side {side}, mask {mask}, cell {p:?}, {a}:{b}"
                            );
                        }
                    }
                }
            }
        }
    }
}
