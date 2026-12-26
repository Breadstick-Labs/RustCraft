use super::*;

fn stack(id: u16, meta: u64, count: u8) -> Stack {
    let mut item = Stack::one(id);
    item.meta = meta;
    item.count = count;
    item
}

fn buy(id: u16, amount: u8, emeralds: u8) -> TraderOffer {
    TraderOffer {
        cost: stack(id, 0, amount),
        goods: stack(388, 0, emeralds),
        stock: 2,
        sold_out: false,
    }
}

fn sell(id: u16, meta: u64, amount: u8, emeralds: u8, stock: u8) -> TraderOffer {
    TraderOffer {
        cost: stack(388, 0, emeralds),
        goods: stack(id, meta, amount),
        stock,
        sold_out: false,
    }
}

// Draw only the requested prefix of a shuffle. Keep the three pools
// independent and their order stable across saves and network peers. A
// change to any pool or its size needs migration of existing usage counts.
fn select<const N: usize>(id: u64, slot: usize) -> usize {
    let mut choices: [usize; N] = std::array::from_fn(|i| i);
    for i in 0..=slot {
        let draw = mix(id ^ (N as u64) << 32 ^ (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        choices.swap(i, i + (draw % (N - i) as u64) as usize);
    }
    choices[slot]
}

pub(super) fn quote(id: u64, slot: usize) -> TraderOffer {
    match slot {
        0..=1 => match select::<6>(id, slot) {
            0 => buy(373, 1, 1),
            1 => buy(335, 1, 2),
            2 => buy(326, 1, 2),
            3 => buy(376, 1, 3),
            4 => buy(660, 4, 1),
            _ => buy(4099, 1, 1),
        },
        2..=3 => match select::<16>(id, slot - 2) {
            wood @ 0..=9 => sell(17, wood as u64, 8, 1, 4),
            10 => sell(4171, 0, 1, 1, 6),
            11 => sell(4172, 0, 1, 6, 6),
            12 => sell(289, 0, 4, 1, 2),
            13 => sell(184, 0, 3, 3, 6),
            14 => sell(373, 4104, 1, 5, 1),
            _ => {
                let draw = mix(id ^ 0x006d_696e_6572);
                let level = 5 + (draw % 15) as u8;
                let mut item = sell(257, 0, 1, 1 + level, 1);
                if let Some(enchants) = crate::enchant::roll(257, level, mix(draw)) {
                    item.goods.enchant(enchants);
                }
                item
            }
        },
        _ => common(select::<80>(id, slot - 4)),
    }
}

fn common(choice: usize) -> TraderOffer {
    match choice {
        0..=15 => {
            let dye = Stack::dye(choice as u8).unwrap();
            sell(dye.id, dye.meta, 3, 1, 12)
        }
        16..=25 => sell(6, (choice - 16) as u64, 1, 5, 8),
        26..=30 => sell(216, (choice - 26) as u64, 1, 3, 8),
        31..=42 => {
            let flower = (choice - 31) as u64;
            let stock = match flower {
                2 => 8,
                5 => 7,
                _ => 12,
            };
            sell(250, flower, 1, if flower == 4 { 2 } else { 1 }, stock)
        }
        43..=44 => sell([519, 522][choice - 43], 0, 1, 3, 4),
        45..=47 => sell([4281, 89, 4387][choice - 45], 0, 1, 2, 5),
        48 => sell(341, 0, 1, 4, 5),
        49 => sell(691, 0, 1, 5, 5),
        50 => sell(31, 2, 1, 1, 12),
        51 => sell(338, 0, 1, 1, 8),
        52 => sell(86, 0, 1, 1, 4),
        53..=54 => sell([4279, 4188][choice - 53], 0, 1, 3, 12),
        55 => sell(81, 0, 1, 3, 8),
        56..=62 => sell(
            [37, 295, 684, 361, 362, 4199, 4197][choice - 56],
            0,
            1,
            1,
            12,
        ),
        63 => sell(4306, 0, 1, 1, 7),
        64..=67 => sell([106, 190, 39, 40][choice - 64], 0, 3, 1, 4),
        68 => sell(111, 0, 5, 1, 2),
        69..=75 => sell(
            [200, 4252, 4249, 4388, 182, 186, 187][choice - 69],
            0,
            2,
            1,
            5,
        ),
        76 => sell(12, 0, 8, 1, 8),
        77 => sell(163, 0, 4, 1, 6),
        78 => sell(4304, 0, 3, 1, 12),
        _ => sell(421, 0, 1, 1, 5),
    }
}
