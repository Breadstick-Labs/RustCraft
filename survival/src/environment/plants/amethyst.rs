//! Only the budding cube ticks. A blocked face consumes the opportunity.
use super::*;
use Block::*;

impl Environment {
    pub(super) fn grow_amethyst(&mut self, w: &mut World, t: u64, p: Cell, draw: u64) {
        let ticket = roll(w.seed() ^ 0x416d_6574 ^ draw, t, p);
        if !ticket.is_multiple_of(5) {
            return;
        }
        let face = ADJ[(mix(ticket) % 6) as usize];
        let q = add(p, face);
        if !w.contains_y(q[1]) {
            return;
        }
        let old = get(w, q);
        let stage = if matches!(old, Air | Water) {
            SmallAmethystBud
        } else if old.amethyst_facing() == Some(face) {
            match old.launch_id() {
                4239 => MediumAmethystBud,
                4238 => LargeAmethystBud,
                4237 => AmethystCluster,
                _ => return,
            }
        } else {
            return;
        };
        let next = stage
            .attached(face.map(|v| -v))
            .unwrap()
            .with_waterlogged(old.water_material() == Water);
        self.set(w, t, q, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CraftGrid, Inventory, ItemSet, creative, item, placement};
    use rustcraft_voxel::{lighting, machines::Instrument, shape};

    const P: Cell = [15, -47, 9];
    const NEAR: Point = [15.5, -46., 9.5];
    const STAGES: [Block; 4] = [
        SmallAmethystBud,
        MediumAmethystBud,
        LargeAmethystBud,
        AmethystCluster,
    ];

    fn put(w: &mut World, [x, y, z]: Cell, b: Block) {
        w.set(x, y, z, b);
    }

    #[test]
    fn one_portable_stack_per_stage_and_only_the_plain_cube_crafts() {
        for (id, b, key) in [
            (4234, AmethystBlock, "amethyst_block"),
            (4235, AmethystCluster, "amethyst_cluster"),
            (4236, BuddingAmethyst, "budding_amethyst"),
            (4237, LargeAmethystBud, "large_amethyst_bud"),
            (4238, MediumAmethystBud, "medium_amethyst_bud"),
            (4239, SmallAmethystBud, "small_amethyst_bud"),
        ] {
            let def = item(id).unwrap();
            assert_eq!((def.block_key, def.item_key), (Some(key), Some(key)));
            let mut slots =
                creative::search(key).filter(|(i, _, _)| creative::key(*i as usize) == Some(key));
            let (index, full, _) = slots.next().unwrap();
            assert!(slots.next().is_none());
            assert_eq!(
                full,
                Stack {
                    count: 64,
                    ..Stack::one(id)
                }
            );
            assert_eq!(ItemSet::Current.palette(index as usize), Some(full));
            assert!(!ItemSet::Chest.allows(full));
            assert_eq!(placement::block(full), Some(b));
            assert_eq!(placement::block(Stack { meta: 1, ..full }), None);
            let poses = Block::ALL.iter().copied().filter(|p| p.launch_id() == id);
            assert_eq!(
                poses.clone().count(),
                if STAGES.contains(&b) { 12 } else { 1 }
            );
            for pose in poses {
                assert_eq!(placement::pick(pose), Some(Stack::one(id)));
                assert_eq!(Instrument::above(pose), Instrument::Harp);
                assert_eq!(pose.ticks_randomly(), b == BuddingAmethyst);
                if !STAGES.contains(&b) {
                    assert_eq!((pose.emission(), lighting::opacity(pose)), (0, 15));
                    assert!(shape::item(pose).full());
                    assert_eq!(pose.with_waterlogged(true), pose);
                }
            }
        }
        let mut grid = CraftGrid::default();
        for i in [0, 1, 3] {
            grid.slots[i] = Some(Stack::one(655));
        }
        assert_eq!(grid.result(false), None);
        grid.slots[4] = Some(Stack::one(655));
        let mut items = Inventory::default();
        assert_eq!(grid.collect(false, &mut items), Some(Stack::one(4234)));
        assert_eq!(items.belt[0], Some(Stack::one(4234)));
        assert_eq!(grid.slots, [None; 9]);
        grid.slots[0] = Some(Stack::one(4234));
        assert_eq!(grid.result(true), None);
    }

    #[test]
    fn crystal_placement_collision_light_and_support_loss_follow_the_clicked_face() {
        let mut w = World::new(25);
        let mut env = Environment::default();
        for mount in ADJ {
            let hit = add(P, mount);
            let place = |w: &mut World, b| {
                placement::prepare(w, b, (hit, P), [0., 0., 1.], [0.5; 3]).map(|r| r.0)
            };
            put(&mut w, P, Air);
            for base in [
                Leaves,
                AzaleaLeaves,
                HoneyBlock,
                Fence,
                GlassPane,
                IronChain,
                Air,
            ] {
                put(&mut w, hit, base);
                assert_eq!(place(&mut w, AmethystCluster), None, "{base:?}");
            }
            for (base, face) in [(Slab, UP), (UpperSlab, DOWN)] {
                put(&mut w, hit, base);
                assert_eq!(place(&mut w, SmallAmethystBud).is_some(), mount == face);
            }
            for (stage, (height, inset, light)) in
                STAGES
                    .into_iter()
                    .zip([(3, 4, 1), (4, 3, 2), (5, 3, 4), (7, 3, 5)])
            {
                for medium in [Air, Water, FlowingWater] {
                    put(&mut w, hit, Glass);
                    put(&mut w, P, medium);
                    let b = place(&mut w, stage).unwrap();
                    let wet = medium == Water;
                    assert_eq!(b.support(), Some(mount));
                    assert_eq!(b.amethyst_facing(), Some(mount.map(|v| -v)));
                    assert_eq!(b.is_waterlogged(), wet);
                    assert_eq!(b.with_waterlogged(!wet).with_waterlogged(wet), b);
                    assert_eq!(b.emission(), light);
                    assert_eq!(lighting::opacity(b), if wet { 3 } else { 0 });
                    for collision in [false, true] {
                        let hull = shape::at(b, [Air; 4], collision).bounds().unwrap();
                        for (axis, side) in mount.into_iter().enumerate() {
                            let extent = match side {
                                -1 => (0, height),
                                1 => (16 - height, 16),
                                _ => (inset, 16 - inset),
                            };
                            assert_eq!((hull.min[axis], hull.max[axis]), extent);
                        }
                    }
                    put(&mut w, P, b);
                    env.set(&mut w, 1, hit, Air);
                    env.update(&mut w, 2, P, Default::default());
                    env.update(&mut w, 3, P, Default::default());
                    assert_eq!(get(&mut w, P), if wet { Water } else { Air });
                    if stage == AmethystCluster {
                        assert_eq!(
                            env.detached.pop(),
                            Some((
                                P,
                                Stack {
                                    count: 2,
                                    ..Stack::one(655)
                                }
                            ))
                        );
                    }
                    assert!(env.detached.is_empty());
                }
            }
        }
    }

    #[test]
    fn section_draws_grow_one_attached_face_across_seam_and_reload() {
        let mut w = World::with_generator(25, Generator::Tall);
        let mut env = Environment::default();
        put(&mut w, P, BuddingAmethyst);
        for side in ADJ {
            put(&mut w, add(P, side), Air);
        }
        let target = add(P, [1, 0, 0]);
        // These section draws select the same eastward face at x=16.
        for obstacle in [
            FlowingWater,
            Stone,
            SmallAmethystBudWest,
            WetMediumAmethystBud,
        ] {
            put(&mut w, target, obstacle);
            env.tick_plants(&mut w, 71133, 0, &[NEAR]);
            assert_eq!(get(&mut w, target), obstacle);
            for other in &ADJ[1..] {
                assert_eq!(get(&mut w, add(P, *other)), Air);
            }
        }
        put(&mut w, target, Water);
        env.tick_plants(&mut w, 71133, 0, &[[136., -46., 8.]]);
        assert_eq!(get(&mut w, target), Water);
        for (tick, expected) in [
            (71133, WetSmallAmethystBudEast),
            (91030, WetMediumAmethystBudEast),
            (229433, WetLargeAmethystBudEast),
            (236992, WetAmethystClusterEast),
        ] {
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            w = World::from_bytes(&bytes).unwrap();
            env = serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
            get(&mut w, P);
            env.tick_plants(&mut w, tick, 0, &[NEAR, NEAR]);
            assert_eq!(get(&mut w, target), expected);
        }
        env.tick_plants(&mut w, 71133, 0, &[NEAR]);
        assert_eq!(get(&mut w, target), WetAmethystClusterEast);
        put(&mut w, target, Air);
        env.tick_plants(&mut w, 71133, 0, &[NEAR]);
        assert_eq!(get(&mut w, target), SmallAmethystBudEast);
        put(&mut w, P, AmethystBlock);
        env.tick_plants(&mut w, 91030, 0, &[NEAR]);
        assert_eq!(get(&mut w, target), SmallAmethystBudEast);
    }
}
