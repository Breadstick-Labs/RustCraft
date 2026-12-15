use crate::{Stack, item};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Hand,
    Pick,
    Axe,
    Shovel,
    Shears,
}

fn tool(id: u16) -> (Tool, u8, u16) {
    match id {
        270 => (Tool::Pick, 1, 2),
        274 => (Tool::Pick, 2, 4),
        257 => (Tool::Pick, 3, 6),
        278 => (Tool::Pick, 4, 8),
        285 => (Tool::Pick, 1, 12),
        271 => (Tool::Axe, 1, 2),
        275 => (Tool::Axe, 2, 4),
        258 => (Tool::Axe, 3, 6),
        279 => (Tool::Axe, 4, 8),
        286 => (Tool::Axe, 1, 12),
        269 => (Tool::Shovel, 1, 2),
        273 => (Tool::Shovel, 2, 4),
        256 => (Tool::Shovel, 3, 6),
        277 => (Tool::Shovel, 4, 8),
        284 => (Tool::Shovel, 1, 12),
        359 => (Tool::Shears, 1, 15),
        _ => (Tool::Hand, 0, 1),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Harvest {
    pub ticks: u16,
    /// Base stack before state, random yield and enchantments are applied.
    pub drop: Option<Stack>,
}

/// Time to harvest one block at 20 Hz under constant conditions.
pub fn harvest(block: u16, held: u16, underwater: bool, grounded: bool) -> Option<Harvest> {
    let rate = digging(block, held, 0, underwater, grounded)?;
    Some(Harvest {
        ticks: rate.required.div_ceil(rate.per_tick).max(1) as u16,
        drop: rate.drop,
    })
}

pub(crate) struct Digging {
    pub required: u32,
    pub per_tick: u32,
    pub drop: Option<Stack>,
    pub harvestable: bool,
}

pub(crate) fn digging(
    block: u16,
    held: u16,
    efficiency: u8,
    underwater: bool,
    grounded: bool,
) -> Option<Digging> {
    // Hardness in tenths, preferred tool, required material tier and ordinary drop.
    let (hardness, preferred, tier, drop) = match block {
        0 | 7..=11 | 90 | 119 | 120 => return None,
        1 => (15, Tool::Pick, 1, 4),
        2 => (6, Tool::Shovel, 0, 3),
        3 => (5, Tool::Shovel, 0, 3),
        4 => (20, Tool::Pick, 1, 4),
        5 => (20, Tool::Axe, 0, 5),
        12 => (5, Tool::Shovel, 0, 12),
        13 => (6, Tool::Shovel, 0, 13),
        14 => (30, Tool::Pick, 3, 14),
        15 => (30, Tool::Pick, 2, 15),
        16 => (30, Tool::Pick, 1, 263),
        17 => (20, Tool::Axe, 0, 17),
        18 => (2, Tool::Shears, 0, if held == 359 { 18 } else { 0 }),
        20 => (3, Tool::Hand, 0, 0),
        21 => (30, Tool::Pick, 2, 351),
        24 => (8, Tool::Pick, 1, 24),
        35 => (8, Tool::Shears, 0, 35),
        6 | 31 | 32 | 37..=40 | 59 | 104 | 105 | 83 => (
            0,
            Tool::Hand,
            0,
            match block {
                31 | 59 => 295,
                104 => 361,
                105 => 362,
                83 => 338,
                other => other,
            },
        ),
        60 => (6, Tool::Shovel, 0, 3),
        80 => (2, Tool::Shovel, 1, 332),
        81 => (4, Tool::Hand, 0, 81),
        86 => (10, Tool::Axe, 0, 86),
        103 => (10, Tool::Axe, 0, 360),
        110 => (6, Tool::Shovel, 0, 3),
        97 => (8, Tool::Pick, 0, 0),
        98 => (15, Tool::Pick, 1, 98),
        47 => (15, Tool::Axe, 0, 340),
        48 => (20, Tool::Pick, 1, 48),
        85 => (20, Tool::Axe, 0, 85),
        27 | 28 | 66 => (7, Tool::Pick, 0, block),
        23 => (35, Tool::Pick, 1, 23),
        25 => (8, Tool::Axe, 0, 25),
        29 | 33 => (5, Tool::Pick, 0, block),
        55 => (0, Tool::Hand, 0, 331),
        64 => (30, Tool::Axe, 0, 324),
        71 => (50, Tool::Pick, 1, 330),
        69 | 77 => (5, Tool::Hand, 0, block),
        70 => (5, Tool::Pick, 1, block),
        72 => (5, Tool::Axe, 0, block),
        96 => (30, Tool::Axe, 0, block),
        75 | 76 => (0, Tool::Hand, 0, 76),
        93 | 94 => (0, Tool::Hand, 0, 356),
        46 => (0, Tool::Hand, 0, 46),
        49 => (500, Tool::Pick, 4, 49),
        50 => (0, Tool::Hand, 0, 50),
        54 => (25, Tool::Axe, 0, 54),
        56 => (30, Tool::Pick, 3, 264),
        58 => (25, Tool::Axe, 0, 58),
        61 | 62 => (35, Tool::Pick, 1, 61),
        73 | 74 => (30, Tool::Pick, 3, 331),
        79 => (5, Tool::Pick, 0, 0),
        82 => (6, Tool::Shovel, 0, 337),
        87 => (4, Tool::Pick, 1, 87),
        88 => (5, Tool::Shovel, 0, 88),
        112..=114 => (20, Tool::Pick, 1, block),
        115 => (0, Tool::Hand, 0, 372),
        19 => (6, Tool::Hand, 0, 19),
        22 => (30, Tool::Pick, 2, 22),
        26 => (2, Tool::Hand, 0, 355),
        30 => (40, Tool::Shears, 1, 287),
        41 => (30, Tool::Pick, 3, 41),
        42 | 101 => (50, Tool::Pick, if block == 42 { 2 } else { 1 }, block),
        43 | 44 => (20, Tool::Pick, 1, 44),
        45 | 67 | 108 => (20, Tool::Pick, 1, block),
        109 => (15, Tool::Pick, 1, block),
        51 => (0, Tool::Hand, 0, 0),
        92 => (5, Tool::Hand, 0, 0),
        52 => (50, Tool::Pick, 1, 0),
        53 | 84 | 107 => (20, Tool::Axe, 0, block),
        57 => (50, Tool::Pick, 3, 57),
        63 | 68 => (10, Tool::Axe, 0, 323),
        65 => (4, Tool::Axe, 0, 65),
        78 => (1, Tool::Shovel, 1, 332),
        89 => (3, Tool::Hand, 0, 348),
        91 => (10, Tool::Axe, 0, 91),
        95 => (0, Tool::Hand, 0, 0),
        99 | 100 => (2, Tool::Axe, 0, if block == 99 { 39 } else { 40 }),
        102 => (3, Tool::Hand, 0, 0),
        106 => (2, Tool::Shears, 0, if held == 359 { 106 } else { 0 }),
        111 => (0, Tool::Hand, 0, 111),
        118 => (20, Tool::Pick, 1, 380),
        121 => (30, Tool::Pick, 1, 121),
        122 => (30, Tool::Hand, 0, 122),
        123 => (8, Tool::Pick, 0, 123),
        124 => (0, Tool::Hand, 0, 124),
        125 => (12, Tool::Axe, 0, 125),
        126 | 127 => (8, Tool::Hand, 0, block),
        116 => (50, Tool::Pick, 1, 116),
        117 => (5, Tool::Pick, 1, 379),
        _ => return None,
    };
    let (class, level, speed) = tool(held);
    let sword_web = block == 30 && matches!(held, 267 | 268 | 272 | 276 | 283);
    let can_collect = sword_web || tier == 0 || (class == preferred && level >= tier);
    let mut speed = if sword_web {
        15
    } else if class == Tool::Shears && block == 35 {
        5
    } else if class != Tool::Hand && class == preferred {
        u32::from(speed)
    } else {
        1
    };
    // Multiply both sides by 25 so the two independent one-fifth
    // penalties never round away a tick, even midway through a swing.
    if efficiency != 0 && speed > 1 {
        speed += 1 + u32::from(efficiency).pow(2);
    }
    let required = hardness as u32 * if can_collect { 3 } else { 10 } * 25;
    let per_tick = speed * if underwater { 1 } else { 5 } * if grounded { 5 } else { 1 };
    let drop = (can_collect && drop != 0).then_some(Stack {
        id: drop,
        meta: if block == 21 { 4 } else { 0 },
        count: match block {
            21 | 73 | 74 | 80 | 82 => 4,
            47 | 103 => 3,
            43 | 89 => 2,
            _ => 1,
        },
    });
    Some(Digging {
        required,
        per_tick,
        drop,
        harvestable: can_collect,
    })
}

/// Only implements used for digging and melee wear out from these actions.
/// Other durable items (armor, bows, fishing rods) have their own wear rules.
pub fn contact_wear(id: u16, mining: bool) -> u16 {
    match id {
        267 | 268 | 272 | 276 | 283 => {
            if mining {
                2
            } else {
                1
            }
        }
        256..=258 | 269..=271 | 273..=275 | 277..=279 | 284..=286 => {
            if mining {
                1
            } else {
                2
            }
        }
        359 if mining => 1,
        _ => 0,
    }
}

pub fn wear_tool(slot: &mut Option<Stack>, amount: u16) {
    if let Some(s) = slot
        && let Some(def) = item(s.id)
        && def.wear > 0
        && def.limit == 1
    {
        s.meta = s.meta.saturating_add(u64::from(amount));
        if s.damage() > def.wear {
            *slot = None;
        }
    }
}

#[test]
fn efficiency_adds_to_preferred_tool_speed_before_rounding() {
    let rate = digging(1, 278, 3, false, true).unwrap();
    assert_eq!(rate.required.div_ceil(rate.per_tick), 3); // ceil(45 / (8 + 10))
    let wrong_tool = digging(1, 277, 3, false, true).unwrap();
    assert_eq!(wrong_tool.required.div_ceil(wrong_tool.per_tick), 150);
}
