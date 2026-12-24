use super::*;
use crate::{CraftGrid, Inventory, creative, item, mining::harvest_state, placement};
use rustcraft_voxel::{Block::*, lighting, shape};

const SITE: Cell = [15, 116, 1];
const FLOOR: Cell = [0, -1, 0];
const CEILING: Cell = [0, 1, 0];
const NEAR: [Point; 1] = [[14.5, 116., 1.5]];

fn put(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}

fn place(w: &mut World, b: Block, offset: Cell, y: f32) -> Option<Block> {
    placement::prepare(w, b, (add(SITE, offset), SITE), [0., 0., 1.], [0.5, y, 0.5])
        .map(|pair| pair.0)
}

#[test]
fn portable_stacks_cover_all_poses_without_aliasing_jack_o_lantern_or_a_wall_item() {
    assert_eq!(JackOLantern.lantern_hanging(), None);
    assert_eq!(SeaLantern.lantern_hanging(), None);
    assert_eq!(LightningRod.end_rod_facing(), None);
    assert!(creative::search("soul_wall_torch").next().is_none());
    for (b, key, poses, light) in [
        (Lantern, "lantern", 4, 15),
        (SoulLantern, "soul_lantern", 4, 10),
        (CopperLantern, "copper_lantern", 4, 15),
        (ExposedCopperLantern, "exposed_copper_lantern", 4, 15),
        (WeatheredCopperLantern, "weathered_copper_lantern", 4, 15),
        (OxidizedCopperLantern, "oxidized_copper_lantern", 4, 15),
        (WaxedCopperLantern, "waxed_copper_lantern", 4, 15),
        (
            WaxedExposedCopperLantern,
            "waxed_exposed_copper_lantern",
            4,
            15,
        ),
        (
            WaxedWeatheredCopperLantern,
            "waxed_weathered_copper_lantern",
            4,
            15,
        ),
        (
            WaxedOxidizedCopperLantern,
            "waxed_oxidized_copper_lantern",
            4,
            15,
        ),
        (SoulTorch, "soul_torch", 5, 10),
        (EndRod, "end_rod", 6, 14),
    ] {
        let id = b.launch_id();
        let stack = Stack::one(id);
        let def = item(id).unwrap();
        assert_eq!((def.block_key, def.item_key), (Some(key), Some(key)));
        let mut slots =
            creative::search(key).filter(|(i, _, _)| creative::key(*i as usize) == Some(key));
        let (slot, full, _) = slots.next().unwrap();
        assert!(slots.next().is_none());
        assert_eq!(full, Stack { count: 64, ..stack });
        assert_eq!(creative::stack(slot as usize), Some(full));
        assert_eq!(placement::block(stack), Some(b));
        assert_eq!(placement::block(Stack { meta: 1, ..stack }), None);
        let forms = Block::ALL.iter().copied().filter(|p| p.launch_id() == id);
        assert_eq!(forms.clone().count(), poses);
        for p in forms {
            assert_eq!(placement::pick(p), Some(stack));
            let hand = harvest_state(p, 0, false, true).unwrap();
            let pick = harvest_state(p, 270, false, true).unwrap();
            assert_eq!(hand.drop, Some(stack));
            assert_eq!(pick.drop, Some(stack));
            assert_eq!(
                (hand.ticks, pick.ticks),
                if b.lantern_hanging().is_some() {
                    (105, 53)
                } else {
                    (1, 1)
                },
                "{p:?}"
            );
            assert_eq!(p.emission(), light);
            assert_eq!(lighting::opacity(p), if p.is_waterlogged() { 3 } else { 0 });
            let collision = shape::at(p, [Air; 4], true);
            assert_eq!(collision.parts().is_empty(), b == SoulTorch);
            assert!(!collision.full());
        }
    }
}

#[test]
fn lanterns_respond_to_the_hit_half_and_retain_only_source_water() {
    let mut w = World::new(180);
    let side = [1, 0, 0];
    put(&mut w, add(SITE, side), Stone);
    for b in [Lantern, SoulLantern]
        .into_iter()
        .chain((4179..=4186).map(|id| Block::from_launch_id(id).unwrap()))
    {
        put(&mut w, SITE, Air);
        put(&mut w, add(SITE, FLOOR), Air);
        put(&mut w, add(SITE, CEILING), Air);
        assert_eq!(place(&mut w, b, side, 0.25), None);
        assert_eq!(b.attached(side), None);
        put(&mut w, add(SITE, FLOOR), Slab);
        put(&mut w, add(SITE, CEILING), IronChainX);
        assert_eq!(place(&mut w, b, side, 0.75), None);
        put(&mut w, add(SITE, CEILING), IronChain);
        let hanging = b.attached(CEILING).unwrap();
        assert_eq!(place(&mut w, b, side, 0.25), Some(hanging));
        put(&mut w, add(SITE, FLOOR), Fence);
        for (anchor, y, expected) in [(FLOOR, 0.25, b), (CEILING, 0.75, hanging)] {
            for medium in [Air, Water, FlowingWater] {
                put(&mut w, SITE, medium);
                let placed = place(&mut w, b, side, y).unwrap();
                assert_eq!(placed, place(&mut w, b, anchor, y).unwrap());
                assert_eq!(placed.lantern_hanging(), Some(anchor == CEILING));
                assert_eq!(placed.support(), Some(anchor));
                assert_eq!(placed.is_waterlogged(), medium == Water);
                assert_eq!(placed.with_waterlogged(false), expected);
                let base = u8::from(anchor == CEILING);
                let hull = shape::at(placed, [Air; 4], true).bounds().unwrap();
                assert_eq!((hull.min, hull.max), ([5, base, 5], [11, base + 9, 11]));
            }
        }
    }
}

#[test]
fn every_mounted_light_loses_exactly_one_stack_and_keeps_its_source() {
    let mut w = World::new(58);
    for &b in Block::ALL
        .iter()
        .filter(|p| matches!(p.launch_id(), 4174..=4176 | 4179..=4186))
    {
        let anchor = add(SITE, b.support().unwrap());
        put(&mut w, anchor, Stone);
        put(&mut w, SITE, b);
        let mut env = Environment::default();
        assert!(env.set(&mut w, 5, anchor, Air));
        env.tick(&mut w, 6, &NEAR);
        env.tick(&mut w, 7, &NEAR);
        assert_eq!(
            get(&mut w, SITE),
            if b.is_waterlogged() { Water } else { Air },
            "{b:?}"
        );
        assert_eq!(env.detached, [(SITE, Stack::one(b.launch_id()))], "{b:?}");
    }
}

#[test]
fn soul_torch_uses_four_distinct_wall_mounts_and_never_the_ceiling() {
    let mut w = World::new(72);
    for offset in SIDES.into_iter().chain([FLOOR, CEILING]) {
        let base = add(SITE, offset);
        put(&mut w, base, Stone);
        let result = place(&mut w, SoulTorch, offset, 0.75);
        if offset == CEILING {
            assert_eq!(result, None);
        } else {
            let pose = result.unwrap();
            assert_eq!(pose.support(), Some(offset));
            assert_eq!(pose == SoulTorch, offset == FLOOR);
            let bounds = shape::at(pose, [Air; 4], false).bounds().unwrap();
            let axis = offset.iter().position(|&v| v != 0).unwrap();
            if offset[axis] < 0 {
                assert_eq!(bounds.min[axis], 0)
            } else {
                assert_eq!(bounds.max[axis], 16)
            }
        }
        put(&mut w, base, Air);
    }
}

#[test]
fn end_rods_point_outward_pair_tip_to_tip_and_survive_without_support() {
    let mut w = World::new(73);
    for offset in SIDES.into_iter().chain([FLOOR, CEILING]) {
        let anchor = add(SITE, offset);
        put(&mut w, anchor, Stone);
        let rod = place(&mut w, EndRod, offset, 0.5).unwrap();
        assert_eq!(rod.end_rod_facing(), Some(offset.map(|v| -v)));
        assert_eq!(rod.support(), None);
        assert!(!rod.can_waterlog());
        assert_eq!(rod.rod_facing(), None);
        let bounds = shape::at(rod, [Air; 4], true).bounds().unwrap();
        for (axis, v) in offset.iter().enumerate() {
            assert_eq!(
                (bounds.min[axis], bounds.max[axis]),
                if *v == 0 { (6, 10) } else { (0, 16) }
            );
        }
        put(&mut w, anchor, rod);
        let opposite = place(&mut w, EndRod, offset, 0.5).unwrap();
        assert_eq!(opposite.end_rod_facing(), Some(offset));
        put(&mut w, SITE, opposite);
        let mut env = Environment::default();
        env.set(&mut w, 5, anchor, Air);
        env.tick(&mut w, 6, &NEAR);
        assert_eq!(get(&mut w, SITE), opposite);
        assert!(env.detached.is_empty());
        put(&mut w, SITE, Air);
    }
}

#[test]
fn flowing_water_salvages_torches_and_rods_but_lava_only_salvages_rods() {
    for b in [SoulTorch, SoulWallTorchEast, EndRodWest] {
        for fluid in [Water, Lava] {
            // Count only pickups from the mounting site. Natural springs
            // below this boundary can wash plants off an unrelated bank.
            let mut w = World::new(44);
            for x in 0..=1 {
                for z in -1..=0 {
                    w.install(
                        rustcraft_voxel::ChunkPos { x, z },
                        rustcraft_voxel::Column::empty_for(w.generator()),
                    );
                }
            }
            put(&mut w, add(SITE, b.support().unwrap_or(FLOOR)), Stone);
            put(&mut w, SITE, b);
            let mut env = Environment::default();
            env.set(&mut w, 1, add(SITE, CEILING), fluid);
            for t in 2..=32 {
                env.tick(&mut w, t, &NEAR);
            }
            assert!(get(&mut w, SITE).is_fluid(), "{b:?} {fluid:?}");
            if fluid == Water || b == EndRodWest {
                assert_eq!(env.detached, [(SITE, Stack::one(b.launch_id()))]);
            } else {
                assert!(env.detached.is_empty());
            }
        }
    }
}

#[test]
fn lantern_recipes_require_matching_torches_and_soul_torches_accept_both_fuels() {
    for (torch, lamp) in [(50, 4174), (4176, 4175)] {
        let mut grid = CraftGrid::default();
        grid.slots.fill(Some(Stack::one(452)));
        grid.slots[4] = Some(Stack::one(223));
        assert_eq!(grid.result(true), None);
        grid.slots[4] = Some(Stack::one(torch));
        assert_eq!(grid.result(false), None);
        assert_eq!(
            grid.collect(true, &mut Inventory::default()),
            Some(Stack::one(lamp))
        );
        assert!(grid.slots.iter().all(Option::is_none));
    }
    for meta in [0, 1] {
        let mut grid = CraftGrid::default();
        grid.slots[1] = Some(Stack {
            meta,
            ..Stack::one(263)
        });
        grid.slots[4] = Some(Stack::one(280));
        grid.slots[7] = Some(Stack::one(12));
        assert_eq!(grid.result(true), None);
        grid.slots[7] = Some(Stack::one(88));
        assert_eq!(
            grid.result(true),
            Some(Stack {
                count: 4,
                ..Stack::one(4176)
            })
        );
    }
}

#[test]
fn four_end_rods_need_a_blaze_rod_above_popped_chorus_fruit() {
    for (table, top, bottom) in [(false, 0, 3), (true, 5, 8)] {
        let mut grid = CraftGrid::default();
        grid.slots[top] = Some(Stack::one(369));
        grid.slots[bottom] = Some(Stack::one(650));
        assert_eq!(grid.result(table), None);
        grid.slots[bottom] = Some(Stack::one(651));
        grid.slots.swap(top, bottom);
        assert_eq!(grid.result(table), None);
        grid.slots.swap(top, bottom);
        assert_eq!(
            grid.collect(table, &mut Inventory::default()),
            Some(Stack {
                count: 4,
                ..Stack::one(4177)
            })
        );
        assert!(grid.slots.iter().all(Option::is_none));
    }
}

#[test]
fn falling_sand_rests_only_on_vertical_rods_among_mounted_lights() {
    for base in [
        EndRod,
        EndRodDown,
        EndRodWest,
        EndRodNorth,
        SoulTorch,
        WaxedWeatheredCopperLantern,
    ] {
        let mut w = World::new(76);
        let mut env = Environment::default();
        put(&mut w, add(SITE, FLOOR), Stone);
        put(&mut w, SITE, base);
        let top = add(SITE, [0, 4, 0]);
        put(&mut w, top, Sand);
        env.gravity.schedule(1, top);
        for t in 1..=40 {
            env.tick_gravity(&mut w, t, &NEAR);
        }
        let vertical = matches!(base, EndRod | EndRodDown);
        assert_eq!(get(&mut w, SITE), base);
        assert_eq!(
            get(&mut w, add(SITE, CEILING)),
            if vertical { Sand } else { Air }
        );
        if vertical {
            assert!(env.detached.is_empty());
        } else {
            assert_eq!(env.detached, [(SITE, Stack::one(12))]);
        }
    }
}

#[test]
fn replacing_a_light_updates_both_sides_of_a_column_boundary() {
    let mut w = World::new(85);
    put(&mut w, add(SITE, FLOOR), Stone);
    for (b, level) in [
        (Lantern, 15),
        (WetSoulLantern, 10),
        (WetOxidizedCopperLantern, 15),
        (EndRod, 14),
        (WaxedExposedCopperLantern, 15),
        (SoulTorch, 10),
        (Air, 0),
    ] {
        put(&mut w, SITE, b);
        for distance in 0..=3 {
            assert_eq!(
                w.light_at(add(SITE, [distance, 0, 0]), 0),
                (level - distance).max(0) as u8,
                "{b:?} at distance {distance}"
            );
        }
    }
}

#[test]
fn a_wall_torch_supports_resting_sand_but_allows_falling_sand_through() {
    for height in [1, 4] {
        let mut w = World::new(89);
        let mut env = Environment::default();
        let torch = SoulWallTorchWest;
        put(&mut w, add(SITE, torch.support().unwrap()), Stone);
        put(&mut w, add(SITE, [0, -2, 0]), Stone);
        put(&mut w, SITE, torch);
        let top = add(SITE, [0, height, 0]);
        put(&mut w, top, Sand);
        env.gravity.schedule(1, top);
        for t in 1..=40 {
            env.tick_gravity(&mut w, t, &NEAR);
        }
        assert_eq!(get(&mut w, SITE), torch);
        assert_eq!(get(&mut w, top), if height == 1 { Sand } else { Air });
        assert_eq!(
            get(&mut w, add(SITE, FLOOR)),
            if height == 1 { Air } else { Sand }
        );
        assert!(env.detached.is_empty());
    }
}

#[test]
fn water_bucket_fills_only_dry_lanterns_and_preserves_their_orientation() {
    let adjacent = add(SITE, [1, 0, 0]);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4174..=4177 | 4179..=4186))
    {
        let target = placement::bucket_target(326, b, (SITE, adjacent));
        let fills = b.lantern_hanging().is_some() && !b.is_waterlogged();
        assert_eq!(target, Some(if fills { SITE } else { adjacent }));
        if fills {
            let wet = b.with_waterlogged(true);
            assert_eq!(wet.water_material(), Water);
            assert_eq!(wet.lantern_hanging(), b.lantern_hanging());
            assert_eq!(
                placement::bucket_target(325, wet, (SITE, adjacent)),
                Some(SITE)
            );
            assert_eq!(wet.with_waterlogged(false), b);
        }
    }
}
