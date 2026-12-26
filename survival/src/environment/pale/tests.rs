use super::*;
use crate::{
    CraftGrid,
    enchant::Enchantments,
    life::{Aim, Command, Explorer, Life},
    mining::{HarvestRoll, harvest_state},
    placement,
};
use rustcraft_voxel::{Generator, shape, trees::Tree};

const P: Cell = [15, 116, 0];
const FEET: Point = [15.5, 116., 3.5];

fn reload(w: &mut World, e: &mut Environment) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *e = serde_json::from_slice(&serde_json::to_vec(e).unwrap()).unwrap();
}

#[test]
fn natural_pale_trees_are_opt_in_and_enclose_the_heart() {
    let tree = Tree::from_sapling(PaleOakSapling, true, 3).unwrap();
    let mut regular = BTreeMap::new();
    tree.visit(|p, b| {
        regular.insert(p, b);
    });
    for roll in 0..10 {
        let mut stand = BTreeMap::new();
        tree.visit_pale(roll << 40, |p, b| {
            assert!(stand.insert(p, b).is_none());
        });
        if roll != 0 {
            assert_eq!(stand, regular);
            continue;
        }
        let center = [0, tree.height - 2, 0];
        assert_eq!(stand[&center].heart(), Some((1, 1, true)));
        for d in ADJ {
            assert_eq!(stand[&add(center, d)], PaleOakLog);
        }
    }
    assert_eq!(Block::pale_bloom(Grass, Air, 0), Some(ClosedEyeblossom));
    assert_eq!(Block::pale_bloom(PaleMossBlock, Water, 0), None);
    assert_eq!(Block::pale_bloom(Stone, Air, 0), None);
}

#[test]
fn heart_axes_phase_origin_and_linked_resin_survive_reload() {
    let mut w = World::with_generator(43, Generator::Tall);
    let mut e = Environment::default();
    for axis in 0..3 {
        let mut d = [0; 3];
        d[axis] = 1;
        let q = add(P, d);
        let r = add(P, d.map(|v| -v));
        e.set(&mut w, 0, P, Block::creaking_heart(axis, 0, true));
        e.set(&mut w, 0, q, PaleOakLog.attached(d).unwrap());
        e.set(&mut w, 0, r, Log.attached(d).unwrap());
        e.tick_phase(&mut w, 1, 13000, &[FEET]);
        assert_eq!(get(&mut w, P).heart(), Some((axis, 0, true)));
        e.set(&mut w, 2, r, StrippedPaleOakWood.attached(d).unwrap());
        for (t, hour, phase) in [(3, 12599, 1), (4, 12600, 2), (5, 23400, 2), (6, 23401, 1)] {
            e.tick_phase(&mut w, t, hour, &[FEET]);
            assert_eq!(get(&mut w, P).heart(), Some((axis, phase, true)));
        }
        assert_eq!(e.linked_creaking_hit(&mut w, 7, 0, P), 0);
        reload(&mut w, &mut e);
        e.tick_phase(&mut w, 11, 13000, &[FEET]);
        assert_eq!(get(&mut w, P).heart(), Some((axis, 2, true)));
        if axis == 2 {
            let made = e.linked_creaking_hit(&mut w, 12, 13000, P);
            assert!((2..=3).contains(&made));
            reload(&mut w, &mut e);
            let count = [q, r]
                .into_iter()
                .flat_map(|log| ADJ.map(|d| add(log, d)))
                .map(|p| get(&mut w, p).resin_faces().count_ones())
                .sum::<u32>();
            assert_eq!(count, u32::from(made));
            assert_eq!(e.linked_creaking_hit(&mut w, 111, 13000, P), 0);
            assert!(e.linked_creaking_hit(&mut w, 112, 13000, P) >= 2);
        }
        e.set(&mut w, 113, q, Air);
        e.set(&mut w, 113, r, Air);
        e.tick_phase(&mut w, 114, 13000, &[FEET]);
        assert_eq!(get(&mut w, P).heart(), Some((axis, 0, true)));
    }
}

#[test]
fn blossoms_schedule_only_ground_neighbors_and_pots_tick_independently() {
    let mut w = World::with_generator(43, Generator::Tall);
    let mut e = Environment::default();
    let q = add(P, [3, 2, 3]);
    let pot = add(P, [1, 0, 0]);
    for p in [P, q, pot] {
        e.set(&mut w, 0, add(p, [0, -1, 0]), Dirt);
        e.set(
            &mut w,
            0,
            p,
            if p == pot {
                PottedClosedEyeblossom
            } else {
                ClosedEyeblossom
            },
        );
    }
    e.plant_tick(&mut w, 1, 12600, P);
    assert_eq!(get(&mut w, P), OpenEyeblossom);
    assert_eq!(get(&mut w, q), ClosedEyeblossom);
    reload(&mut w, &mut e);
    e.tick_blossoms(&mut w, 13, 13000, &[FEET]);
    assert_eq!(get(&mut w, q), OpenEyeblossom);
    assert_eq!(get(&mut w, pot), PottedClosedEyeblossom);
    let t = (14..)
        .find(|&t| plants::roll(w.seed(), t, [1, 7, 0]) & 4095 == 4 << 8)
        .unwrap();
    e.tick_plants(&mut w, t, 13000, &[FEET]);
    assert_eq!(get(&mut w, pot), PottedOpenEyeblossom);
    e.plant_tick(&mut w, t + 1, 0, pot);
    e.tick_blossoms(&mut w, t + 20, 0, &[FEET]);
    assert_eq!(get(&mut w, pot), PottedClosedEyeblossom);
    assert_eq!(get(&mut w, P), OpenEyeblossom);
    e.plant_tick(&mut w, t + 21, 0, P);
    assert_eq!(get(&mut w, P), ClosedEyeblossom);
    for generator in [Generator::TallNether, Generator::TallEnd] {
        let mut w = World::with_generator(43, generator);
        e.set(&mut w, 0, P, ClosedEyeblossom);
        e.plant_tick(&mut w, 1, 13000, P);
        assert_eq!(get(&mut w, P), ClosedEyeblossom);
    }
}

#[test]
fn pale_recipes_and_heart_harvest_require_correct_species_and_origin() {
    let mut grid = CraftGrid::default();
    for (id, meta) in [(4305, 8), (4306, 14)] {
        grid.slots[0] = Some(Stack::one(id));
        assert_eq!(
            grid.result(false),
            Some(Stack {
                meta,
                ..Stack::one(351)
            })
        );
    }
    grid.slots[3] = Some(Stack::one(4218));
    grid.slots[0] = Some(Stack {
        meta: 8,
        ..Stack::one(17)
    });
    grid.slots[6] = Some(Stack::one(17));
    assert_eq!(grid.result(true), None);
    grid.slots[6] = grid.slots[0];
    assert_eq!(grid.result(true), Some(Stack::one(4307)));
    assert_eq!(grid.result(false), None);
    for axis in 0..3 {
        for phase in 0..3 {
            for natural in [false, true] {
                let b = Block::creaking_heart(axis, phase, natural);
                assert_eq!(b.heart(), Some((axis, phase, natural)));
                assert_eq!(placement::pick(b), Some(Stack::one(4307)));
                let hand = harvest_state(b, 0, false, true).unwrap();
                assert!(hand.ticks > harvest_state(b, 279, false, true).unwrap().ticks);
                let mut max = 0;
                for t in 0..128 {
                    let roll = HarvestRoll::new(43, t, P);
                    let xp = roll.experience(b, false);
                    if natural {
                        assert!((20..=24).contains(&xp));
                    } else {
                        assert_eq!(xp, 0);
                    }
                    assert_eq!(
                        roll.product(b, 0, Enchantments(1 << 42), hand.drop),
                        Some(Stack::one(4307))
                    );
                    let resin = roll.product(b, 0, Enchantments(0), hand.drop).unwrap();
                    assert_eq!(resin.id, 653);
                    assert!((1..=3).contains(&resin.count));
                    max = max.max(
                        roll.product(b, 0, Enchantments(3 << 48), hand.drop)
                            .unwrap()
                            .count,
                    );
                }
                assert_eq!(max, 6);
            }
        }
    }
}

#[test]
fn every_resin_pose_returns_one_existing_item_per_face() {
    assert!(!Stack::one(4308).valid());
    for mask in 1..=63 {
        for wet in [false, true] {
            let b = Block::resin_clump(mask, wet);
            assert_eq!(b.resin_faces(), mask);
            assert_eq!(b.is_waterlogged(), wet);
            assert_eq!(b.with_waterlogged(!wet), Block::resin_clump(mask, !wet));
            assert_eq!(
                shape::at(b, [Air; 4], false).parts().len(),
                mask.count_ones() as usize
            );
            assert!(shape::at(b, [Air; 4], true).parts().is_empty());
            assert_eq!(placement::pick(b), Some(Stack::one(653)));
            assert_eq!(
                harvest_state(b, 0, false, true).unwrap().drop,
                Some(Stack {
                    count: mask.count_ones() as u8,
                    ..Stack::one(653)
                })
            );
        }
    }
}

#[test]
fn players_merge_resin_across_a_seam_and_keep_remaining_support() {
    for wet in [false, true] {
        let mut w = World::new(43);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let aim = |target| Aim {
            feet: FEET,
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((target, P)),
            can_place: true,
        };
        let east = add(P, [1, 0, 0]);
        let below = add(P, [0, -1, 0]);
        life.change(&mut w, east, Stone);
        life.change(&mut w, below, Stone);
        life.change(&mut w, P, if wet { Water } else { Air });
        a.pack.items.belt[0] = Some(Stack {
            count: 3,
            ..Stack::one(653)
        });
        for (target, expected) in [(east, Some(P)), (east, None), (below, Some(P))] {
            assert_eq!(
                life.act(&mut w, &mut a, aim(target), false, Some(Command::Use))
                    .changed,
                expected
            );
        }
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(653)));
        assert_eq!(get(&mut w, P), Block::resin_clump(6, wet));
        reload(&mut w, &mut life.environment);
        assert_eq!(get(&mut w, P), Block::resin_clump(6, wet));
        life.change(&mut w, east, Air);
        life.environment.tick(&mut w, 1, &[FEET]);
        assert_eq!(get(&mut w, P), Block::resin_clump(4, wet));
        life.change(&mut w, below, Air);
        life.environment.tick(&mut w, 2, &[FEET]);
        assert_eq!(get(&mut w, P), if wet { Water } else { Air });
    }
}

#[test]
fn player_places_against_each_heart_axis_and_mines_all_resin_at_once() {
    use crate::life::Body;
    let mut w = World::new(43);
    for axis in 0..3 {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let mut support = P;
        support[axis] -= 1;
        life.change(&mut w, support, PaleOakLog);
        life.change(&mut w, P, Air);
        let aim = Aim {
            feet: FEET,
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((support, P)),
            can_place: true,
        };
        actor.pack.items.belt[0] = Some(Stack::one(4307));
        assert_eq!(
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use))
                .changed,
            Some(P)
        );
        assert_eq!(get(&mut w, P).heart(), Some((axis, 0, false)));
        assert!(actor.pack.items.belt[0].is_none());
        life.change(&mut w, P, Block::resin_clump(63, true));
        let mine = Aim {
            hit: Some((P, add(P, [0, 0, 1]))),
            ..aim
        };
        assert_eq!(
            life.act(&mut w, &mut actor, mine, true, None).changed,
            Some(P)
        );
        assert_eq!(get(&mut w, P), Water);
        assert!(life.entities.iter().any(|e| matches!(
            e.body,
            Body::Drop(Stack {
                id: 653,
                count: 6,
                meta: 0
            })
        )));
    }
}

#[test]
fn a_heart_waits_for_the_last_support_without_sending_resin_across_a_missing_seam() {
    let mut w = World::new(43);
    let mut e = Environment::default();
    let timber = PaleOakLog.attached([1, 0, 0]).unwrap();
    w.set(15, 116, 0, Block::creaking_heart(0, 0, true));
    w.set(14, 116, 0, timber);
    w.set(16, 116, 0, timber);
    let far = rustcraft_voxel::ChunkPos::at(16, 0);
    w.unload(far);
    e.tick_heart(&mut w, 2, 13000, P);
    assert!(w.loaded(far).is_none());
    assert_eq!(get(&mut w, P).heart(), Some((0, 0, true)));
    w.column(far);
    e.tick_heart(&mut w, 3, 13000, P);
    assert_eq!(get(&mut w, P).heart(), Some((0, 2, true)));
    w.unload(far);
    e.heart_links.insert(P);
    e.tick_heart(&mut w, 4, 13000, P);
    assert!((2..=3).contains(&e.linked_creaking_hit(&mut w, 5, 13000, P)));
    assert!(w.loaded(far).is_none());
}
