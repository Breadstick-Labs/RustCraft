//! Connection bits are local geometry. Only the material, finish and source persist.
use rustcraft_survival::{Stack, creative, placement};
use rustcraft_voxel::{
    Block,
    machines::Instrument,
    shape::{self, Bounds},
};
fn held(id: u16, m: u64) -> Stack {
    Stack {
        id,
        meta: m,
        count: 1,
    }
}
fn put(id: u16, m: u64) -> Block {
    placement::block(held(id, m)).expect("placeable copper lattice")
}

#[test]
fn material_rows_keep_every_slot_independent_of_the_older_palette_addresses() {
    assert_eq!(creative::PALETTE[226], (369, 0));
    assert_eq!(creative::PALETTE[227], (370, 0));
    let mut states = std::collections::BTreeSet::new();
    for id in [226, 227] {
        for m in 0..8 {
            let s = held(id, m);
            let b = put(id, m);
            assert_eq!(Block::from_item(id, m), Some(b));
            assert_eq!(
                creative::PALETTE
                    .iter()
                    .filter(|&&(i, n)| i == id && u64::from(n) == m)
                    .count(),
                1
            );
            let t = serde_json::to_value(s).unwrap();
            assert_eq!(t["meta"]["material"], m);
            assert_eq!(serde_json::from_value::<Stack>(t).unwrap(), s);
            let parent = put(219, m);
            for wet in [false, true] {
                let pose = b.with_waterlogged(wet);
                assert!(states.insert(pose.state_id()));
                assert_eq!(pose.with_waterlogged(false), b);
                assert_eq!(pose.is_waterlogged(), wet);
                assert_eq!(pose.patina(), parent.patina());
                assert_eq!(pose.can_oxidize(), m < 3);
                assert_eq!(pose.ticks_randomly(), parent.ticks_randomly());
                assert_eq!(placement::pick(pose), Some(s));
                assert_eq!(Instrument::above(pose), Instrument::Harp);
                let c = pose.copper().unwrap();
                assert_eq!(c.hardness, if id == 226 { 500 } else { 300 });
                assert_eq!(c.resistance, 6);
                assert_eq!(
                    c.map_color,
                    if id == 226 {
                        0
                    } else {
                        parent.copper().unwrap().map_color
                    }
                );
                for n in 0..8 {
                    let finish = put(219, n).patina().unwrap();
                    assert_eq!(
                        pose.with_patina(finish),
                        Some(put(id, n).with_waterlogged(wet))
                    );
                }
            }
        }
        assert!(Block::from_item(id, 8).is_none());
    }
    assert_eq!(states.len(), 32);
}

fn expected(mask: u8) -> Vec<Bounds> {
    let mut parts = vec![Bounds {
        min: [7, 0, 7],
        max: [9, 16, 9],
    }];
    for (side, (min, max)) in [
        ([0, 0, 7], [7, 16, 9]),
        ([9, 0, 7], [16, 16, 9]),
        ([7, 0, 0], [9, 16, 7]),
        ([7, 0, 9], [9, 16, 16]),
    ]
    .into_iter()
    .enumerate()
    {
        if mask & (1 << side) != 0 {
            parts.push(Bounds { min, max });
        }
    }
    parts
}

#[test]
fn isolated_post_does_not_change_the_iron_cross_or_inventory_sheet() {
    let air = [Block::Air; 4];
    let iron = Block::IronBars;
    let sheet = shape::item(iron);
    assert_eq!(
        sheet.parts(),
        [Bounds {
            min: [0, 0, 7],
            max: [16, 16, 9]
        }]
    );
    for legacy in [iron, Block::GlassPane] {
        assert_eq!(shape::at(legacy, air, true).parts(), expected(15));
    }
    for m in 0..8 {
        for wet in [false, true] {
            let b = put(226, m).with_waterlogged(wet);
            assert_eq!(shape::item(b).parts(), sheet.parts());
            for mask in 0..16u8 {
                let source = [
                    iron,
                    Block::GlassPane,
                    Block::WhiteStainedGlassPane,
                    put(226, 7 - m),
                ];
                let sides = std::array::from_fn(|i| {
                    if mask & (1 << i) != 0 {
                        source[i]
                    } else {
                        Block::Air
                    }
                });
                for collision in [false, true] {
                    assert_eq!(shape::at(b, sides, collision).parts(), expected(mask));
                }
            }
        }
    }
}
#[test]
fn grates_are_full_shells_with_water_and_no_emission() {
    for m in 0..8 {
        for wet in [false, true] {
            let b = put(227, m).with_waterlogged(wet);
            assert!(shape::at(b, [Block::Air; 4], false).full());
            assert!(shape::at(b, [Block::Air; 4], true).full());
            assert_eq!(b.emission(), 0);
            assert_eq!(b.water_material(), if wet { Block::Water } else { b });
        }
    }
}

use rustcraft_survival::{CraftGrid, Inventory, ItemSet, stonecutting::choices};
use rustcraft_voxel::{World, lighting, maps::Atlas};

#[test]
fn lattice_saves_leave_connection_masks_local_and_keep_every_source() {
    let mut w = World::new(402);
    let mut cells = Vec::new();
    for id in [226, 227] {
        for v in [8, 9, 15, 16, 255, u64::MAX] {
            let bad = held(id, v);
            assert!(
                !bad.valid() && placement::block(bad).is_none() && choices(bad).next().is_none()
            );
        }
        for m in 0..8 {
            let stack = held(id, m);
            assert!(
                stack.valid()
                    && ItemSet::Current.allows(stack)
                    && !ItemSet::GlowSquid.allows(stack)
                    && !ItemSet::Coral.allows(stack)
            );
            assert!(choices(stack).next().is_none());
            for wet in [false, true] {
                let b = put(id, m).with_waterlogged(wet);
                assert_eq!(lighting::opacity(b), if wet { 3 } else { 0 });
                let z = (i32::from(id) - 226) * 16 + 2 * m as i32 + i32::from(wet) - 16;
                for x in [-17, -16, -1, 0, 15, 16] {
                    w.set(x, 114, z, b);
                    cells.push((x, z, b));
                }
            }
        }
    }
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut saved = World::from_bytes(&bytes).unwrap();
    for (x, z, b) in cells {
        assert_eq!(saved.get(x, 114, z), b);
        if b.launch_id() == 226 {
            let before = shape::at(b, [Block::Stone; 4], true);
            let after = shape::at(b, [Block::Air; 4], true);
            assert_eq!(before.parts(), expected(15));
            assert_eq!(after.parts(), expected(0));
        }
    }
}

#[test]
fn slit_allows_a_ray_and_a_small_body_while_a_connected_arm_and_the_grate_block_both() {
    for m in 0..8 {
        for wet in [false, true] {
            for id in [226, 227] {
                let block = put(id, m).with_waterlogged(wet);
                for mask in 0..16u8 {
                    let neighbors = std::array::from_fn(|i| {
                        if mask & (1 << i) == 0 {
                            Block::Air
                        } else {
                            put(226, m ^ 7)
                        }
                    });
                    let target = shape::at(block, neighbors, false);
                    let collision = shape::at(block, neighbors, true);
                    for side in 0..4 {
                        let along = if side < 2 { 0 } else { 2 };
                        let towards = 2 - along;
                        let mut ray = [0.5; 3];
                        ray[along] = if side % 2 == 0 { 0.2 } else { 0.8 };
                        let lo = ray.map(|x| x - 0.05);
                        let hi = ray.map(|x| x + 0.05);
                        let blocked = id == 227 || mask & (1 << side) != 0;
                        assert_eq!(
                            collision
                                .parts()
                                .iter()
                                .any(|p| p.overlaps(lo.into(), hi.into())),
                            blocked
                        );
                        ray[towards] = -1.;
                        let mut dir = [0.; 3];
                        dir[towards] = 1.;
                        assert_eq!(
                            target
                                .parts()
                                .iter()
                                .any(|p| p.ray(ray.into(), dir.into(), 3.).is_some()),
                            blocked
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn all_neighbors_keep_the_pane_join_rule_through_both_source_states() {
    for &n in Block::ALL {
        let neighbors = [n; 4];
        let reference = shape::at(Block::WhiteStainedGlassPane, neighbors, false);
        for b in [Block::CopperBars, Block::WetWaxedWeatheredCopperBars] {
            assert_eq!(
                shape::at(b, neighbors, false).parts(),
                reference.parts(),
                "{n:?}"
            );
        }
    }
}

#[test]
fn copper_survey_looks_through_dry_bars_and_keeps_the_grate_finish() {
    let mut world = World::new(113);
    let mut atlas = Atlas::default();
    let mut map = 0;
    for below in [Block::Stone, Block::Grass] {
        world.set(4, 117, 4, below);
        let mut sample = |b| {
            world.set(4, 118, 4, b);
            let view = atlas.survey(&world, &mut map, [4, 4]);
            view[view.len() / 2]
        };
        let floor = sample(Block::Air);
        let water = sample(Block::Water);
        assert_ne!(floor, water);
        for m in 0..8 {
            let tint = sample(put(219, m));
            for wet in [false, true] {
                assert_eq!(
                    sample(put(226, m).with_waterlogged(wet)),
                    if wet { water } else { floor }
                );
                assert_eq!(sample(put(227, m).with_waterlogged(wet)), tint);
            }
        }
    }
}

#[test]
fn bars_and_grates_consume_the_right_pattern_finish_and_amount() {
    for start in [0, 3] {
        let mut g = CraftGrid::default();
        let mut expected = held(226, 0);
        expected.count = 16;
        g.slots[start..start + 6].fill(Some(Stack::one(605)));
        assert_eq!(g.result(false), None);
        assert_eq!(g.result(true), Some(expected));
        for n in start..start + 6 {
            g.slots[n] = Some(Stack::one(265));
            assert_eq!(g.result(true), None);
            g.slots[n] = Some(Stack::one(605));
        }
        assert_eq!(g.collect(true, &mut Inventory::default()), Some(expected));
        assert!(g.slots.iter().all(Option::is_none));
    }
    for m in 0..8 {
        let mut g = CraftGrid::default();
        let diamond = [1, 3, 5, 7];
        for slot in diamond {
            g.slots[slot] = Some(held(219, m));
        }
        let mut result = held(227, m);
        result.count = 4;
        assert_eq!(g.result(false), None);
        assert_eq!(g.result(true), Some(result));
        for slot in diamond {
            for other in 0..8 {
                if m == other {
                    continue;
                }
                g.slots[slot] = Some(held(219, other));
                assert_eq!(g.result(true), None);
            }
            g.slots[slot] = Some(held(219, m));
        }
        assert_eq!(g.collect(true, &mut Inventory::default()), Some(result));
        assert!(g.slots.iter().all(Option::is_none));
    }
}

use rustcraft_survival::{
    life::{Aim, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::player::{Player, body_contact};

const CELL: [i32; 3] = [16, 116, 0];
const AIM: Aim = Aim {
    feet: [16.5, 115., 2.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some(([16, 116, -1], CELL)),
    can_place: true,
};

#[test]
fn lattice_can_be_placed_in_a_source_or_a_stream_and_refilled_for_every_finish() {
    let mut w = World::new(71);
    let mut player = Player::in_world(&w);
    player.relocate(AIM.feet);
    player.pitch = -0.1;
    player.yaw = 0.;
    w.set(16, 116, -1, Block::Stone);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    for id in [226, 227] {
        for m in 0..8 {
            for mode in [Mode::Creative, Mode::Survival, Mode::Hardcore] {
                for old in [
                    Block::Air,
                    Block::Water,
                    Block::FlowingWater,
                    Block::FallingWater,
                ] {
                    let item = held(id, m);
                    w.set(16, 116, 0, old);
                    actor.mode = mode;
                    actor.pack.items.belt[0] = Some(item);
                    let target = placement::target(&mut w, &player, Some(item)).unwrap();
                    assert_eq!(target.hit, AIM.hit.unwrap());
                    assert!(target.clear_of(&player));
                    let mut other = player;
                    other.relocate([16.5, 115., 0.5]);
                    assert!(!target.clear_of(&other));
                    let aim = Aim {
                        direction: player.forward().into(),
                        ..AIM
                    };
                    let outcome = life.act_from(
                        &mut w,
                        &mut actor,
                        aim,
                        false,
                        Some(Command::Use),
                        Some(&player),
                    );
                    let expected = put(id, m).with_waterlogged(old == Block::Water);
                    assert_eq!(outcome.changed, Some(CELL));
                    assert_eq!(w.get(16, 116, 0), expected);
                    assert_eq!(
                        actor.pack.items.belt[0],
                        (mode == Mode::Creative).then_some(item)
                    );
                }
            }
            let dry = put(id, m);
            let wet = dry.with_waterlogged(true);
            w.set(16, 116, 0, wet);
            actor.mode = Mode::Survival;
            actor.pack.items.belt[0] = Some(Stack::one(325));
            let aim = Aim {
                hit: Some((CELL, [16, 116, 1])),
                ..AIM
            };
            for (block, bucket) in [(dry, 326), (wet, 325)] {
                life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert_eq!(w.get(16, 116, 0), block);
                assert_eq!(actor.pack.items.belt[0], Some(Stack::one(bucket)));
            }
        }
    }
}

#[test]
fn copper_lattice_water_contact_follows_accessible_space() {
    let mut w = World::new(86);
    for b in [
        Block::CopperBars,
        Block::WetCopperBars,
        Block::WetWaxedWeatheredCopperBars,
        Block::WhiteStainedGlassPaneWaterlogged,
        Block::WetMangroveRoots,
        Block::WetCopperGrate,
        Block::WetWaxedOxidizedCopperGrate,
    ] {
        w.set(16, 116, 0, b);
        let at = |w: &mut World, p| body_contact(p, 0.3, 1.8, |[x, y, z]| w.get(x, y, z));
        // The large body can rest on or against the solid profile.
        assert!(!at(&mut w, [16.5, 117., 0.5]).water);
        assert!(!at(&mut w, [15.7, 116., 0.5]).water);
        if matches!(b.launch_id(), 226 | 160) {
            // Only the toe enters this cell. The body misses the central post.
            let point = [15.9, 116., 0.5];
            let info = at(&mut w, point);
            assert_eq!(info.water, b.is_waterlogged());
            assert!(!at(&mut w, [15.9, 116.98, 0.5]).water);
            assert_eq!(info.breaks_fall(), b.is_waterlogged());
        }
    }
}

fn stream(b: Block, x: i32, down: bool) -> [Block; 5] {
    let mut w = World::new(118);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    // A chamber crossing a column seam, with either a floor or a shaft.
    for dx in -2i32..=2 {
        for z in -2i32..=2 {
            let d = dx.abs() + z.abs();
            w.set(x + dx, 114, z, Block::Stone);
            w.set(
                x + dx,
                115,
                z,
                if down && d == 0 {
                    Block::Air
                } else {
                    Block::Stone
                },
            );
            w.set(
                x + dx,
                116,
                z,
                if d > 1 || down && d > 0 {
                    Block::Stone
                } else {
                    Block::Air
                },
            );
        }
    }
    life.change(&mut w, [x, 116, 0], b);
    for _ in 0..20 {
        life.tick(&mut w, &[[x as f32 + 0.5, 117., 0.5]]);
        life.take_changes();
    }
    assert_eq!(w.get(x, 116, 0), b);
    [
        w.get(x - 1, 116, 0),
        w.get(x + 1, 116, 0),
        w.get(x, 116, -1),
        w.get(x, 116, 1),
        w.get(x, 115, 0),
    ]
}

#[test]
fn only_bars_release_water_grates_and_roots_keep_their_sources() {
    let mut failures = Vec::new();
    for x in [-17, 15] {
        for down in [false, true] {
            let inputs = [
                (Block::Water, true),
                (Block::WetMangroveRoots, false),
                (Block::WhiteStainedGlassPaneWaterlogged, true),
            ]
            .into_iter()
            .chain((0..8).flat_map(|m| {
                [
                    (put(226, m).with_waterlogged(true), true),
                    (put(227, m).with_waterlogged(true), false),
                ]
            }));
            for (source, open) in inputs {
                let result = stream(source, x, down);
                let actual = result.map(Block::is_water);
                let expected = std::array::from_fn(|i| open && (down == (i == 4)));
                if actual != expected {
                    failures.push((x, source, down, result));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} unintended flows or sealed channels: {failures:?}",
        failures.len()
    );
}

#[test]
fn copper_bars_gain_an_arm_only_when_the_turned_stair_grows_a_whole_face() {
    use Block::*;
    for x in [-17, 15] {
        let turn = [x, 116, 0];
        let post = [x + 1, 116, 0];
        let south = [x, 116, 1];
        let north = [x, 116, -1];
        for meta in 0..8 {
            for wet in [false, true] {
                let b = put(226, meta).with_waterlogged(wet);
                let before = |p| {
                    if p == turn {
                        BirchStairsNorth
                    } else if p == post {
                        b
                    } else {
                        Air
                    }
                };
                let corner = |p| {
                    if p == south {
                        StoneStairsEast
                    } else {
                        before(p)
                    }
                };
                let removed = |p| {
                    if p == north {
                        StoneStairsWest
                    } else {
                        corner(p)
                    }
                };
                let arm = Bounds {
                    min: [0, 0, 7],
                    max: [7, 16, 9],
                };
                for collision in [false, true] {
                    assert_eq!(
                        shape::resolve(b, post, collision, before).parts(),
                        expected(0)
                    );
                    assert_eq!(
                        shape::resolve(b, post, collision, corner).parts(),
                        expected(1)
                    );
                    assert_eq!(
                        shape::resolve(b, post, collision, removed).parts(),
                        expected(0)
                    );
                }
                let gain = shape::WallGrowth::project(south, StoneStairsEast, before);
                assert!(gain.blocked(south, |p, s| p == post && s.parts() == [arm]));
                assert!(!gain.blocked(south, |p, s| p == post
                    && s.parts().contains(&expected(0)[0])));
                let loss = shape::WallGrowth::project(north, StoneStairsWest, corner);
                assert!(!loss.blocked(north, |p, _| p == post));
            }
        }
    }
}

#[test]
fn walls_and_copper_bars_make_a_mutual_join_at_both_sides_of_each_seam() {
    let sides = [[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]];
    for (index, dir) in sides.into_iter().enumerate() {
        for x in [-16, 16] {
            let p = [x, 116, x];
            let q = std::array::from_fn(|i| p[i] + dir[i]);
            for b in [Block::CopperBars, Block::WetWaxedWeatheredCopperBars] {
                let read = |other, at| {
                    if at == p {
                        other
                    } else if at == q {
                        Block::WetCobblestoneWall
                    } else {
                        Block::Air
                    }
                };
                for collision in [false, true] {
                    let bars = shape::resolve(b, p, collision, |at| read(b, at));
                    assert_eq!(bars.parts(), expected(1 << index));
                    let wall = |other| {
                        shape::resolve(Block::WetCobblestoneWall, q, collision, |at| {
                            read(other, at)
                        })
                    };
                    assert_eq!(wall(b).parts(), wall(Block::IronBars).parts());
                    assert_ne!(wall(b).parts(), wall(Block::Air).parts());
                }
            }
        }
    }
}
