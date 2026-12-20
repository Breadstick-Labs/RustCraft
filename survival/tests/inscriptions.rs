use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, ItemSet, RECIPES, Stack, creative, item, labels, placement,
};
use rustcraft_voxel::{Block, wood};

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

fn grid(input: [Option<Stack>; 9]) -> CraftGrid {
    CraftGrid { slots: input }
}

#[test]
fn ordinary_and_suspended_recipes_require_every_matching_piece() {
    assert_eq!(
        RECIPES[29].output,
        Stack {
            count: 3,
            ..Stack::one(323)
        }
    );
    for k in wood::ALL {
        let m = u64::from(k.meta);
        let board = stack(5, m);
        let stripped = if m == 12 {
            stack(204, 1)
        } else {
            stack(151, m)
        };
        for id in [323, 600] {
            let suspended = id == 600;
            let out = Stack {
                id,
                meta: m,
                count: if suspended { 6 } else { 3 },
            };
            let mut slots = [Some(if suspended { stripped } else { board }); 9];
            if suspended {
                slots[..3].copy_from_slice(&[Some(Stack::one(214)), None, Some(Stack::one(214))]);
            } else {
                slots[6..].copy_from_slice(&[None, Some(Stack::one(280)), None]);
            }
            let recipes: Vec<_> = RECIPES.iter().filter(|r| r.output == out).collect();
            assert_eq!(recipes.len(), 1);
            let recipe = recipes[0];
            assert_eq!((recipe.width, recipe.height), (3, 3));
            let mut input = grid(slots);
            assert_eq!(input.result(false), None);
            assert_eq!(input.result(true), Some(out));
            for (i, slot) in slots.iter().enumerate() {
                if let Some(s) = slot {
                    assert_eq!(recipe.example(i).stack, *s);
                }
                let mut bad = slots;
                bad[i] = if slot.is_none() {
                    Some(Stack::one(280))
                } else {
                    None
                };
                // The two rows alone still make matching trapdoors.
                let other = (!suspended && i == 7).then_some(Stack {
                    id: 96,
                    meta: m,
                    count: 2,
                });
                assert_eq!(grid(bad).result(true), other, "missing {i}, {out:?}");
                if !matches!(slot,Some(s) if *s == board || *s == stripped) {
                    continue;
                }
                for other in 0..13 {
                    if other == m {
                        continue;
                    }
                    bad[i] = Some(if !suspended {
                        stack(5, other)
                    } else if other == 12 {
                        stack(204, 1)
                    } else {
                        stack(151, other)
                    });
                    assert_eq!(grid(bad).result(true), None, "wrong species {i}, {out:?}");
                }
            }
            let mut inventory = Inventory {
                belt: [Some(Stack { count: 16, ..out }); 9],
                bag: [Some(Stack { count: 16, ..out }); 27],
            };
            inventory.belt[0] = Some(Stack {
                count: 17 - out.count,
                ..out
            });
            let before = inventory.clone();
            assert_eq!(input.collect(true, &mut inventory), None);
            assert_eq!(before, inventory);
            assert_eq!(input.slots, slots);
            inventory.belt[0] = Some(Stack {
                count: 16 - out.count,
                ..out
            });
            assert_eq!(input.collect(true, &mut inventory), Some(out));
            assert_eq!(inventory.belt[0].unwrap().count, 16);
            assert!(input.slots.iter().all(Option::is_none));
        }
    }
}

#[test]
fn chains_require_two_nuggets_and_an_ingot_in_a_vertical_column() {
    let nugget = Some(Stack::one(452));
    let iron = Some(Stack::one(265));
    let chain = Some(Stack::one(214));
    for i in 0..9 {
        let mut input = CraftGrid::default();
        input.slots[i] = iron;
        let result = Some(Stack {
            count: 9,
            ..Stack::one(452)
        });
        assert_eq!(input.result(true), result);
        assert_eq!(
            input.result(false),
            if i % 3 < 2 && i < 6 { result } else { None }
        );
    }
    assert_eq!(grid([nugget; 9]).result(true), iron);
    for i in 0..3 {
        let mut input = CraftGrid::default();
        input.slots[i] = nugget;
        input.slots[3 + i] = iron;
        input.slots[6 + i] = nugget;
        assert_eq!(input.result(false), None);
        assert_eq!(input.result(true), chain);
        input.slots[3 + i] = Some(Stack::one(266));
        assert_eq!(input.result(true), None);
    }
    assert_eq!(
        grid([nugget, iron, nugget, None, None, None, None, None, None]).result(true),
        None
    );
}

#[test]
fn dye_free_pick_is_a_single_blank_of_the_right_kind() {
    let mut seen = 0;
    for &b in Block::ALL {
        let Some(sign) = b.sign() else { continue };
        seen += 1;
        let s = stack(sign.item(), sign.kind.into());
        assert_eq!(placement::pick(b), Some(s));
        assert!(s.valid());
        let suffix = if sign.mount.hanging() {
            "Hanging Sign"
        } else {
            "Sign"
        };
        let label = format!("{} {suffix}", b.wood_kind().unwrap().name);
        assert_eq!(labels::name(Some(s)), label);
        assert!(
            creative::search(&label)
                .any(|(_, a, l)| a.id == s.id && a.meta == s.meta && a.count == 16 && label == l)
        );
    }
    assert_eq!(seen, 1456);
    for id in [212, 213] {
        assert!(item(id).is_none());
    }
    for id in [63, 68] {
        assert_eq!(item(id).unwrap().limit, 64);
    }
}

#[test]
fn furnace_and_old_inventory_rules_respect_species_and_real_counts() {
    for (id, burn) in [(323, 200), (600, 800)] {
        for m in 0..13 {
            let one = stack(id, m);
            let full = Stack { count: 16, ..one };
            assert!(full.valid());
            assert!(!Stack { count: 17, ..one }.valid());
            assert_eq!(item(id).unwrap().limit, 16);
            assert_eq!(item(id).unwrap().fuel, burn);
            let ticks = if matches!(m, 10 | 11) { 0 } else { burn };
            assert_eq!(one.fuel_ticks(), ticks);
            let mut furnace = Furnace {
                input: Some(Stack {
                    count: 5,
                    ..Stack::one(4)
                }),
                fuel: Some(one),
                ..Default::default()
            };
            for _ in 0..805 {
                furnace.tick();
            }
            assert_eq!(furnace.output.map_or(0, |s| s.count), (ticks / 200) as u8);
            for s in [one, full] {
                let raw = serde_json::to_string(&s).unwrap();
                assert_eq!(raw.contains("material"), s != Stack::one(323));
                assert_eq!(serde_json::from_str::<Stack>(&raw).unwrap(), s);
                for items in [
                    ItemSet::Original,
                    ItemSet::Joinery,
                    ItemSet::Stillroom,
                    ItemSet::Switches,
                    ItemSet::Garden,
                    ItemSet::Hoppers,
                ] {
                    assert_eq!(items.allows(s), s == Stack::one(323));
                }
            }
        }
        for m in [13, 16, 255, u64::MAX] {
            assert!(!stack(id, m).valid());
            assert_eq!(stack(id, m).fuel_ticks(), 0);
        }
    }
    let oak = creative::PALETTE
        .iter()
        .position(|&s| s == (323, 0))
        .unwrap();
    for tier in [ItemSet::Switches, ItemSet::Garden, ItemSet::Hoppers] {
        assert_eq!(tier.palette(oak), Some(Stack::one(323)));
    }
    assert_eq!(ItemSet::Current.palette(oak).unwrap().count, 16);
}

#[path = "inscriptions/placement.rs"]
mod use_sign;

#[path = "inscriptions/panels.rs"]
mod panels;

#[test]
fn ink_crafts_one_black_dye_in_either_grid_without_overwriting_existing_stock() {
    let ink = Stack::one(601);
    let dye = Stack::one(351);
    assert_eq!(labels::name(Some(ink)), "Ink Sac");
    assert_eq!(labels::name(Some(dye)), "Black Dye");
    assert!(ink.valid());
    assert!(ItemSet::Current.allows(ink));
    for tier in [ItemSet::Switches, ItemSet::Garden, ItemSet::Hoppers] {
        assert!(!tier.allows(ink));
        assert!(tier.allows(dye));
    }
    assert_eq!(ink.fuel_ticks(), 0);
    assert!(!stack(601, 1).valid());
    assert!(!Stack { count: 65, ..ink }.valid());
    assert_eq!(serde_json::to_value(ink).unwrap()["meta"]["material"], 0);
    assert_eq!(serde_json::to_value(dye).unwrap()["meta"], 0);
    for table in [false, true] {
        for i in 0..9 {
            let mut slots = [None; 9];
            slots[i] = Some(Stack { count: 2, ..ink });
            let mut grid = grid(slots);
            if !table && (i % 3 == 2 || i >= 6) {
                assert_eq!(grid.result(false), None);
                continue;
            }
            assert_eq!(grid.result(table), Some(dye));
            let full = Some(Stack { count: 64, ..dye });
            let mut inv = Inventory {
                belt: [full; 9],
                bag: [full; 27],
            };
            let before = inv.clone();
            assert_eq!(grid.collect(table, &mut inv), None);
            assert_eq!(inv, before);
            assert_eq!(grid.slots, slots);
            inv.bag[26] = Some(Stack { count: 63, ..dye });
            assert_eq!(grid.collect(table, &mut inv), Some(dye));
            assert_eq!(grid.slots[i], Some(ink));
            assert_eq!(inv, before);
        }
    }
    let mut pair = [None; 9];
    pair[0] = Some(ink);
    pair[1] = Some(Stack::one(35));
    assert_eq!(grid(pair).result(false), None);
    pair[0] = Some(dye);
    assert_eq!(grid(pair).result(false), Some(stack(35, 15)));
}
