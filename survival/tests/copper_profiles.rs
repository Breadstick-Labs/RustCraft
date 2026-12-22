//! A copper finish belongs to the material. A slab or stair keeps its physical state.
use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack, creative,
    life::{Aim, Command, Explorer, Life, Station},
    placement,
    stonecutting::{Cut, Target, choices},
};
use rustcraft_voxel::{Block, World, lighting, machines::Instrument};

fn stack(id: u16, meta: u64, count: u8) -> Stack {
    Stack { id, meta, count }
}

fn pose(id: u16, m: u64, index: u8) -> Block {
    let base = placement::block(stack(id, m, 1)).expect("registered copper shape");
    if id == 224 {
        let slab = base.slab().unwrap();
        [
            slab.lower,
            slab.upper,
            slab.double,
            slab.lower.with_waterlogged(true),
            slab.upper.with_waterlogged(true),
        ][index as usize]
    } else {
        base.stair()
            .unwrap()
            .block(index % 4, index & 4 != 0, index & 8 != 0)
    }
}

#[test]
fn all_physical_forms_keep_their_portable_finish_during_age_changes_and_saves() {
    let mut w = World::new(22);
    let mut cells = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (id, count) in [(224, 5), (225, 16)] {
        for m in 0..8 {
            let held = stack(id, m, 1);
            assert!(held.valid() && ItemSet::Current.allows(held));
            assert!(!ItemSet::GlowSquid.allows(held));
            assert_eq!(
                creative::PALETTE
                    .iter()
                    .filter(|&&(i, n)| i == id && u64::from(n) == m)
                    .count(),
                1
            );
            let text = serde_json::to_value(held).unwrap();
            assert_eq!(text["meta"]["material"], m);
            assert_eq!(serde_json::from_value::<Stack>(text).unwrap(), held);
            let source = placement::block(stack(220, m, 1)).unwrap();
            for number in 0..count {
                let b = pose(id, m, number);
                assert!(seen.insert(b.state_id()));
                assert_eq!(placement::pick(b), Some(held));
                assert_eq!(b.copper(), source.copper());
                assert_eq!(b.patina(), source.patina());
                assert_eq!(b.can_oxidize(), m < 3);
                assert_eq!(b.ticks_randomly(), source.ticks_randomly());
                assert_eq!(Instrument::above(b), Instrument::above(source));
                let wet = if id == 224 {
                    number >= 3
                } else {
                    number & 8 != 0
                };
                assert_eq!(b.is_waterlogged(), wet);
                assert_eq!(
                    lighting::opacity(b),
                    if wet {
                        3
                    } else if b.is_double_slab() {
                        15
                    } else {
                        0
                    }
                );
                if b.is_double_slab() {
                    assert_eq!(b.with_waterlogged(true), b);
                }
                for target in 0..8 {
                    let finish = placement::block(stack(219, target, 1))
                        .unwrap()
                        .patina()
                        .unwrap();
                    assert_eq!(b.with_patina(finish), Some(pose(id, target, number)));
                }
                for x in [-17, -16, -1, 0, 15, 16] {
                    let z = seen.len() as i32 - 84;
                    w.set(x, 113, z, b);
                    cells.push((x, z, b));
                }
            }
        }
        for v in [8, 9, 15, 16, 255, u64::MAX] {
            let held = stack(id, v, 1);
            assert!(
                !held.valid() && placement::block(held).is_none() && choices(held).next().is_none()
            );
        }
    }
    assert_eq!(seen.len(), 168);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut loaded = World::from_bytes(&bytes).unwrap();
    for (x, z, b) in cells {
        assert_eq!(loaded.get(x, 113, z), b);
    }
}

#[test]
fn corners_are_derived_from_the_matching_half_even_when_the_neighbor_is_another_material() {
    let control = Block::CobbleStairs.stair().unwrap();
    let mut total = 0;
    for m in 0..8 {
        for index in 0..16 {
            let b = pose(225, m, index);
            let base = b.stair().unwrap();
            let plain = base.quadrants([Block::Air; 4]);
            assert_eq!(plain.count_ones(), 2);
            let mut turns = std::collections::BTreeSet::from([plain]);
            for (end, n) in [(0, 1), (2, 3)] {
                for side in [1, 3] {
                    let turn = (base.facing + side) % 4;
                    let site = [2, 1, 3, 0][(base.facing ^ end) as usize];
                    let mut neighbors = [Block::Air; 4];
                    neighbors[site] = control.block(turn, base.upper, !base.wet);
                    let corner = base.quadrants(neighbors);
                    assert_eq!(corner.count_ones(), n);
                    assert!(turns.insert(corner));
                    for age in 0..8 {
                        let neighbor = pose(225, age, index).stair().unwrap();
                        neighbors[site] = neighbor.block(turn, base.upper, base.wet);
                        assert_eq!(base.quadrants(neighbors), corner);
                        neighbors[site] = neighbor.block(turn, !base.upper, base.wet);
                        assert_eq!(base.quadrants(neighbors), plain);
                    }
                }
            }
            assert_eq!(turns.len(), 5);
            total += turns.len();
        }
    }
    assert_eq!(total, 640);
}

#[test]
fn two_stacked_matching_slabs_complete_one_chiseled_piece() {
    for m in 0..8 {
        for pos in 0..6 {
            for n in 0..8 {
                let mut grid = CraftGrid::default();
                grid.slots[pos] = Some(stack(224, m, 2));
                grid.slots[pos + 3] = Some(stack(224, n, 2));
                let result = (m == n).then_some(stack(220, 8 + m, 1));
                assert_eq!(grid.result(true), result);
                assert_eq!(grid.result(false), result.filter(|_| pos < 2));
                let before = grid.slots;
                let mut bag = Inventory::default();
                assert_eq!(grid.collect(true, &mut bag), result);
                if m == n {
                    assert_eq!(grid.slots[pos], Some(stack(224, m, 1)));
                    assert_eq!(grid.slots[pos + 3], Some(stack(224, m, 1)));
                    assert_eq!(grid.collect(true, &mut bag), result);
                    assert_eq!(grid.result(true), None);
                } else {
                    assert_eq!(grid.slots, before);
                }
            }
        }
        let mut horizontal = CraftGrid::default();
        horizontal.slots[0] = Some(stack(224, m, 1));
        horizontal.slots[1] = Some(stack(224, m, 1));
        assert_eq!(horizontal.result(true), None);
    }
}

#[test]
fn mixed_age_cut_ingredients_never_cross_profiles_and_a_comb_seals_one_unit() {
    for m in 0..8 {
        let source = stack(220, m, 1);
        for (id, n, slots) in [
            (224, 6, &[0, 1, 2][..]),
            (224, 6, &[3, 4, 5][..]),
            (224, 6, &[6, 7, 8][..]),
            (225, 4, &[0, 3, 4, 6, 7, 8][..]),
            (225, 4, &[2, 4, 5, 6, 7, 8][..]),
        ] {
            let mut g = CraftGrid::default();
            for &j in slots {
                g.slots[j] = Some(source);
            }
            assert_eq!(g.result(true), Some(stack(id, m, n)));
            assert_eq!(g.result(false), None);
            for &j in slots {
                for other in 0..16 {
                    if m != other {
                        g.slots[j] = Some(stack(220, other, 1));
                        assert_eq!(g.result(true), None);
                    }
                }
                g.slots[j] = Some(source);
            }
        }
        for id in [224, 225, 226, 227] {
            for x in 0..9 {
                for y in 0..9 {
                    if x == y {
                        continue;
                    }
                    let mut g = CraftGrid::default();
                    g.slots[x] = Some(stack(id, m, 2));
                    g.slots[y] = Some(Stack::one(603));
                    let expected = (m < 4).then(|| stack(id, m + 4, 1));
                    assert_eq!(g.result(true), expected);
                    assert_eq!(g.collect(true, &mut Inventory::default()), expected);
                    assert_eq!(g.slots[x], Some(stack(id, m, if m < 4 { 1 } else { 2 })));
                    assert_eq!(g.slots[y], (m >= 4).then_some(Stack::one(603)));
                }
            }
        }
    }
}

const SITE: [i32; 3] = [15, 116, -2];
const HIT: Aim = Aim {
    feet: [15.5, 115., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((SITE, [15, 116, -1])),
    can_place: false,
};

#[test]
fn cutter_quick_move_respects_whole_yields_up_to_512_and_old_recipes() {
    let mut w = World::new(35);
    let mut life = Life::default();
    w.set(SITE[0], SITE[1], SITE[2], Block::Stonecutter);
    for m in 0..8 {
        for (input_id, y1, y2) in [(219, 8, 4), (220, 2, 1)] {
            let from = stack(input_id, m, 64);
            let mut expected = if input_id == 219 {
                vec![stack(220, m, 4), stack(220, m + 8, 4)]
            } else {
                vec![stack(220, m + 8, 1)]
            };
            let mut products = vec![stack(224, m, y1), stack(225, m, y2)];
            if input_id == 219 {
                products.push(stack(227, m, 4));
            }
            expected.extend(products.iter().copied());
            assert_eq!(choices(from).collect::<Vec<_>>(), expected);
            for result in products {
                let rate = u32::from(result.count);
                for room in [
                    0, 1, 7, 8, 9, 63, 64, 65, 247, 248, 249, 252, 255, 256, 257, 503, 504, 505,
                    511, 512, 513,
                ] {
                    let mut user = Explorer::default();
                    life.act(&mut w, &mut user, HIT, false, Some(Command::Use));
                    assert_eq!(user.station, Station::Stonecutter(SITE));
                    user.pack.grid.slots[0] = Some(from);
                    let filled = Some(stack(3, 0, 64));
                    user.pack.items.belt.fill(filled);
                    user.pack.items.bag.fill(filled);
                    for j in 0..room / 64 {
                        user.pack.items.bag[j as usize] = None;
                    }
                    let residual = (room % 64) as u8;
                    let carried = if residual == 0 { 0 } else { 64 - residual };
                    if carried > 0 {
                        user.pack.items.belt[1] = Some(Stack {
                            count: carried,
                            ..result
                        });
                    }
                    let take = |result| {
                        Command::Cut(Cut {
                            station: SITE,
                            input: from,
                            result,
                            target: Target::Inventory,
                        })
                    };
                    for bad in [
                        Stack {
                            meta: m ^ 1,
                            ..result
                        },
                        Stack {
                            count: result.count + 1,
                            ..result
                        },
                    ] {
                        life.act(&mut w, &mut user, HIT, false, Some(take(bad)));
                        assert_eq!(user.pack.grid.slots[0], Some(from));
                        assert!(user.journal.made.is_empty());
                    }
                    life.act(&mut w, &mut user, HIT, false, Some(take(result)));
                    let spent = (room / rate).min(64);
                    let made = spent * rate;
                    let left = 64 - spent as u8;
                    assert_eq!(
                        user.pack.grid.slots[0],
                        (left > 0).then_some(Stack {
                            count: left,
                            ..from
                        })
                    );
                    let received = user
                        .pack
                        .items
                        .belt
                        .iter()
                        .chain(&user.pack.items.bag)
                        .flatten()
                        .filter(|s| s.id == result.id && s.meta == result.meta)
                        .map(|s| u32::from(s.count))
                        .sum::<u32>();
                    assert_eq!(received, made + u32::from(carried));
                    assert_eq!(
                        user.journal.made.get(&result.id).copied().unwrap_or(0),
                        made
                    );
                    let done = user.pack.items.clone();
                    life.act(&mut w, &mut user, HIT, false, Some(take(result)));
                    assert_eq!(user.pack.items, done);
                    assert_eq!(
                        user.journal.made.get(&result.id).copied().unwrap_or(0),
                        made
                    );
                }
            }
        }
    }
}

#[test]
fn finishing_an_installed_shape_preserves_the_layer_direction_source_and_stack() {
    use rustcraft_survival::{life::FieldAction, progress::Mode};
    let mut w = World::new(917);
    for (id, count) in [(224, 5), (225, 16)] {
        for number in 0..count {
            for mode in [Mode::Survival, Mode::Creative] {
                let mut user = Explorer::default();
                user.mode = mode;
                let mut life = Life::default();
                let [x, y, z] = SITE;
                let bare = pose(id, 3, number);
                let sealed = pose(id, 7, number);
                w.set(x, y, z, bare);
                user.pack.items.belt[0] = Some(stack(603, 0, 2));
                for pass in 0..2 {
                    let result = life.act(&mut w, &mut user, HIT, false, Some(Command::Use));
                    assert_eq!(result.changed, (pass == 0).then_some(SITE));
                    assert_eq!(result.field_action, (pass == 0).then_some(FieldAction::Wax));
                    assert_eq!(w.get(x, y, z), sealed);
                    let remaining = if mode == Mode::Creative { 2 } else { 1 };
                    assert_eq!(user.pack.items.belt[0], Some(stack(603, 0, remaining)));
                }
                user.pack.items.belt[0] = Some(Stack::one(271));
                user.item_set = ItemSet::GlowSquid;
                let old = life.act(&mut w, &mut user, HIT, false, Some(Command::Use));
                assert!(old.changed.is_none() && old.field_action.is_none());
                assert_eq!(w.get(x, y, z), sealed);
                user.item_set = ItemSet::Current;
                for (step, m) in [3, 2, 1, 0, 0].into_iter().enumerate() {
                    let result = life.act(&mut w, &mut user, HIT, false, Some(Command::Use));
                    assert_eq!(result.changed, (step < 4).then_some(SITE));
                    assert_eq!(
                        result.field_action,
                        match step {
                            0 => Some(FieldAction::RemoveWax),
                            4 => None,
                            _ => Some(FieldAction::Scrape),
                        }
                    );
                    assert_eq!(w.get(x, y, z), pose(id, m, number));
                    let wear = if mode == Mode::Creative {
                        0
                    } else {
                        (step + 1).min(4) as u16
                    };
                    assert_eq!(user.pack.items.belt[0].unwrap().damage(), wear);
                }
            }
        }
    }
}

#[test]
fn changing_age_after_an_unload_keeps_all_profiles_intact() {
    use rustcraft_survival::environment::Environment;
    use rustcraft_voxel::ChunkPos;
    // These inhabited sections are sampled at these ticks for seed 57.
    for (x, z, t) in [(-17, 15, 12073), (15, -1, 4502), (16, 0, 4397)] {
        let mut w = World::new(57);
        let mut env = Environment::default();
        let at = [x as f32 + 0.5, 114., z as f32 + 0.5];
        let pos = ChunkPos::at(x, z);
        for (id, count) in [(224, 5), (225, 16)] {
            for number in 0..count {
                for m in 0..8 {
                    let placed = pose(id, m, number);
                    w.set(x, 114, z, placed);
                    w.set(x, 115, z, Block::Stone);
                    w.unload(pos);
                    assert!(w.loaded(pos).is_none());
                    w.column(pos);
                    env.tick(&mut w, t, &[]);
                    assert_eq!(w.get(x, 114, z), placed);
                    env.tick(&mut w, t, &[at, at]);
                    let next = if m < 3 { m + 1 } else { m };
                    assert_eq!(w.get(x, 114, z), pose(id, next, number), "{placed:?}");
                }
            }
        }
    }
}
