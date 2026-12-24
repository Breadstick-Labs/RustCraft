//! Exercise actual structure cells. Keep assertions about stacks separate
//! from the materials around a cache or the route used to reach it.
use super::*;
use crate::environment::Chest;
use rustcraft_voxel::{ChestSource, ChunkPos};

const SITES: [(u64, Cell, ChestSource); 3] = [
    (77, [-2401, 38, 2684], ChestSource::Dungeon),
    (7, [4720, 39, 4736], ChestSource::Mine),
    (
        3144300456010380447,
        [-385, 25, 702],
        ChestSource::Stronghold,
    ),
];

// The tall generator puts this gallery below sea level and below Y=0.
const TALL_SITES: [(u64, Cell, ChestSource); 3] = [
    SITES[0],
    (7, [4720, -25, 4736], ChestSource::Mine),
    SITES[2],
];

fn restart(w: &mut World, life: &mut Life) {
    let mut data = vec![];
    w.snapshot().write_to(&mut data).unwrap();
    *w = World::from_bytes(&data).unwrap();
    *life = reload(life);
}

fn pristine(w: &mut World, p: Cell) -> Chest {
    let mut control = Life::default();
    assert!(control.open_storage(w, p));
    *control.chest(p).unwrap()
}

fn aim([x, y, z]: Cell) -> Aim {
    Aim {
        feet: [x as f32 + 0.5, y as f32 - 1., z as f32 + 3.5],
        hit: Some(([x, y, z], [x, y, z + 1])),
        ..AIM
    }
}

fn command(life: &mut Life, w: &mut World, a: &mut Explorer, p: Cell, c: Command) {
    life.act(w, a, aim(p), false, Some(c));
}

#[test]
fn first_open_uses_the_saved_generator_and_keeps_existing_inventories() {
    for generator in [
        Generator::Launch,
        Generator::Millwater,
        Generator::Riverbanks,
        Generator::Uplands,
        Generator::EmeraldHighlands,
        Generator::MasonVillages,
        Generator::Woodlands,
        Generator::Quarry,
        Generator::Bamboo,
    ] {
        for (seed, p, source) in SITES {
            let mut w = World::with_generator(seed, generator);
            let [x, y, z] = p;
            assert_eq!(w.chest_source(p), Some(source));
            let expected = pristine(&mut w, p);
            // Fixed slots from these unedited seeds guard the original
            // pools, quantities and coordinate-dependent roll sequence.
            let baseline: &[(usize, u16, u8)] = match source {
                ChestSource::Landmark(_) => unreachable!("legacy fixture"),
                ChestSource::Dungeon => &[(8, 287, 2), (15, 331, 3), (21, 513, 1), (25, 329, 1)],
                ChestSource::Mine => &[(1, 265, 5), (6, 66, 8), (15, 266, 2), (18, 265, 4)],
                ChestSource::Stronghold => &[(2, 265, 1), (16, 260, 2), (20, 266, 1), (26, 297, 1)],
            };
            let stacks = expected.iter().flatten().count();
            assert_eq!(stacks, baseline.len());
            for &(slot, id, count) in baseline {
                assert_eq!(
                    expected[slot],
                    Some(Stack {
                        count,
                        ..Stack::one(id)
                    })
                );
            }
            for b in [
                Block::Planks,
                Block::MossyCobblestone,
                Block::StoneBricks,
                Block::Air,
            ] {
                let mut life = Life::legacy();
                w.set(x, y - 1, z, b);
                w.unload(ChunkPos::at(x, z));
                restart(&mut w, &mut life);
                assert_eq!(w.generator(), generator);
                assert_eq!(w.chest_source(p), Some(source));
                assert!(life.open_storage(&mut w, p));
                assert_eq!(life.chest(p), Some(&expected));
                // Cached legacy data is authoritative, even when the
                // original stacks were rolled by a different build.
                let mut old = [None; 27];
                old[6] = Some(Stack::one(4));
                life.environment.chests.insert(p, old);
                restart(&mut w, &mut life);
                assert!(life.open_storage(&mut w, p));
                assert_eq!(life.chest(p), Some(&old));
            }
            record(
                "site_source",
                format!("{generator:?}/{source:?}"),
                json!({"floors":4,"stacks":stacks,"preserved":true}),
            );
        }
    }
}

#[test]
fn both_lids_must_be_clear_before_access_to_preserved_site_loot() {
    for (seed, p, source) in TALL_SITES {
        for (side, dx, dz) in [
            ("west", -1, 0),
            ("east", 1, 0),
            ("north", 0, -1),
            ("south", 0, 1),
        ] {
            for first in ["site", "placed"] {
                let (mut w, mut life, mut a) = (
                    World::with_generator(seed, Generator::Trials),
                    Life::default(),
                    Explorer::default(),
                );
                assert_eq!(w.chest_source(p), Some(source));
                let loot = pristine(&mut w, p);
                let [x, y, z] = p;
                let q = [x + dx, y, z + dz];
                w.set(q[0], y, q[2], Block::Air);
                let below = [q[0], y - 1, q[2]];
                w.set(q[0], y - 1, q[2], Block::Stone);
                a.pack.items.belt[0] = Some(Stack::one(54));
                let place = Aim {
                    hit: Some((below, q)),
                    can_place: true,
                    // Place alongside, with the site first in viewer order.
                    direction: if dx != 0 { [0., 0., -1.] } else { [1., 0., 0.] },
                    ..aim(q)
                };
                assert_eq!(
                    life.act(&mut w, &mut a, place, false, Some(Command::Use))
                        .changed,
                    Some(q)
                );
                assert!(a.pack.items.belt[0].is_none());
                w.set(x, y - 1, z, Block::Air);
                w.set(q[0], y + 1, q[2], Block::Air);
                let (clicked, far) = if first == "site" { (p, q) } else { (q, p) };
                w.set(far[0], y + 1, far[2], Block::Stone);
                restart(&mut w, &mut life);
                command(&mut life, &mut w, &mut a, clicked, Command::Use);
                assert!(matches!(a.station, Station::Closed));
                // Joining edits the site cell, so the original generator loot is
                // captured before the write and still inaccessible under a lid.
                assert_eq!(life.chest(p), Some(&loot));
                assert!(life.chest(q).is_none());
                w.set(far[0], y + 1, far[2], Block::Glass);
                command(&mut life, &mut w, &mut a, clicked, Command::Use);
                assert!(matches!(a.station,Station::Chest(at) if at==clicked));
                assert_eq!(life.open_chest(&a), Some(OpenChest::Block(p.min(q))));
                let base = if p < q { 0 } else { 27 };
                let mut slots = vec![None; 54];
                slots[base..base + 27].copy_from_slice(&loot);
                for at in [p, q] {
                    assert_eq!(life.chest_view(at).unwrap(), slots);
                }
                let index = slots.iter().position(Option::is_some).unwrap();
                w.set(far[0], y + 1, far[2], Block::Stone);
                command(
                    &mut life,
                    &mut w,
                    &mut a,
                    clicked,
                    Command::QuickMove(Slot::Chest(index as u8)),
                );
                assert!(matches!(a.station, Station::Closed));
                assert_eq!(life.chest_view(p).unwrap(), slots);
                assert!(life.change(&mut w, q, Block::Air));
                w.set(x, y + 1, z, Block::Air);
                restart(&mut w, &mut life);
                assert!(life.open_storage(&mut w, p));
                assert_eq!(life.chest_view(p).unwrap(), loot);
                assert!(life.entities.is_empty());
                record(
                    "site_pair",
                    format!("{source:?}/{side}/{first}"),
                    json!({"offset":base,"slots":slots.len(),"remaining":life.chest_view(p).unwrap().len()}),
                );
            }
        }
    }
}

fn stacks(life: &Life) -> Vec<Stack> {
    let mut v: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect();
    v.sort_unstable_by_key(|s| (s.id, s.meta, s.count));
    v
}

#[test]
fn destroying_a_chest_before_or_after_opening_spills_only_its_remaining_contents() {
    for (seed, p, source) in TALL_SITES {
        for action in ["mine", "world"] {
            for state in ["sealed", "partial", "empty", "replacement"] {
                let (mut w, mut life) = (
                    World::with_generator(seed, Generator::Trials),
                    Life::default(),
                );
                assert_eq!(w.chest_source(p), Some(source));
                let mut expected = pristine(&mut w, p);
                if source == ChestSource::Mine {
                    let loot: Vec<_> = expected
                        .iter()
                        .enumerate()
                        .filter_map(|(i, item)| item.map(|s| (i, s.id, s.meta, s.count)))
                        .collect();
                    assert_eq!(
                        loot,
                        [
                            (10, 297, 0, 2),
                            (12, 66, 0, 7),
                            (20, 257, 0, 1),
                            (21, 351, 4, 4),
                            (24, 331, 0, 2),
                        ]
                    );
                }
                let [x, y, z] = p;
                w.set(x, y - 1, z, Block::Stone);
                match state {
                    "partial" | "empty" => {
                        assert!(life.open_storage(&mut w, p));
                        let index = expected.iter().position(Option::is_some).unwrap();
                        expected[index] = None;
                        if state == "empty" {
                            expected.fill(None);
                        }
                        life.environment.chests.insert(p, expected);
                    }
                    "replacement" => {
                        // Persisted terrain with a Chest override but no
                        // cached inventory must never generate new loot.
                        w.set(x, y, z, Block::Air);
                        w.set(x, y, z, Block::Chest);
                        expected.fill(None);
                    }
                    _ => {}
                }
                w.set(x, y + 1, z, Block::Stone);
                restart(&mut w, &mut life);
                assert!(!life.open_storage(&mut w, p));
                let mut contents: Vec<_> = expected.into_iter().flatten().collect();
                let spilled = contents.len();
                if action == "mine" {
                    contents.push(Stack::one(54));
                    let mut a = Explorer::default();
                    for _ in 0..200 {
                        if life.act(&mut w, &mut a, aim(p), true, None).changed == Some(p) {
                            break;
                        }
                    }
                } else {
                    // Measure the same TNT crater with an empty replacement.
                    // Its drops include the block itself and surrounding rubble.
                    let mut data = vec![];
                    w.snapshot().write_to(&mut data).unwrap();
                    let mut control = World::from_bytes(&data).unwrap();
                    control.set(x, y, z, Block::Air);
                    control.set(x, y, z, Block::Chest);
                    assert_eq!(control.chest_source(p), None);
                    let mut empty = Life::default();
                    let crater = empty.machines.detonate(&mut control, p, 4, 0);
                    empty.apply_blast(&mut control, crater);
                    let rubble = stacks(&empty);
                    assert_eq!(
                        rubble
                            .iter()
                            .filter(|s| s.id == 54)
                            .copied()
                            .collect::<Vec<_>>(),
                        [Stack::one(54)]
                    );
                    contents.extend(rubble);
                    let removal = life.machines.detonate(&mut w, p, 4, 0);
                    life.apply_blast(&mut w, removal);
                }
                assert_eq!(at(&mut w, p), Block::Air);
                assert!(life.chest(p).is_none());
                contents.sort_unstable_by_key(|s| (s.id, s.meta, s.count));
                assert_eq!(stacks(&life), contents);
                restart(&mut w, &mut life);
                life.reconcile_cell(&mut w, p);
                assert!(life.change(&mut w, p, Block::Chest));
                w.set(x, y + 1, z, Block::Air);
                restart(&mut w, &mut life);
                assert_eq!(w.chest_source(p), None);
                assert!(life.open_storage(&mut w, p));
                assert_eq!(life.chest(p), Some(&[None; 27]));
                assert_eq!(stacks(&life), contents);
                record(
                    "site_removal",
                    format!("{source:?}/{action}/{state}"),
                    json!({"spilled":spilled,"drops":contents.len(),"replacement":0}),
                );
            }
        }
    }
}

#[test]
fn structure_overlap_preserves_the_author_of_each_surviving_chest() {
    // The pre-landmark generator permits overlaps. Preserve their loot on reload.
    // At one seam a gallery roof replaces the dungeon floor. Elsewhere
    // a gallery writes over the chest or two rooms share a wall.
    for (case, seed, p, source) in [
        ("floor", 15901, [31, 38, 33], Some(ChestSource::Dungeon)),
        ("overwrite", 17451, [128, 39, 78], Some(ChestSource::Mine)),
        ("corridor", 98, [48, 23, 72], None),
        ("north", 17884, [47, 22, 207], Some(ChestSource::Mine)),
        ("south", 17884, [47, 22, 208], Some(ChestSource::Dungeon)),
    ] {
        let mut w = World::with_generator(seed, Generator::Apiaries);
        let [x, y, z] = p;
        assert_eq!(w.chest_source(p), source);
        if case == "floor" {
            assert_eq!(w.get(x, y - 1, z), Block::Planks);
        }
        let mut life = Life::default();
        w.set(x, y - 1, z, Block::Air);
        restart(&mut w, &mut life);
        let slots = if let Some(source) = source {
            assert!(life.open_storage(&mut w, p));
            let mut expected = Life::default();
            expected.prepare_chest(seed, w.generator(), p, Some(source));
            assert_eq!(life.chest(p), expected.chest(p));
            let len = life.chest_view(p).unwrap().len();
            assert_eq!(len, if seed == 17884 { 54 } else { 27 });
            len
        } else {
            assert_ne!(at(&mut w, p), Block::Chest);
            assert!(!life.open_storage(&mut w, p));
            assert!(life.chest(p).is_none());
            0
        };
        record("site_overlap", case, json!({"slots":slots,"seed":seed}));
    }
}

#[test]
fn ambiguous_legacy_rows_cannot_be_opened_from_an_endpoint() {
    let (seed, p, _) = SITES[0];
    let [x, y, z] = p;
    let mut w = World::with_generator(seed, Generator::Trials);
    let mut life = Life::default();
    for dx in [-1, 1] {
        w.set(x + dx, y, z, Block::Chest);
        w.set(x + dx, y + 1, z, Block::Air);
    }
    restart(&mut w, &mut life);
    for dx in -1..=1 {
        assert!(!life.open_storage(&mut w, [x + dx, y, z]));
        assert!(life.environment.chests.is_empty());
    }
    assert!(life.change(&mut w, [x + 1, y, z], Block::Air));
    assert!(life.open_storage(&mut w, p));
    assert_eq!(life.chest_view(p).unwrap().len(), 54);
}

#[test]
fn removing_one_locked_generated_half_preserves_the_other_unopened() {
    for (first, other) in [(207, 208), (208, 207)] {
        let mut w = World::with_generator(17884, Generator::Apiaries);
        let mut life = Life::default();
        let p = [47, 22, first];
        let q = [47, 22, other];
        let mut spilled: Vec<_> = pristine(&mut w, p).into_iter().flatten().collect();
        spilled.sort_unstable_by_key(|s| (s.id, s.meta, s.count));
        let kept = pristine(&mut w, q);
        w.set(47, 23, first, Block::Stone);
        assert!(!life.open_storage(&mut w, q));
        assert!(life.change(&mut w, p, Block::Air));
        assert_eq!(stacks(&life), spilled);
        assert!(life.chest(q).is_none());
        restart(&mut w, &mut life);
        assert!(life.open_storage(&mut w, q));
        assert_eq!(life.chest_view(q).unwrap(), kept);
        assert_eq!(stacks(&life), spilled);
    }
}

#[test]
fn nearby_generated_chests_spill_at_their_own_cells_only() {
    // These rooms intersect but the two chests are separated by one cell.
    // One terrain update removes both. Replacing one must not suppress or
    // duplicate the inventory at the other position.
    let seed = 15134388120368328942;
    let first = [4555, 18, 4925];
    let other = [4555, 18, 4927];
    for replace in [false, true] {
        let (mut w, mut life) = (
            World::with_generator(seed, Generator::Apiaries),
            Life::default(),
        );
        let first_loot = pristine(&mut w, first);
        let other_loot = pristine(&mut w, other);
        if replace {
            w.set(4555, 18, 4925, Block::Air);
            w.set(4555, 18, 4925, Block::Chest);
        }
        let removal = life.machines.detonate(&mut w, first, 4, 0);
        life.apply_blast(&mut w, removal);
        restart(&mut w, &mut life);
        for (p, contents) in [
            (first, if replace { [None; 27] } else { first_loot }),
            (other, other_loot),
        ] {
            assert_eq!(at(&mut w, p), Block::Air);
            assert!(life.chest(p).is_none());
            let actual: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if cell(e.at) == p => Some(s),
                    _ => None,
                })
                .collect();
            // TNT pools identical block drops at the first broken chest.
            // Stored items must still spill separately at the original cells.
            let mut expected: Vec<_> = contents.into_iter().flatten().collect();
            if p == first {
                expected.push(Stack {
                    count: 2,
                    ..Stack::one(54)
                });
            }
            assert_eq!(actual, expected);
        }
    }
}

#[test]
fn new_landmark_loot_is_persistent_and_does_not_restock_on_replacement() {
    use rustcraft_voxel::structures::{Kind, preview};
    for kind in [
        Kind::Village,
        Kind::Shipwreck,
        Kind::AncientCity,
        Kind::BastionRemnant,
        Kind::EndCity,
    ] {
        let view = preview(kind);
        let mut w = World::with_generator(view.seed, kind.generator());
        let mut life = Life::default();
        let [a, b, c] = view.origin;
        let ([x, y, z], _) = view
            .blocks
            .into_iter()
            .find(|(_, m)| m.launch_id() == Block::Chest.launch_id())
            .unwrap();
        let pos = [a + x, b + y, c + z];
        assert!(life.open_storage(&mut w, pos), "{kind:?} {pos:?}");
        let items = pristine(&mut w, pos);
        assert!(items.iter().any(Option::is_some));
        restart(&mut w, &mut life);
        assert_eq!(life.chest(pos), Some(&items));
        assert!(life.change(&mut w, pos, Block::Air));
        assert!(life.change(&mut w, pos, Block::Chest));
        restart(&mut w, &mut life);
        assert_eq!(w.chest_source(pos), None);
        assert!(life.open_storage(&mut w, pos));
        assert_eq!(life.chest(pos), Some(&[None; 27]));
    }
}

const TOWER: Cell = [-655, 79, 149];

#[test]
fn ominous_outpost_view_is_lazy_and_replacement_is_not_an_original() {
    let mut w = World::with_generator(3905553, Generator::CopperVeins);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let feet = aim(TOWER).feet;
    a.mode = Mode::Creative;
    let flag = Stack::ominous_banner();
    assert!(l.furnishings.view_in(&w, feet, &a).banners.is_empty());
    assert_eq!(w.loaded_count(), 0);
    command(&mut l, &mut w, &mut a, TOWER, Command::PickBlock);
    assert_eq!(a.pack.items.belt[0].take(), Some(flag));
    let loaded = w.loaded_count();
    let view = l.furnishings.view_in(&w, feet, &a);
    assert_eq!(view.banners.len(), 8);
    assert!(view.banners.values().all(|&s| s == flag));
    assert_eq!(w.loaded_count(), loaded);
    assert!(l.furnishings.banners.is_empty());
    assert_eq!(w.edited_block(TOWER), None);
    let pos = rustcraft_voxel::ChunkPos::at(TOWER[0], TOWER[2]);
    let column = w.loaded(pos).unwrap().clone();
    w.unload(pos);
    assert_eq!(w.site_banners_near(TOWER, 32).count(), 0);
    assert!(l.furnishings.view_in(&w, feet, &a).banners.is_empty());
    w.install(pos, column);
    assert_eq!(l.furnishings.view_in(&w, feet, &a).banners, view.banners);
    for axis in 0..3 {
        for delta in [-33, -32, 32, 33] {
            let mut p = TOWER;
            p[axis] += delta;
            let present = w.site_banners_near(p, 32).any(|(q, _)| q == TOWER);
            assert_eq!(present, delta.abs() == 32);
        }
    }
    restart(&mut w, &mut l);
    a.mode = Mode::Survival;
    for _ in 0..30 {
        if l.act(&mut w, &mut a, aim(TOWER), true, None).changed == Some(TOWER) {
            break;
        }
    }
    assert_eq!(stacks(&l), [flag]);
    assert_eq!(at(&mut w, TOWER), Block::Air);
    let plain = Stack::one(4257);
    a.pack.items.belt[0] = Some(plain);
    let use_aim = Aim {
        hit: Some(([-654, 79, 149], TOWER)),
        can_place: true,
        ..aim(TOWER)
    };
    assert_eq!(
        l.act(&mut w, &mut a, use_aim, false, Some(Command::Use))
            .changed,
        Some(TOWER)
    );
    restart(&mut w, &mut l);
    assert_eq!(at(&mut w, TOWER), Block::WhiteWallBannerW);
    assert!(w.site_banner(TOWER).is_none());
    assert_eq!(l.furnishings.view_in(&w, feet, &a).banners.len(), 7);
    a.mode = Mode::Creative;
    command(&mut l, &mut w, &mut a, TOWER, Command::PickBlock);
    assert_eq!(a.pack.items.belt[0], Some(plain));
    assert_eq!(stacks(&l), [flag]);
}

#[test]
fn ominous_outpost_design_survives_indirect_first_touch() {
    let flag = Stack::ominous_banner();
    for route in ["support", "piston", "push support", "blast"] {
        let mut w = World::with_generator(3905553, Generator::CopperVeins);
        let mut l = Life::default();
        match route {
            "support" => {
                assert!(l.environment.set(&mut w, 5, [-654, 79, 149], Block::Air));
                for t in 6..=7 {
                    l.environment.tick(&mut w, t, &[aim(TOWER).feet]);
                }
                l.release_detached(&mut w);
            }
            "blast" => {
                let blast = l.machines.detonate(&mut w, TOWER, 2, 0);
                assert!(blast.site_banners.contains_key(&TOWER));
                l.apply_blast(&mut w, blast);
            }
            _ => {
                let x = if route == "piston" { -655 } else { -654 };
                w.set(x, 79, 150, Block::Air);
                for (z, b) in [(148, Block::StickyPiston), (147, Block::Lever)] {
                    w.set(x, 79, z, b);
                    l.machines
                        .edit(&mut w, [x, 79, z], [0., 0., 1.], [0, -1, 0]);
                }
                assert!(l.machines.interact(&mut w, [x, 79, 147], 0));
                l.step_machines(&mut w, &[]);
            }
        }
        if route == "piston" {
            assert_eq!(
                w.site_banner(TOWER),
                Some(rustcraft_voxel::BannerDesign::Outpost)
            );
            assert!(stacks(&l).is_empty());
            continue;
        }
        assert!(w.site_banner(TOWER).is_none(), "{route}");
        assert!(l.furnishings.banners.is_empty());
        assert_eq!(
            stacks(&l)
                .iter()
                .filter(|s| s.id == flag.id)
                .copied()
                .collect::<Vec<_>>(),
            [flag],
            "{route}"
        );
    }
}

#[test]
fn end_city_banners_keep_both_chevrons_only_on_original_mounts() {
    let mut w = World::with_generator(3905553, Generator::FurnishedEnd);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let p = [-940, 88, -1200];
    let support = [-939, 88, -1200];
    let plain = Stack::one(4259);
    let weave = |s, motif| crate::stations::preview([s, Stack::one(351)], motif).unwrap();
    let first = weave(plain, 25);
    let design = weave(first, 24);
    assert_eq!(
        design.banner_layers().collect::<Vec<_>>(),
        [(25, 15), (24, 15)]
    );
    assert_eq!(design.wash_banner(), Some(first));
    let view = |l: &Life, w: &World, a: &Explorer| l.furnishings.view_in(w, aim(p).feet, a).banners;
    assert!(view(&l, &w, &a).is_empty());
    assert_eq!(at(&mut w, p), Block::MagentaWallBannerW);
    at(&mut w, [-938, 88, -1202]);
    let flags = view(&l, &w, &a);
    assert_eq!(flags.len(), 8);
    assert!(flags.values().all(|&s| s == design));
    assert!(l.furnishings.banners.is_empty());
    assert_eq!(w.edited_block(p), None);
    restart(&mut w, &mut l);
    a.mode = Mode::Creative;
    command(&mut l, &mut w, &mut a, p, Command::PickBlock);
    assert_eq!(a.pack.items.belt[0].take(), Some(design));
    a.mode = Mode::Survival;
    for _ in 0..30 {
        if l.act(&mut w, &mut a, aim(p), true, None).changed == Some(p) {
            break;
        }
    }
    assert_eq!(stacks(&l), [design]);
    assert_eq!(at(&mut w, p), Block::Air);
    a.pack.items.belt[0] = Some(plain);
    let use_aim = Aim {
        hit: Some((support, p)),
        can_place: true,
        ..aim(p)
    };
    assert_eq!(
        l.act(&mut w, &mut a, use_aim, false, Some(Command::Use))
            .changed,
        Some(p)
    );
    restart(&mut w, &mut l);
    assert_eq!(at(&mut w, p), Block::MagentaWallBannerW);
    assert!(!view(&l, &w, &a).contains_key(&p));
    a.mode = Mode::Creative;
    command(&mut l, &mut w, &mut a, p, Command::PickBlock);
    assert_eq!(a.pack.items.belt[0], Some(plain));
    assert!(l.environment.set(&mut w, 5, support, Block::Air));
    for t in 6..=7 {
        l.environment.tick(&mut w, t, &[aim(p).feet]);
    }
    l.release_detached(&mut w);
    assert_eq!(stacks(&l), [plain, design]);
}

#[test]
fn end_city_banners_survive_indirect_first_touch() {
    use rustcraft_voxel::BannerDesign;
    let p = [-940, 88, -1200];
    let design = Stack::site_banner(BannerDesign::EndCity);
    for blast in [false, true] {
        let mut w = World::with_generator(3905553, Generator::FurnishedEnd);
        let mut l = Life::default();
        if blast {
            let event = l.machines.detonate(&mut w, p, 2, 0);
            assert_eq!(event.site_banners.get(&p), Some(&BannerDesign::EndCity));
            l.apply_blast(&mut w, event);
        } else {
            assert!(l.environment.set(&mut w, 5, [-939, 88, -1200], Block::Air));
            for t in 6..=7 {
                l.environment.tick(&mut w, t, &[aim(p).feet]);
            }
            l.release_detached(&mut w);
        }
        restart(&mut w, &mut l);
        assert_eq!(at(&mut w, p), Block::Air);
        let flags: Vec<_> = stacks(&l)
            .into_iter()
            .filter(|s| s.id == design.id)
            .collect();
        assert_eq!(flags, [design]);
    }
}
