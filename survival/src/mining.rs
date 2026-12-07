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
    pub drop: Option<Stack>,
}

/// Time to harvest one block at 20 Hz. The caller keeps progress only while the same face is targeted.
pub fn harvest(block: u16, held: u16, underwater: bool, grounded: bool) -> Option<Harvest> {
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
        63 | 68 => (10, Tool::Axe, 0, 323),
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
        69 | 70 | 72 | 77 | 96 => (5, Tool::Hand, 0, block),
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
        116 => (50, Tool::Pick, 1, 116),
        117 => (5, Tool::Pick, 1, 379),
        _ => return None,
    };
    let (class, level, speed) = tool(held);
    let can_collect = tier == 0 || (class == preferred && level >= tier);
    let speed = if class != Tool::Hand && class == preferred {
        u32::from(speed)
    } else {
        1
    };
    let work = hardness as u32 * if can_collect { 3 } else { 10 };
    let penalty = if underwater { 5 } else { 1 } * if grounded { 1 } else { 5 };
    let ticks = (work * penalty).div_ceil(speed).max(1) as u16;
    let drop = (can_collect && drop != 0).then_some(Stack {
        id: drop,
        meta: if block == 21 { 4 } else { 0 },
        count: if block == 82 || matches!(block, 73 | 74) {
            4
        } else {
            1
        },
    });
    Some(Harvest { ticks, drop })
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
