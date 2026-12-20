mod yields;
use crate::{Stack, item};
pub(crate) use yields::HarvestRoll;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Hand,
    Pick,
    Axe,
    Shovel,
    Hoe,
    Shears,
}

pub(crate) fn axe(id: u16) -> bool {
    tool(id).0 == Tool::Axe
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
        290 => (Tool::Hoe, 1, 2),
        291 => (Tool::Hoe, 2, 4),
        292 => (Tool::Hoe, 3, 6),
        293 => (Tool::Hoe, 4, 8),
        294 => (Tool::Hoe, 1, 12),
        359 => (Tool::Shears, 1, 15),
        _ => (Tool::Hand, 0, 1),
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Harvest {
    pub ticks: u32,
    /// Base stack before state, random yield and enchantments are applied.
    pub drop: Option<Stack>,
}

/// Time to harvest one block at 20 Hz under constant conditions.
pub fn harvest(block: u16, held: u16, underwater: bool, grounded: bool) -> Option<Harvest> {
    harvest_state(
        rustcraft_voxel::Block::from_launch_id(block)?,
        held,
        underwater,
        grounded,
    )
}

/// Variant-specific hardness and portable drops require the placed state.
pub(crate) fn harvest_state(
    material: rustcraft_voxel::Block,
    held: u16,
    underwater: bool,
    grounded: bool,
) -> Option<Harvest> {
    let rate = digging_state(material, held, 0, underwater, grounded)?;
    Some(Harvest {
        ticks: rate.threshold().div_ceil(rate.per_tick).max(1),
        drop: rate.drop,
    })
}

pub(crate) struct Digging {
    pub required: u32,
    pub per_tick: u32,
    pub drop: Option<Stack>,
    pub harvestable: bool,
}

impl Digging {
    /// Keep progress in work units so a change of footing preserves the swing.
    /// On an exact tick boundary the single-precision damage fraction can fall
    /// just short of one (e.g. bare hands on brick at 200 ticks). Compare in
    /// double precision so rounding the product cannot erase the shortfall.
    pub fn threshold(&self) -> u32 {
        if self.required == 0 || !self.required.is_multiple_of(self.per_tick) {
            return self.required;
        }
        let divisor = if self.harvestable { 30. } else { 100. };
        let hardness = self.required as f32 / (50. * divisor);
        let damage = (self.per_tick as f32 / 50.) / hardness / divisor;
        let ticks = self.required / self.per_tick;
        self.required + u32::from(f64::from(damage) * f64::from(ticks) < 1.)
    }
}

pub(crate) fn digging_state(
    material: rustcraft_voxel::Block,
    held: u16,
    efficiency: u8,
    underwater: bool,
    grounded: bool,
) -> Option<Digging> {
    use rustcraft_voxel::Block;
    let block = material.launch_id();
    // Hardness in hundredths, preferred tool, required material tier and ordinary drop.
    let (hardness, preferred, tier, drop) = match block {
        0 | 7..=11 | 90 | 119 | 120 => return None,
        1 => (150, Tool::Pick, 1, 4),
        2 => (60, Tool::Shovel, 0, 3),
        3 => (50, Tool::Shovel, 0, 3),
        4 => (200, Tool::Pick, 1, 4),
        5 => (200, Tool::Axe, 0, 5),
        12 => (50, Tool::Shovel, 0, 12),
        13 => (60, Tool::Shovel, 0, 13),
        14 => (300, Tool::Pick, 3, 14),
        15 => (300, Tool::Pick, 2, 15),
        16 => (300, Tool::Pick, 1, 263),
        17 | 151..=153 => (200, Tool::Axe, 0, block),
        154 => (70, Tool::Axe, 0, block),
        155 => (70, Tool::Shovel, 0, block),
        156 => (50, Tool::Shovel, 0, block),
        157 if material.nylium() => (40, Tool::Pick, 1, 87),
        157 => (100, Tool::Hoe, 0, block),
        158 => (
            0,
            Tool::Hand,
            0,
            if held != 359 && (material == Block::NetherSprouts || material.nether_vine() != 0) {
                0
            } else {
                block
            },
        ),
        18 => (20, Tool::Hoe, 0, if held == 359 { 18 } else { 0 }),
        20 | 102 | 160 | 253 => (30, Tool::Hand, 0, 0),
        21 => (300, Tool::Pick, 2, 351),
        24 => (80, Tool::Pick, 1, 24),
        35 | 147 | 148 => (80, Tool::Shears, 0, block),
        6 | 31 | 32 | 37..=40 | 59 | 104 | 105 | 83 => (
            0,
            Tool::Hand,
            0,
            match block {
                31 | 32 if held == 359 => block,
                31 | 59 => 295,
                32 => 280,
                104 => 361,
                105 => 362,
                83 => 338,
                other => other,
            },
        ),
        60 => (60, Tool::Shovel, 0, 3),
        80 => (20, Tool::Shovel, 1, 332),
        81 => (40, Tool::Hand, 0, 81),
        86 => (100, Tool::Axe, 0, 86),
        103 => (100, Tool::Axe, 0, 360),
        110 => (60, Tool::Shovel, 0, 3),
        97 => (75, Tool::Pick, 0, 0),
        98 => (150, Tool::Pick, 1, 98),
        47 => (150, Tool::Axe, 0, 340),
        48 => (200, Tool::Pick, 1, 48),
        85 => (200, Tool::Axe, 0, 85),
        27 | 28 | 66 => (70, Tool::Pick, 0, block),
        23 => (350, Tool::Pick, 1, 23),
        25 => (80, Tool::Axe, 0, 25),
        29 | 33 => (50, Tool::Pick, 0, block),
        55 => (0, Tool::Hand, 0, 331),
        64 => (300, Tool::Axe, 0, 324),
        71 => (500, Tool::Pick, 1, 330),
        69 => (50, Tool::Hand, 0, block),
        77 => (50, Tool::Pick, 0, block),
        70 => (50, Tool::Pick, 0, block),
        72 => (50, Tool::Axe, 0, block),
        96 => (300, Tool::Axe, 0, block),
        75 | 76 => (0, Tool::Hand, 0, 76),
        93 | 94 => (0, Tool::Hand, 0, 356),
        46 => (0, Tool::Hand, 0, 46),
        49 => (5000, Tool::Pick, 4, 49),
        50 => (0, Tool::Hand, 0, 50),
        54 => (250, Tool::Axe, 0, 54),
        56 => (300, Tool::Pick, 3, 264),
        142 => (300, Tool::Pick, 3, 388),
        143 => (450, Tool::Pick, 3, 388),
        58 => (250, Tool::Axe, 0, 58),
        61 | 62 => (350, Tool::Pick, 1, 61),
        149 => (350, Tool::Pick, 1, 149),
        73 | 74 => (300, Tool::Pick, 3, 331),
        79 => (50, Tool::Pick, 0, 0),
        82 => (60, Tool::Shovel, 0, 337),
        87 => (40, Tool::Pick, 1, 87),
        88 => (50, Tool::Shovel, 0, 88),
        112..=114 => (200, Tool::Pick, 1, block),
        115 => (0, Tool::Hand, 0, 372),
        19 => (60, Tool::Hoe, 0, 19),
        22 => (300, Tool::Pick, 2, 22),
        26 => (20, Tool::Hand, 0, 355),
        30 => (400, Tool::Shears, 1, if held == 359 { 30 } else { 287 }),
        41 => (300, Tool::Pick, 3, 41),
        42 | 101 => (500, Tool::Pick, if block == 42 { 2 } else { 1 }, block),
        43 | 44 if material.variant() == 2 => (200, Tool::Axe, 0, 44),
        43 | 44 => (200, Tool::Pick, 1, 44),
        137 => {
            let hardness = match material.slab()?.source {
                Block::EndStoneBricks => 300,
                Block::MossyStoneBricks => 150,
                _ => 200,
            };
            (hardness, Tool::Pick, 1, block)
        }
        150 => {
            let hardness = match material.wall_source()? {
                Block::StoneBricks | Block::MossyStoneBricks => 150,
                Block::Sandstone => 80,
                Block::EndStoneBricks => 300,
                _ => 200,
            };
            (hardness, Tool::Pick, 1, block)
        }
        140 => {
            let hardness = match material.stair()?.source() {
                Block::Stone | Block::MossyCobblestone | Block::MossyStoneBricks => 150,
                Block::Sandstone => 80,
                Block::EndStoneBricks => 300,
                _ => 200,
            };
            (hardness, Tool::Pick, 1, block)
        }
        138 | 141 => (200, Tool::Axe, 0, block),
        45 | 67 | 108 => (200, Tool::Pick, 1, block),
        109 => (150, Tool::Pick, 1, block),
        51 => (0, Tool::Hand, 0, 0),
        92 => (50, Tool::Hand, 0, 0),
        52 => (500, Tool::Pick, 1, 0),
        53 | 84 | 107 => (200, Tool::Axe, 0, block),
        57 | 144 => (500, Tool::Pick, 3, block),
        63 | 68 => (100, Tool::Axe, 0, 323),
        65 => (40, Tool::Axe, 0, 65),
        78 => (10, Tool::Shovel, 1, 332),
        89 => (30, Tool::Hand, 0, 348),
        91 => (100, Tool::Axe, 0, 91),
        95 => (0, Tool::Hand, 0, 0),
        99 | 100 => (20, Tool::Axe, 0, if block == 99 { 39 } else { 40 }),
        106 => (20, Tool::Axe, 0, if held == 359 { 106 } else { 0 }),
        111 => (0, Tool::Hand, 0, 111),
        118 => (200, Tool::Pick, 1, 380),
        121 => (300, Tool::Pick, 1, 121),
        122 => (300, Tool::Hand, 0, 122),
        123 => (80, Tool::Pick, 0, 123),
        124 => (0, Tool::Hand, 0, 124),
        125 => (120, Tool::Axe, 0, 125),
        126 | 127 => (80, Tool::Hand, 0, block),
        128 => (150, Tool::Pick, 1, block),
        129 | 131 | 134..=136 => (200, Tool::Pick, 1, block),
        130 | 132 => (80, Tool::Pick, 1, block),
        133 => (300, Tool::Pick, 1, block),
        159 | 172 => (125, Tool::Pick, 1, block),
        171 => (10, Tool::Hand, 0, block),
        235 => (140, Tool::Pick, 1, block),
        145 | 146 | 251 => (180, Tool::Pick, 1, block),
        252 => (50, Tool::Shovel, 0, block),
        116 => (500, Tool::Pick, 1, 116),
        117 => (50, Tool::Pick, 0, 379),
        _ => return None,
    };
    let (class, level, speed) = tool(held);
    let blade = matches!(held, 267 | 268 | 272 | 276 | 283);
    let can_collect = tier == 0 || (class == preferred && level >= tier) || (blade && block == 30);
    // Use half-speed units to keep the 1.5x foliage bonus exact. A fast
    // tool may still be too low a grade to collect the material.
    let mut speed = match (class, block) {
        (Tool::Shears, 35 | 147 | 148) => 10,
        (Tool::Shears, 18) => 30,
        (_, 30) if blade => 30,
        (_, 18 | 106) if blade => 3,
        _ if class == preferred => 2 * u32::from(speed),
        _ => 2,
    };
    if efficiency != 0 && speed > 2 {
        speed += 2 * (1 + u32::from(efficiency).pow(2));
    }
    // Work = hardness × (30 or 100) × 50. Keep both independent 1/5
    // penalties exact even as the actor changes environment mid-swing.
    let required = hardness as u32 * if can_collect { 15 } else { 50 };
    let per_tick = speed * if underwater { 1 } else { 5 } * if grounded { 5 } else { 1 };
    let drop = (can_collect && drop != 0 && !matches!(material.hanging_propagule(), Some(0..=3)))
        .then_some(Stack {
            id: drop,
            meta: if block == 21 {
                4
            } else if material.is_wall()
                || material.stair().is_some()
                || material.slab().is_some()
                || (drop == block && matches!(block, 6 | 157 | 158))
            {
                u64::from(material.variant())
            } else {
                0
            },
            count: match block {
                21 | 73 | 74 | 80 | 82 => 4,
                47 | 103 => 3,
                89 => 2,
                _ if material.is_double_slab() => 2,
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
        290..=294 | 359 if mining => 1,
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
    let rate = digging_state(rustcraft_voxel::Block::Stone, 278, 3, false, true).unwrap();
    assert_eq!(rate.required.div_ceil(rate.per_tick), 3); // ceil(45 / (8 + 10))
    let wrong_tool = digging_state(rustcraft_voxel::Block::Stone, 277, 3, false, true).unwrap();
    assert_eq!(wrong_tool.required.div_ceil(wrong_tool.per_tick), 150);
}
