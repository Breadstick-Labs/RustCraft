use super::*;
use crate::{
    ItemSet,
    enchant::Enchantments,
    mining::{HarvestRoll, digging_state},
    placement,
};
use rustcraft_voxel::{CoralForm, lighting, shape};

const P: Cell = [-9, 118, 7];
const OBSERVER: Point = [-8.5, 119., 7.5];
const FLOOR: Cell = [0, -1, 0];

fn put(w: &mut World, [x, y, z]: Cell, block: Block) {
    w.set(x, y, z, block);
}

fn poses() -> impl Iterator<Item = Block> {
    Block::ALL
        .iter()
        .copied()
        .filter(|b| matches!(b.launch_id(), 215..=217))
}

#[test]
fn reef_all_poses_round_trip_their_source_mount_and_ordinary_stack() {
    let mut w = World::new(31);
    assert_eq!(poses().count(), 130);
    let anchors = [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]];
    for (index, b) in poses().enumerate() {
        let meta = index % 10;
        let group = index / 10;
        let wet = matches!(group, 3 | 4 | 9..);
        let anchor = match group {
            1 => None,
            5.. => Some(anchors[(group - 5) % 4]),
            _ => Some(FLOOR),
        };
        let c = b.coral().unwrap();
        assert_eq!(b.support(), anchor, "{b:?}");
        assert_eq!(b.variant() as usize, meta);
        assert_eq!(b.is_waterlogged(), wet);
        assert_eq!(b.is_solid(), group == 1);
        assert_eq!(c.alive(), meta < 5);
        assert_eq!(c.dead().variant() as usize, meta % 5 + 5);
        assert_eq!(c.dead().support(), anchor);
        assert_eq!(c.dead().is_waterlogged(), wet);
        assert_eq!(c.block(), b);
        assert_eq!(b.with_waterlogged(!wet).with_waterlogged(wet), b);
        assert_eq!(b.can_waterlog(), group != 1);
        let stack = placement::pick(b).unwrap();
        let canonical = placement::block(stack).unwrap();
        assert!(stack.guarded_item());
        assert!(stack.guarded_cart_item());
        assert!(!ItemSet::GlowSquid.allows(stack));
        assert!(ItemSet::Current.allows(stack));
        let json = serde_json::to_value(stack).unwrap();
        assert_eq!(json["meta"]["material"], meta);
        assert_eq!(serde_json::from_value::<Stack>(json).unwrap(), stack);
        let base = add(P, anchor.unwrap_or(FLOOR));
        put(&mut w, base, Block::Stone);
        put(&mut w, P, if wet { Block::Water } else { Block::Air });
        let (placed, _) =
            placement::prepare(&mut w, canonical, (base, P), [1., 0., 0.], [0.5; 3]).unwrap();
        assert_eq!(placed, b);
        put(&mut w, base, Block::Air);
    }
    assert!(ItemSet::GlowSquid.allows(Stack::one(602)));
}

#[test]
fn reef_only_full_faces_hold_a_plant_or_fan_and_an_empty_target_is_not_a_cube() {
    let mut w = World::new(23);
    for b in poses() {
        let c = b.coral().unwrap();
        let collision = shape::at(b, [Block::Air; 4], true);
        let selection = shape::at(b, [Block::Air; 4], false);
        assert_eq!(collision.full(), c.form() == CoralForm::Cube);
        assert_eq!(selection.full(), c.form() == CoralForm::Cube, "{b:?}");
        assert_eq!(
            lighting::opacity(b),
            if b.is_waterlogged() {
                3
            } else if b.is_solid() {
                15
            } else {
                0
            }
        );
        if let Some(offset) = b.support() {
            assert!(collision.parts().is_empty());
            let bound = selection.bounds().unwrap();
            let axis = offset.iter().position(|&d| d != 0).unwrap();
            if offset[axis] < 0 {
                assert_eq!(bound.min[axis], 0)
            } else {
                assert_eq!(bound.max[axis], 16)
            }
            for (base, supports) in [
                (Block::Air, false),
                (Block::Fence, false),
                (Block::Slab, false),
                (Block::UpperSlab, offset == FLOOR),
                (Block::WetUpperSlab, offset == FLOOR),
                (Block::DoubleSlab, true),
                (Block::WoodStairsNorth, offset == [0, 0, 1]),
                (
                    Block::WetUpperWoodStairs,
                    offset == FLOOR || offset == [0, 0, -1],
                ),
                (Block::Hopper, false),
                (Block::Glass, true),
                (Block::Stone, true),
            ] {
                let q = add(P, offset);
                put(&mut w, q, base);
                assert_eq!(
                    placement::supports(&mut w, q, b, offset),
                    supports,
                    "{b:?} on {base:?}"
                );
            }
        }
        if c.form() == CoralForm::Fan {
            assert!(b.attached([0, 1, 0]).is_none());
        }
    }
}

#[test]
fn reef_breaking_distinguishes_pick_tier_silk_and_life_without_changing_species() {
    let roll = HarvestRoll::new(42, 9, P);
    let silk = Enchantments(1 << 42);
    assert_eq!(silk.level(33), 1);
    for b in poses() {
        let cube = b.launch_id() == 216;
        for (tool, pick) in [
            (0, false),
            (258, false),
            (359, false),
            (270, true),
            (274, true),
            (257, true),
            (278, true),
            (285, true),
        ] {
            let rate = digging_state(b, tool, 0, false, true).unwrap();
            let portable = placement::pick(b).unwrap();
            assert_eq!(rate.required == 0, !cube);
            for (spells, enchanted) in [(Enchantments::default(), false), (silk, true)] {
                let actual = if rate.harvestable {
                    roll.product(b, 0, spells, rate.drop)
                } else {
                    None
                };
                let expected = if cube && pick {
                    Some(if enchanted {
                        portable
                    } else {
                        Stack {
                            meta: portable.meta % 5 + 5,
                            ..portable
                        }
                    })
                } else if !cube && enchanted && (portable.meta < 5 || pick) {
                    Some(portable)
                } else {
                    None
                };
                assert_eq!(actual, expected, "{b:?}, tool {tool}, silk {enchanted}");
            }
        }
    }
}

#[test]
fn reef_mining_ticks_cover_every_available_pick_and_both_slowdowns() {
    // Dry and grounded, one slowdown, both slowdowns. Unarmed submerged
    // flight reaches 3,751 because the per-tick float rounds down.
    for b in poses() {
        for (tool, [normal, one, both]) in [
            (0, [150, 750, 3751]),
            (270, [23, 113, 563]),
            (274, [12, 57, 282]),
            (257, [8, 38, 188]),
            (278, [6, 29, 141]),
            (285, [4, 19, 94]),
        ] {
            for (wet, grounded, ticks) in [
                (false, true, normal),
                (true, true, one),
                (false, false, one),
                (true, false, both),
            ] {
                let hit = crate::mining::harvest_state(b, tool, wet, grounded).unwrap();
                assert_eq!(
                    hit.ticks,
                    if b.launch_id() == 216 { ticks } else { 1 },
                    "{b:?} {tool} wet={wet} grounded={grounded}"
                );
            }
        }
    }
}

#[test]
fn reef_the_first_dry_deadline_survives_reload_and_repeated_wakes() {
    let mut w = World::new(9);
    for b in poses().filter(|b| !b.is_waterlogged() && b.variant() < 5) {
        let mut env = Environment::default();
        for d in ADJ {
            put(&mut w, add(P, d), Block::Stone);
        }
        put(&mut w, P, Block::Air);
        assert!(env.set(&mut w, 10, P, b));
        for t in 11..70 {
            env.wake(t, P);
            env.tick(&mut w, t, &[OBSERVER]);
            assert_eq!(get(&mut w, P), b);
        }
        let encoded = serde_json::to_vec(&env).unwrap();
        let mut restored: Environment = serde_json::from_slice(&encoded).unwrap();
        let mut alternate = World::new(9);
        for d in ADJ {
            put(&mut alternate, add(P, d), Block::Stone);
        }
        put(&mut alternate, P, b);
        for t in 70..110 {
            env.tick(&mut w, t, &[OBSERVER]);
            restored.tick(&mut alternate, t, &[OBSERVER]);
            assert_eq!(get(&mut w, P), get(&mut alternate, P));
        }
        assert_eq!(get(&mut w, P), b.coral().unwrap().dead(), "{b:?}");
        assert!(env.detached.is_empty());
    }
}

#[test]
fn reef_losing_a_support_restores_water_without_free_silk_drops() {
    let mut w = World::new(12);
    for b in poses().filter(|b| b.support().is_some()) {
        let mut env = Environment::default();
        let anchor = add(P, b.support().unwrap());
        put(&mut w, anchor, Block::Stone);
        put(&mut w, P, b);
        assert!(env.set(&mut w, 42, anchor, Block::Air));
        env.tick(&mut w, 43, &[OBSERVER]);
        assert_eq!(
            get(&mut w, P),
            if b.is_waterlogged() {
                Block::Water
            } else {
                Block::Air
            }
        );
        assert!(env.detached.is_empty(), "{b:?}");
    }
}

#[test]
fn reef_only_source_placement_retains_water_even_over_a_flow_lava_or_empty_site() {
    let mut w = World::new(18);
    for b in poses().filter(|b| !b.is_waterlogged()) {
        let base = add(P, b.support().unwrap_or(FLOOR));
        put(&mut w, base, Block::Stone);
        for medium in [
            Block::Water,
            Block::FlowingWater,
            Block::FallingWater,
            Block::Lava,
            Block::FlowingLava,
            Block::Air,
        ] {
            put(&mut w, P, medium);
            let stack = placement::pick(b).unwrap();
            let canonical = placement::block(stack).unwrap();
            let (state, _) =
                placement::prepare(&mut w, canonical, (base, P), [0., -1., 0.], [0.5; 3]).unwrap();
            assert_eq!(
                state,
                b.with_waterlogged(medium == Block::Water),
                "{b:?} in {medium:?}"
            );
        }
    }
}

#[test]
fn reef_arriving_current_hydrates_without_replacing_a_plant_or_turning_it_into_a_source() {
    let mut w = World::new(44);
    for b in poses().filter(|b| b.support().is_some()) {
        let anchor = b.support().unwrap();
        let side = if anchor == [1, 0, 0] {
            [-1, 0, 0]
        } else {
            [1, 0, 0]
        };
        let mut env = Environment::default();
        for dx in -3..=3 {
            for z in -1..=1 {
                for y in -1..=1 {
                    put(&mut w, add(P, [dx, y, z]), Block::Stone);
                }
            }
        }
        let inlet = add(P, side);
        put(&mut w, inlet, Block::Air);
        assert!(env.set(&mut w, 0, P, b));
        assert!(env.set(&mut w, 1, add(inlet, side), Block::Water));
        for t in 1..=110 {
            env.tick(&mut w, t, &[OBSERVER]);
        }
        let arrived = get(&mut w, inlet);
        assert!(arrived.is_water(), "{b:?}");
        if !b.is_waterlogged() {
            assert!(matches!(arrived.water_level(), Some(1..=7)));
        }
        assert_eq!(get(&mut w, P), b);
        assert_eq!(get(&mut w, add(P, anchor)), Block::Stone);
        assert!(env.detached.is_empty());
    }
}

#[test]
fn reef_lava_cannot_hydrate_or_replace_growth_and_water_never_revives_it() {
    let mut w = World::new(52);
    for b in poses().filter(|b| !b.is_waterlogged() && b.variant() < 5) {
        let mut env = Environment::default();
        for d in ADJ {
            put(&mut w, add(P, d), Block::Stone);
        }
        put(&mut w, P, Block::Air);
        let side = add(P, [0, 1, 0]);
        for d in SIDES {
            put(&mut w, add(side, d), Block::Stone);
        }
        put(&mut w, side, Block::Lava);
        assert!(env.set(&mut w, 1, P, b));
        for t in 2..=100 {
            env.tick(&mut w, t, &[OBSERVER]);
        }
        let dead = b.coral().unwrap().dead();
        assert_eq!(get(&mut w, P), dead);
        assert!(env.set(&mut w, 101, side, Block::Water));
        for t in 102..=202 {
            env.tick(&mut w, t, &[OBSERVER]);
        }
        assert_eq!(get(&mut w, P), dead);
        assert!(!env.fertilize(&mut w, P));
        assert_eq!(get(&mut w, P), dead);
        assert!(env.detached.is_empty());
    }
}

#[test]
fn reef_saved_surveys_keep_their_old_inks_and_expose_only_the_coral_swatches() {
    use rustcraft_voxel::maps::{Atlas, ink};
    let mut w = World::new(9);
    let mut atlas = Atlas::default();
    let mut id = 0;
    let p = [-12, 4];
    let expected = [
        [51, 76, 178],
        [242, 127, 165],
        [127, 63, 178],
        [153, 51, 51],
        [229, 229, 51],
        [76; 3],
    ];
    let indices = [220, 221, 222, 45, 208, 176];
    for i in 0..indices.len() {
        assert_eq!(ink(indices[i]), Some(expected[i]));
        if i < 3 {
            for other in 0..=u8::MAX {
                if other != indices[i] {
                    assert_ne!(ink(other), Some(expected[i]));
                }
            }
        }
    }
    w.set(p[0], 119, p[1], Block::Hopper);
    let survey = atlas.survey(&w, &mut id, p);
    let center = survey.len() / 2;
    assert_eq!(survey[center], 175);
    let old = serde_json::to_vec(&atlas).unwrap();
    atlas = serde_json::from_slice(&old).unwrap();
    assert_eq!(atlas.survey(&World::new(9), &mut id, p), survey);
    for b in poses() {
        w.set(p[0], 119, p[1], b);
        let index = usize::from(b.variant()).min(5);
        let survey = atlas.survey(&w, &mut id, p);
        assert_eq!(survey[center], indices[index], "{b:?}");
        let encoded = serde_json::to_vec(&atlas).unwrap();
        atlas = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(atlas.survey(&World::new(9), &mut id, p), survey);
    }
}
