use rustcraft_survival::{
    CraftGrid, Inventory, RECIPES, Stack, creative,
    enchant::{self, Enchantments},
    item, labels,
    life::horses::{Armor, TackSlot},
    wear_tool,
};

// Decimal dye codes in wool order. Dye colors run from black to white.
const COLORS: [u32; 16] = [
    16_383_998, 16_351_261, 13_061_821, 3_847_130, 16_701_501, 8_439_583, 15_961_002, 4_673_362,
    10_329_495, 1_481_884, 8_991_416, 3_949_738, 8_606_770, 6_192_150, 11_546_150, 1_908_001,
];

fn dye(color: u8) -> Stack {
    Stack::dye(color).unwrap()
}

fn leather(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(512)
    }
}

fn pigment(meta: u8) -> u32 {
    COLORS[15 - meta as usize]
}

// A floating point oracle, independent of the integer implementation.
fn blended(codes: &[u32]) -> u64 {
    let mut max_total = 0.;
    let mut sum = [0f64; 3];
    for c in codes {
        let [_, r, g, b] = c.to_be_bytes();
        max_total += f64::from(r.max(g).max(b));
        for (s, c) in sum.iter_mut().zip([r, g, b]) {
            *s += f64::from(c);
        }
    }
    let peak = sum.into_iter().fold(0., f64::max);
    let [r, g, b] = sum.map(|v| (v * max_total / peak / codes.len() as f64 + 1e-10).round() as u8);
    u64::from(u32::from_be_bytes([0, r, g, b])) + 1
}

#[test]
fn six_single_items_keep_their_identity_and_ignore_wear_and_enchantments() {
    let found = creative::search("Horse Armor").collect::<Vec<_>>();
    assert_eq!(found.len(), 6);
    for (id, name) in [
        (512, "Leather"),
        (513, "Copper"),
        (417, "Iron"),
        (418, "Golden"),
        (419, "Diamond"),
        (514, "Netherite"),
    ] {
        let label = format!("{name} Horse Armor");
        let def = item(id).unwrap();
        let s = Stack::one(id);
        assert_eq!((def.limit, def.wear, def.fuel), (1, 0, 0));
        assert_eq!(def.name, label);
        assert!(s.valid());
        assert_eq!(TackSlot::accepts(s), Some(TackSlot::Armor));
        assert_eq!(labels::name(Some(s)), label);
        assert_eq!(labels::durability(s), None);
        assert_eq!(
            found
                .iter()
                .filter(|(_, stack, text)| *stack == s && *text == label)
                .count(),
            1
        );
        assert!(enchant::roll(id, 30, 11).is_none());
        let mut inv = Inventory::default();
        let pair = Stack { count: 2, ..s };
        assert_eq!(inv.insert(pair), Some(pair));
        assert_eq!(inv, Inventory::default());
        assert_eq!(inv.insert_bulk(pair), None);
        assert_eq!(inv.belt[..2], [Some(s); 2]);
        wear_tool(&mut inv.belt[0], u16::MAX);
        assert_eq!(inv.belt[0], Some(s));
        let copy: Inventory = serde_json::from_slice(&serde_json::to_vec(&inv).unwrap()).unwrap();
        assert_eq!(copy, inv);
        let saved = Stack { meta: 1, ..s };
        assert_eq!(saved.valid(), id == 512);
        for bad in [
            Stack { count: 0, ..s },
            Stack { count: 2, ..s },
            Stack {
                meta: 0x100_0001,
                ..s
            },
            Stack {
                meta: u64::MAX,
                ..s
            },
        ] {
            assert!(!bad.valid());
            assert_eq!(TackSlot::accepts(bad), None);
        }
    }
    let mut old_tool = Stack {
        meta: 9,
        ..Stack::one(267)
    };
    old_tool.enchant(Enchantments(64));
    assert_eq!((old_tool.damage(), old_tool.spells().0), (9, 64));
}

#[test]
fn seven_leathers_make_only_the_shaped_result_and_consume_one_per_slot() {
    assert_eq!(
        RECIPES
            .iter()
            .filter(|r| Armor::from_item(r.output.id).is_some())
            .count(),
        1
    );
    for mask in 0..512 {
        let mut grid = CraftGrid::default();
        for (index, slot) in grid.slots.iter_mut().enumerate() {
            if mask & (1 << index) != 0 {
                *slot = Some(Stack {
                    count: 2,
                    ..Stack::one(334)
                });
            }
        }
        let exact = mask == 0b101_111_101;
        assert_ne!(grid.result(false), Some(leather(0)));
        assert_eq!(grid.result(true) == Some(leather(0)), exact);
        if exact {
            assert_eq!(
                grid.collect(true, &mut Inventory::default()),
                Some(leather(0))
            );
            for s in grid.slots.iter().flatten() {
                assert_eq!(*s, Stack::one(334));
            }
        }
    }
}

#[test]
fn every_single_color_and_every_ordered_pair_matches_the_java_formula() {
    for i in 0..16 {
        let mut g = CraftGrid::default();
        g.slots[3] = Some(leather(0));
        g.slots[0] = Some(dye(i));
        let first = g.result(false).unwrap();
        assert_eq!(first, leather(u64::from(pigment(i)) + 1));
        assert_eq!(
            labels::name(Some(first)),
            format!("Leather Horse Armor #{:06X}", pigment(i))
        );
        for j in 0..16 {
            let expected = leather(blended(&[pigment(i), pigment(j)]));
            let mut pair = g.clone();
            pair.slots[4] = Some(dye(j));
            assert_eq!(pair.result(false), Some(expected));
            let mut again = CraftGrid::default();
            again.slots[0] = Some(first);
            again.slots[1] = Some(dye(j));
            assert_eq!(again.result(false), Some(expected));
            assert_eq!(again.result(true), pair.result(true));
        }
    }
}

#[test]
fn mixed_slots_preserve_full_rgb_and_only_consume_on_a_complete_transfer() {
    let mut g = CraftGrid::default();
    g.slots[8] = Some(leather(0));
    for (i, slot) in g.slots.iter_mut().enumerate().take(8) {
        *slot = Some(Stack {
            count: 64,
            ..dye(i as u8)
        });
    }
    let expected = leather(blended(&(0..8).map(pigment).collect::<Vec<_>>()));
    let full = Some(Stack {
        count: 64,
        ..Stack::one(4)
    });
    let mut inv = Inventory {
        bag: [full; 27],
        belt: [full; 9],
    };
    let before = g.slots;
    assert_eq!(g.result(false), None);
    assert_eq!(g.result(true), Some(expected));
    assert_eq!(g.collect(true, &mut inv), None);
    assert_eq!(g.slots, before);
    inv.bag[26] = None;
    assert_eq!(g.collect(true, &mut inv), Some(expected));
    assert_eq!(inv.bag[26], Some(expected));
    assert_eq!(g.slots[8], None);
    assert!(g.slots.iter().flatten().all(|s| s.count == 63));
    for meta in [1, 8191, 8192, 0xffffff, 0x1000000, expected.meta] {
        let mut s = leather(meta);
        assert!(s.valid());
        assert_eq!(s.spells(), Enchantments::default());
        assert_eq!(s.damage(), 0);
        s.enchant(Enchantments(0x8123));
        assert_eq!(s.meta, meta);
        assert_eq!(labels::durability(s), None);
        let saved: Stack = serde_json::from_slice(&serde_json::to_vec(&s).unwrap()).unwrap();
        assert_eq!(saved, s);
    }
}

#[test]
fn dyes_reject_malformed_metadata_duplicates_metals_and_unrelated_inputs() {
    for invalid in [
        leather(1),
        Stack::one(417),
        Stack::one(5),
        Stack {
            meta: 15,
            ..Stack::one(351)
        },
        Stack {
            meta: 16,
            ..Stack::one(351)
        },
        Stack {
            meta: 1 << 32,
            ..Stack::one(351)
        },
        Stack {
            meta: u64::MAX,
            ..Stack::one(351)
        },
        Stack { meta: 1, ..dye(15) },
        Stack { count: 0, ..dye(1) },
        Stack {
            count: 65,
            ..dye(1)
        },
    ] {
        let mut g = CraftGrid::default();
        g.slots[0] = Some(leather(0));
        g.slots[1] = Some(dye(1));
        g.slots[3] = Some(invalid);
        let before = g.slots;
        assert_eq!(g.collect(false, &mut Inventory::default()), None);
        assert_eq!(g.slots, before);
    }
    for invalid in [
        leather(0x1000001),
        leather(u64::MAX),
        Stack::one(513),
        Stack::one(514),
        Stack::one(419),
        Stack::one(417),
        Stack::one(418),
    ] {
        let mut g = CraftGrid::default();
        g.slots[0] = Some(invalid);
        g.slots[1] = Some(dye(1));
        assert!(g.result(true).is_none());
    }
}

#[test]
fn load_rejects_out_of_range_colors_and_stack_counts_before_play() {
    for id in [512, 513, 417, 418, 419, 514] {
        for meta in [0, 1, 0x100_0000, 0x100_0001, u64::MAX] {
            for count in [0, 1, 2, 64] {
                let stack = Stack { id, meta, count };
                let valid = count == 1 && (meta == 0 || (id == 512 && meta <= 0x100_0000));
                let mut inv = Inventory::default();
                inv.belt[8] = Some(stack);
                assert_eq!(
                    serde_json::from_slice::<Inventory>(&serde_json::to_vec(&inv).unwrap()).is_ok(),
                    valid
                );
            }
        }
    }
}
