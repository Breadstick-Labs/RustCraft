//! Test support through Use, not just the material's collision flags.
use super::*;
use Block::*;

const SLOT: Cell = [16, 116, 0];
const FLOOR: Cell = [16, 115, 0];
const BACK: Cell = [15, 116, 0];

fn set(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}

fn count(l: &Life, item: u16) -> u8 {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == item => Some(s.count),
            _ => None,
        })
        .sum()
}

#[test]
fn floor_fixtures_check_the_destination_when_aiming_at_a_solid_wall() {
    let mut w = World::new(7);
    set(&mut w, BACK, Stone);
    // Full faces support everything, rims support tracks and timers,
    // and a central post can hold a pressure plate.
    for (base, full, rim, post) in [
        (Stone, true, true, true),
        (DoubleSlab, true, true, true),
        (DoubleEndStoneBrickSlab, true, true, true),
        (UpperSlab, true, true, true),
        (WetUpperSpruceSlab, true, true, true),
        (Glass, true, true, true),
        (Glowstone, true, true, true),
        (Ice, true, true, true),
        (SoulSand, true, true, true),
        (PistonHead, true, true, true),
        (PistonHeadUp, true, true, true),
        (Leaves, false, false, false),
        (PlacedBirchLeaves, false, false, false),
        (Slab, false, false, false),
        (WetBirchSlab, false, false, false),
        (WoodStairs, false, false, false),
        (Cactus, false, false, false),
        (LilyPad, false, false, false),
        (Farmland, false, false, false),
        (PistonHeadEast, false, false, false),
        (PistonHeadDown, false, false, false),
        (Cauldron, false, true, false),
        (CauldronOne, false, true, false),
        (CauldronTwo, false, true, false),
        (CauldronFull, false, true, false),
        (IronBars, false, false, true),
        (GlassPane, false, false, true),
        (Fence, false, false, true),
        (NetherFence, false, false, true),
        (FenceGate, false, false, true),
    ] {
        set(&mut w, FLOOR, base);
        for (id, expected) in [
            (27, rim),
            (28, rim),
            (66, rim),
            (356, rim),
            (70, rim || post),
            (72, rim || post),
            (331, full),
            (324, full),
            (330, full),
        ] {
            let mut l = Life::default();
            set(&mut w, SLOT, Air);
            set(&mut w, [16, 117, 0], Air);
            let left = put(&mut l, &mut w, id, BACK, SLOT);
            let placed = read(&mut w, SLOT) != Air;
            assert_eq!(placed, expected, "{id} on {base:?}");
            assert_eq!(left, (!expected).then(|| Stack::one(id)));
            assert_eq!(
                w.get(16, 117, 0).is_upper_door(),
                expected && matches!(id, 324 | 330)
            );
            record(
                "floor_mount",
                format!("{base:?}/{id}"),
                json!({"placed":placed}),
            );
        }
    }
}

#[test]
fn sea_lanterns_support_torches_on_top_and_sides() {
    let mut w = World::new(7);
    for (face, normal) in SIDES.into_iter().chain([("up", [0, 1, 0]), ("down", DOWN)]) {
        let anchor = std::array::from_fn(|i| SLOT[i] - normal[i]);
        set(&mut w, anchor, SeaLantern);
        for id in [50, 76, 223] {
            set(&mut w, SLOT, Air);
            let left = put(&mut Life::default(), &mut w, id, anchor, SLOT);
            assert_eq!(left, (face == "down").then(|| Stack::one(id)));
            assert_eq!(read(&mut w, SLOT) != Air, face != "down", "{id} {face}");
        }
        set(&mut w, anchor, Air);
    }
}

#[test]
fn wall_controls_require_the_actual_face_and_do_not_float_under_a_ceiling() {
    let mut w = World::new(7);
    for (base, surfaces) in [
        (Stone, "ewnsud"),
        (Glass, "ewnsud"),
        (SoulSand, "ewnsud"),
        (Leaves, ""),
        (GlassPane, "u"),
        (Fence, "u"),
        (IronBars, "u"),
        (Cauldron, ""),
        (Cactus, ""),
        (Slab, "d"),
        (WetBirchSlab, "d"),
        (UpperSlab, "u"),
        (WetUpperSpruceSlab, "u"),
        (DoubleSlab, "ewnsud"),
        (DoubleEndStoneBrickSlab, "ewnsud"),
        (WoodStairsNorth, "nd"),
        (WoodStairsEast, "ed"),
        (WoodStairsWest, "wd"),
        (WoodStairs, "sd"),
        (PistonHeadEast, "e"),
        (PistonHeadUp, "u"),
        (PistonHeadDown, "d"),
    ] {
        for (face, normal) in SIDES.into_iter().chain([("up", [0, 1, 0]), ("down", DOWN)]) {
            let anchor = std::array::from_fn(|i| SLOT[i] - normal[i]);
            set(&mut w, anchor, base);
            for id in [50, 65, 69, 76, 77] {
                set(&mut w, SLOT, Air);
                let mut l = Life::default();
                let surface = surfaces.contains(face.chars().next().unwrap());
                let expected = surface
                    && match id {
                        50 | 76 => face != "down",
                        65 => normal[1] == 0,
                        _ if matches!(base, GlassPane | IronBars | Fence) => false,
                        69 if face == "down" => !matches!(
                            base,
                            Slab | WetBirchSlab
                                | WoodStairs
                                | WoodStairsNorth
                                | WoodStairsEast
                                | WoodStairsWest
                        ),
                        _ => true,
                    };
                let left = put(&mut l, &mut w, id, anchor, SLOT);
                let placed = read(&mut w, SLOT) != Air;
                assert_eq!(placed, expected, "{id} at {base:?} {face}");
                assert_eq!(left, (!expected).then(|| Stack::one(id)));
                record(
                    "face_mount",
                    format!("{base:?}/{face}/{id}"),
                    json!({"placed":placed}),
                );
            }
            set(&mut w, anchor, Air);
        }
    }
}

#[test]
fn wall_torches_find_the_floor_and_remember_the_real_anchor() {
    for item in [50, 76] {
        let mut w = World::new(7);
        let mut l = Life::default();
        set(&mut w, BACK, Fence);
        set(&mut w, FLOOR, Stone);
        assert_eq!(put(&mut l, &mut w, item, BACK, SLOT), None);
        assert!(l.change(&mut w, BACK, Air));
        for _ in 0..3 {
            l.tick(&mut w, &[[18.5, 116., 0.5]]);
        }
        let retained = read(&mut w, SLOT).launch_id() == item;
        let first_drops = count(&l, item);
        assert!(retained);
        assert_eq!(first_drops, 0);
        assert!(l.change(&mut w, FLOOR, Air));
        for _ in 0..3 {
            l.tick(&mut w, &[[18.5, 116., 0.5]]);
        }
        assert_eq!(read(&mut w, SLOT), Air);
        let total = count(&l, item);
        assert_eq!(total, 1);
        record(
            "mount_loss",
            format!("fallback/{item}"),
            json!({"retained":retained,"first_drops":first_drops,"total_drops":total}),
        );
    }
}

#[test]
fn a_narrower_mount_releases_one_pickup_across_reload() {
    for (side, items) in [
        (true, &[50, 65, 69, 76, 77][..]),
        (
            false,
            &[50, 69, 76, 77, 27, 28, 66, 356, 70, 72, 331, 324, 330][..],
        ),
    ] {
        for &item in items {
            let mut w = World::new(7);
            let mut l = Life::default();
            let anchor = if side { BACK } else { FLOOR };
            set(&mut w, anchor, Stone);
            assert_eq!(put(&mut l, &mut w, item, anchor, SLOT), None);
            if matches!(item, 69 | 77) {
                assert!(l.machines.interact(&mut w, SLOT, 0));
            }
            assert!(l.change(&mut w, anchor, GlassPane));
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            for _ in 0..8 {
                l.tick(&mut w, &[[18.5, 116., 0.5]]);
            }
            let kept = !side && matches!(item, 50 | 76 | 70 | 72);
            let retained = read(&mut w, SLOT) != Air;
            let first_drops = count(&l, item);
            assert_eq!(retained, kept, "side {side} item {item}");
            assert_eq!(first_drops, u8::from(!kept));
            assert_eq!(w.get(16, 117, 0), Air);
            assert!(l.change(&mut w, anchor, Air));
            for _ in 0..8 {
                l.tick(&mut w, &[[18.5, 116., 0.5]]);
            }
            assert_eq!(read(&mut w, SLOT), Air);
            let total = count(&l, item);
            assert_eq!(total, 1);
            let kind = if side { "wall" } else { "floor" };
            record(
                "mount_loss",
                format!("{kind}/{item}"),
                json!({"retained":retained,"first_drops":first_drops,"total_drops":total}),
            );
        }
    }
}
