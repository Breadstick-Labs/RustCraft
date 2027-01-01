mod yields;
use crate::{EquipmentKind as Tool, Stack, equipment};
pub(crate) use yields::HarvestRoll;

#[derive(Clone, Copy, Debug)]
pub struct Harvest {
    pub ticks: u32,
    /// Base stack before state, random yield and enchantments are applied.
    pub drop: Option<Stack>,
}

/// Extra items shared by mining, piston displacement and water.
pub(crate) fn extra_drop(
    material: rustcraft_voxel::Block,
    age: u8,
    roll: HarvestRoll,
) -> Option<Stack> {
    if material.potato_age() == Some(7) && roll.poisonous_potato() {
        return Some(Stack::one(crate::orchard::POISONOUS_POTATO));
    }
    if material.compost_level() == Some(8) {
        return Some(crate::life::BONE_MEAL);
    }
    if material.beetroot_age() == Some(3) {
        return Some(Stack::one(crate::orchard::BEETROOT));
    }
    if material.launch_id() == 59 && age == 7 {
        return Some(Stack::one(296));
    }
    material.potted_plant().and_then(crate::placement::pick)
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
    pub wear: u8,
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
    digging_with(material, equipment(held), efficiency, underwater, grounded)
}

pub(crate) fn digging_with(
    material: rustcraft_voxel::Block,
    profile: crate::Equipment,
    efficiency: u8,
    underwater: bool,
    grounded: bool,
) -> Option<Digging> {
    break_profile(material, Some(profile), efficiency, underwater, grounded)
}

/// Explosions use the ordinary, unenchanted loot table, without a mining
/// tool check. Snow layers require a harvesting entity even in a blast.
pub(crate) fn blast_drop(material: rustcraft_voxel::Block) -> Option<Stack> {
    if material.launch_id() == 78 {
        return None;
    }
    break_profile(material, None, 0, false, true)?.drop
}

fn break_profile(
    material: rustcraft_voxel::Block,
    tool: Option<crate::Equipment>,
    efficiency: u8,
    underwater: bool,
    grounded: bool,
) -> Option<Digging> {
    use rustcraft_voxel::Block;
    let profile = tool.unwrap_or_else(|| equipment(0));
    let shears = profile.kind == Tool::Shears;
    let block = material.launch_id();
    // Hardness in hundredths, preferred tool, required material tier and ordinary drop.
    let (hardness, preferred, tier, drop) = match block {
        0 | 7..=11 | 90 | 119 | 120 | 4229 | 4382 | 4389 | 4390 | 4392..=4400 => return None,
        1 => (150, Tool::Pick, 1, 4),
        2 => (60, Tool::Shovel, 0, 3),
        3 => (50, Tool::Shovel, 0, 3),
        4 => (200, Tool::Pick, 1, 4),
        5 => (200, Tool::Axe, 0, 5),
        12 => (50, Tool::Shovel, 0, 12),
        4335 | 4336 => (25, Tool::Shovel, 0, 0),
        13 => (60, Tool::Shovel, 0, 13),
        14 => (300, Tool::Pick, 3, 645),
        15 => (300, Tool::Pick, 2, 646),
        16 => (300, Tool::Pick, 1, 263),
        17 | 151..=153 | 204 | 205 => (200, Tool::Axe, 0, block),
        203 if material == Block::BambooShoot => (100, Tool::None, 0, 203),
        203 => (100, Tool::Axe, 0, 203),
        154 => (70, Tool::Axe, 0, block),
        155 => (70, Tool::Shovel, 0, block),
        156 => (50, Tool::Shovel, 0, block),
        157 if material.nylium() => (40, Tool::Pick, 1, 87),
        157 => (100, Tool::Hoe, 0, block),
        158 => (
            0,
            Tool::None,
            0,
            if !shears && (material == Block::NetherSprouts || material.nether_vine() != 0) {
                0
            } else {
                block
            },
        ),
        18 => (20, Tool::Hoe, 0, if shears { 18 } else { 0 }),
        20 | 102 | 160 | 253 => (30, Tool::None, 0, 0),
        21 => (300, Tool::Pick, 2, 775),
        24 => (80, Tool::Pick, 1, 24),
        35 | 147 | 148 => (80, Tool::Shears, 0, block),
        6 | 31 | 32 | 37..=40 | 59 | 104 | 105 | 83 | 4273 | 4274 => (
            0,
            Tool::None,
            0,
            match block {
                31 | 32 if shears => block,
                31 | 59 => 295,
                32 => 280,
                104 | 4274 => 361,
                105 | 4273 => 362,
                83 => 338,
                other => other,
            },
        ),
        180 => (0, Tool::None, 0, crate::alchemy::CARROT),
        4253 => (
            0,
            Tool::None,
            0,
            if matches!(material.sweet_berry_age(), Some(2..=3)) {
                crate::orchard::SWEET_BERRIES
            } else {
                0
            },
        ),
        4254 => (20, Tool::Axe, 0, crate::orchard::COCOA_BEANS),
        4255 => (0, Tool::None, 0, crate::orchard::POTATO),
        4367 => (0, Tool::None, 0, crate::orchard::BEETROOT_SEEDS),
        4368 if material.pitcher_age() == Some(4) => {
            (0, Tool::None, 0, Block::PitcherPlant.launch_id())
        }
        4368 => (0, Tool::None, 0, crate::orchard::PITCHER_POD),
        4369 | 4370 | 4373 | 4379 => (0, Tool::None, 0, block),
        4374 | 4391 => (0, Tool::None, 0, 0),
        4375 => (50, Tool::None, 0, block),
        4376 => (50, Tool::None, 0, 0),
        4380 => (300, Tool::None, 0, block),
        4381 => (300, Tool::Pick, 0, block),
        4371 => (0, Tool::None, 0, crate::orchard::TORCHFLOWER_SEEDS),
        4301 => (40, Tool::Axe, 0, block),
        4302 => (40, Tool::Axe, 0, 650),
        4303 => (20, Tool::Axe, 0, 0),
        4304 => (0, Tool::None, 0, block),
        4329 | 4332 => (150, Tool::Hoe, 0, 0),
        4330 | 4334 => (20, Tool::Hoe, 0, 0),
        4331 | 4333 => (300, Tool::Hoe, 0, 0),
        4189 | 4198 => (0, Tool::None, 0, if shears { 31 } else { 295 }),
        4195 | 4197 if !shears => (0, Tool::None, 0, 0),
        4307 => (1000, Tool::Axe, 0, 653),
        4308 => (0, Tool::None, 0, 653),
        181 | 238 | 249 | 250 | 4187..=4199 | 4305 | 4306 => (0, Tool::None, 0, block),
        4320..=4326 => (100, Tool::None, 0, block),
        60 => (60, Tool::Shovel, 0, 3),
        80 => (20, Tool::Shovel, 1, 332),
        81 => (40, Tool::None, 0, 81),
        86 | 4256 => (100, Tool::Axe, 0, block),
        103 => (100, Tool::Axe, 0, 360),
        110 => (60, Tool::Shovel, 0, 3),
        _ if material.infested_host().is_some() => {
            let hardness = match material {
                Block::InfestedCobblestone => 100,
                Block::InfestedDeepslate
                | Block::InfestedDeepslateX
                | Block::InfestedDeepslateZ => 150,
                _ => 75,
            };
            (hardness, Tool::Pick, 0, 0)
        }
        98 => (150, Tool::Pick, 1, 98),
        4288 => (500, Tool::Pick, 0, block),
        4289 => (60, Tool::Axe, 0, block),
        4290 => (250, Tool::Axe, 0, block),
        47 => (150, Tool::Axe, 0, 340),
        48 => (200, Tool::Pick, 1, 48),
        85 => (200, Tool::Axe, 0, 85),
        27 | 28 | 66 | 211 => (70, Tool::Pick, 0, block),
        23 | 4377 | 4383 => (350, Tool::Pick, 1, block),
        4378 => (150, Tool::Pick, 0, block),
        25 => (80, Tool::Axe, 0, 25),
        29 | 33 => (150, Tool::Pick, 0, block),
        55 => (0, Tool::None, 0, 331),
        64 => (300, Tool::Axe, 0, 324),
        71 => (500, Tool::Pick, 0, 330),
        69 => (50, Tool::None, 0, block),
        77 => (50, Tool::Pick, 0, block),
        70 | 207 | 208 => (50, Tool::Pick, 0, block),
        72 | 206 => (50, Tool::Axe, 0, block),
        96 => (300, Tool::Axe, 0, block),
        75 | 76 => (0, Tool::None, 0, 76),
        93 | 94 => (0, Tool::None, 0, 356),
        4284 => (0, Tool::None, 0, block),
        4285 => (20, Tool::Axe, 0, block),
        4286 => (300, Tool::Pick, 1, block),
        4287 => (50, Tool::Hoe, 0, block),
        46 if material == Block::UnstableTnt => (0, Tool::None, 0, 0),
        46 => (0, Tool::None, 0, 46),
        49 | 4223 | 4384 => (5000, Tool::Pick, 4, block),
        4224 | 4225 | 4227 | 4228 => (30, Tool::None, 0, block),
        4226 => (5500, Tool::None, 0, 0),
        4234 => (150, Tool::Pick, 1, block),
        4235 => (150, Tool::Pick, 0, 655),
        4236 => (150, Tool::Pick, 1, 0),
        4237..=4239 => (150, Tool::Pick, 0, 0),
        50 | 223 | 4176 | 4177 => (0, Tool::None, 0, block),
        4200..=4216 => (10, Tool::None, 0, block),
        4246 => (200, Tool::Axe, 0, 263),
        4247 => (200, Tool::Axe, 0, 4231),
        4174 | 4175 | 4179..=4186 => (350, Tool::Pick, 0, block),
        4337..=4353 => (200, Tool::Pick, 0, block),
        54 | 239 | 4250 => (250, Tool::Axe, 0, block),
        240 => (2250, Tool::Pick, 0, 49),
        241 => (300, Tool::Pick, 2, block),
        242 => (100, Tool::Pick, 0, block),
        243..=246 | 4111..=4113 | 4115..=4147 => (150, Tool::Pick, 1, block),
        4096 | 4275 | 4276 => (500, Tool::Pick, 1, block),
        4277 => (30, Tool::None, 0, block),
        4097 => (200, Tool::Pick, 1, block),
        4098 | 4099 => (50, Tool::Hoe, 0, block),
        4100 => (5000, Tool::Pick, 4, block),
        4101 => (500, Tool::Pick, 3, block),
        4102 => (500, Tool::Pick, 2, block),
        4103 => (3000, Tool::Pick, 4, block),
        4104 => (450, Tool::Pick, 1, 263),
        4105 => (450, Tool::Pick, 3, 264),
        4106 => (450, Tool::Pick, 3, 645),
        4107 => (450, Tool::Pick, 2, 646),
        4108 => (450, Tool::Pick, 2, 775),
        4109 => (450, Tool::Pick, 3, 331),
        4110 => (300, Tool::Pick, 1, 371),
        4148 | 4149 | 4151 | 4217 | 4219..=4222 | 4248 | 4251 => (150, Tool::Pick, 1, block),
        4218 => (0, Tool::None, 0, block),
        4249 | 4252 => (150, Tool::Pick, 0, block),
        4150 | 4153 => (200, Tool::Pick, 1, block),
        4152 => (200, Tool::Pick, 0, block),
        56 => (300, Tool::Pick, 3, 264),
        142 => (300, Tool::Pick, 3, 388),
        143 => (450, Tool::Pick, 3, 388),
        58 => (250, Tool::Axe, 0, 58),
        61 | 62 => (350, Tool::Pick, 1, 61),
        149 | 4294 | 4295 => (350, Tool::Pick, 1, block),
        4296..=4298 => (500, Tool::Pick, 1, block),
        4299 => (200, Tool::Pick, 1, block),
        4300 => (250, Tool::Axe, 0, block),
        _ if material.is_garden() => {
            use rustcraft_voxel::{GardenDrop, GardenTool};
            let profile = material.garden()?;
            let tool = match profile.tool {
                GardenTool::Shovel => Tool::Shovel,
                GardenTool::Hoe => Tool::Hoe,
                GardenTool::Axe => Tool::Axe,
                GardenTool::None => Tool::None,
            };
            let drop = match profile.drop {
                GardenDrop::Soil => Block::Dirt.launch_id(),
                GardenDrop::Clip | GardenDrop::ClipOrSilk if !shears => 0,
                GardenDrop::Berries if !material.berries() => 0,
                _ if material.moss_fringe_mask() != 0 => 0,
                _ => block,
            };
            (profile.hardness, tool, 0, drop)
        }
        4354..=4366 => (200, Tool::Axe, 0, block),
        4327 => (150, Tool::Axe, 0, 0),
        4328 => {
            let shatter = material.pot_cracked()
                || matches!(
                    profile.kind,
                    Tool::Pick
                        | Tool::Axe
                        | Tool::Shovel
                        | Tool::Hoe
                        | Tool::Sword
                        | Tool::Mace
                        | Tool::Trident
                );
            (0, Tool::None, 0, if shatter { 336 } else { block })
        }
        210 => (300, Tool::Pick, 1, 210),
        _ if material.is_quarry() => {
            let (hardness, _) = material.quarry_strength()?;
            let tool = if material == Block::RedSand {
                Tool::Shovel
            } else {
                Tool::Pick
            };
            let needs_pick = material != Block::RedSand && !matches!(block, 178 | 179);
            let drop = if material == Block::NetherQuartzOre {
                560
            } else {
                block
            };
            (hardness, tool, u8::from(needs_pick), drop)
        }
        73 | 74 => (300, Tool::Pick, 3, 331),
        79 | 4171 | 4385 => (50, Tool::Pick, 0, 0),
        4386 => (50, Tool::None, 0, 0),
        4387 => (150, Tool::Pick, 0, block),
        4388 => (50, Tool::Pick, 0, block),
        4172 => (280, Tool::Pick, 0, 0),
        4178 => (25, Tool::None, 0, 0),
        4154..=4158 => (50, Tool::Pick, 1, block),
        4159..=4162 => (60, Tool::Shovel, 1, block),
        82 => (60, Tool::Shovel, 0, 337),
        87 => (40, Tool::Pick, 1, 87),
        88 | 4231 => (50, Tool::Shovel, 0, block),
        112..=114 => (200, Tool::Pick, 1, block),
        115 => (0, Tool::None, 0, 372),
        19 | 4232 => (60, Tool::Hoe, 0, block),
        4230 => (50, Tool::Pick, 1, block),
        4278 => (20, Tool::Axe, 0, if shears { block } else { 0 }),
        4279 | 4280 => (0, Tool::None, 0, 4279),
        4281 => (0, Tool::None, 0, block),
        4282 | 4283 => (0, Tool::None, 0, if shears { 4282 } else { 0 }),
        22 => (300, Tool::Pick, 2, 22),
        26 => (20, Tool::None, 0, 355),
        4173 => (20, Tool::Hoe, 0, block),
        30 => (400, Tool::Shears, 1, if shears { 30 } else { 287 }),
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
                Block::Stone | Block::MossyStoneBricks => 150,
                Block::Sandstone => 80,
                Block::EndStoneBricks => 300,
                _ => 200,
            };
            (hardness, Tool::Pick, 1, block)
        }
        138 | 141 => (200, Tool::Axe, 0, block),
        45 | 67 | 108 => (200, Tool::Pick, 1, block),
        109 => (150, Tool::Pick, 1, block),
        51 | 4233 => (0, Tool::None, 0, 0),
        247 => (0, Tool::None, 0, 642),
        248 => (0, Tool::None, 0, 287),
        92 => (
            50,
            Tool::None,
            0,
            material.cake_candle().map_or(0, |(id, _)| id),
        ),
        52 => (500, Tool::Pick, 1, 0),
        4317 => (1000, Tool::Pick, 0, block),
        4318 | 4319 => (5000, Tool::None, 0, 0),
        53 | 84 | 107 => (200, Tool::Axe, 0, block),
        57 | 144 => (500, Tool::Pick, 3, block),
        63 | 68 => (100, Tool::Axe, 0, 323),
        4291..=4293 => (250, Tool::Axe, 0, block),
        4257..=4272 => (100, Tool::Axe, 0, block),
        212 | 213 => (100, Tool::Axe, 0, 600),
        214 => (500, Tool::Pick, 1, 214),
        215 | 217 if material.variant() >= 5 => (0, Tool::Pick, 1, 0),
        215 | 217 => (0, Tool::None, 0, 0),
        216 => (150, Tool::Pick, 1, 216),
        222 => (60, Tool::None, 0, block),
        236 => (30, Tool::Axe, 0, 0),
        237 => (60, Tool::Axe, 0, block),
        218..=221 | 224..=229 | 254 | 4163..=4170 | 4309..=4316 => {
            let c = material.copper()?;
            (
                c.hardness,
                Tool::Pick,
                c.pick_level,
                if c.ore { 604 } else { block },
            )
        }
        65 => (40, Tool::Axe, 0, 65),
        78 => (10, Tool::Shovel, 1, 332),
        89 => (30, Tool::None, 0, 348),
        4114 => (30, Tool::None, 0, 649),
        91 => (100, Tool::Axe, 0, 91),
        95 => (0, Tool::None, 0, 0),
        99 | 100 => (20, Tool::Axe, 0, if block == 99 { 39 } else { 40 }),
        106 => (20, Tool::Axe, 0, if shears { 106 } else { 0 }),
        111 => (0, Tool::None, 0, 111),
        118 => (200, Tool::Pick, 1, 380),
        121 => (300, Tool::Pick, 1, 121),
        122 => (300, Tool::None, 0, 122),
        123 => (80, Tool::Pick, 0, 123),
        124 => (0, Tool::None, 0, 124),
        125 => (120, Tool::Axe, 0, 125),
        126 | 127 => (80, Tool::None, 0, block),
        128 => (150, Tool::Pick, 1, block),
        129 | 131 | 134..=136 => (200, Tool::Pick, 1, block),
        130 | 132 => (80, Tool::Pick, 1, block),
        133 => (300, Tool::Pick, 1, block),
        159 | 172 => (125, Tool::Pick, 1, block),
        171 => (10, Tool::None, 0, block),
        235 => (140, Tool::Pick, 1, block),
        145 | 146 | 251 => (180, Tool::Pick, 1, block),
        252 => (50, Tool::Shovel, 0, block),
        116 => (500, Tool::Pick, 1, 116),
        117 => (50, Tool::Pick, 0, 379),
        _ => return None,
    };
    let (class, level, speed) = (profile.kind, profile.tier, profile.speed);
    let blade = class == Tool::Sword;
    let can_collect = tool.is_none()
        || tier == 0
        || (class == preferred && level >= tier)
        || (blade && block == 30);
    // Use half-speed units to keep the 1.5x foliage bonus exact. A fast
    // tool may still be too low a grade to collect the material.
    let mut speed = match (class, block) {
        (Tool::Shears, 106 | 4278) => 4,
        (Tool::Shears, 35 | 147 | 148) => 10,
        (Tool::Shears, 18 | 193 | 194) => 30,
        (_, 30) if blade => 30,
        (_, 18 | 86 | 91 | 103 | 106 | 193 | 194 | 201 | 4254 | 4256 | 4278 | 4301 | 4302)
            if blade =>
        {
            3
        }
        _ if class == preferred => 2 * u32::from(speed),
        _ => 2,
    };
    if efficiency != 0 && speed > 2 {
        speed += 2 * (1 + u32::from(efficiency).pow(2));
    }
    // Work = hardness × (30 or 100) × 50. Keep both independent 1/5
    // penalties exact even as the actor changes environment mid-swing.
    let required = if block == 203 && blade {
        // Sword cuts stay instantaneous while swimming or airborne.
        0
    } else {
        hardness as u32 * if can_collect { 15 } else { 50 }
    };
    let per_tick = speed * if underwater { 1 } else { 5 } * if grounded { 5 } else { 1 };
    let drop = (can_collect && drop != 0 && !matches!(material.hanging_propagule(), Some(0..=3)))
        .then_some(Stack {
            id: drop,
            meta: if block == 4246 { 1 } else if drop == 31 && material.meadow_half().is_some() {
                if block == 4189 { 2 } else { 1 }
            } else if block == 216 {
                // An ordinary pick yields the dead form of the same species.
                u64::from(material.coral()?.dead().variant())
            } else if material
                .stone_pillar()
                .is_some_and(|(base, _)| base == Block::Deepslate)
            {
                1 // Cobbled deepslate
            } else if material.copper_statue().is_some()
                || material.is_wall()
                || matches!(
                    block,
                    5 | 63 | 64 | 68 | 72 | 85 | 96 | 107 | 204 | 206 | 212 | 213
                )
                || material.stair().is_some()
                || material.slab().is_some()
                || (drop == block
                    && (material.is_quarry()
                        || matches!(block, 6 | 157 | 158 | 218..=221 | 226..=229 | 241 | 250 | 254)))
            {
                u64::from(material.variant())
            } else {
                0
            },
            count: match block {
                78 => material.snow_layers()?,
                21 | 73 | 74 | 80 | 82 | 4108 | 4109 => 4,
                4235 if class == Tool::Pick => 4,
                4235 => 2,
                4328 if drop == 336 => 4,
                47 | 103 => 3,
                89 | 4110 | 4114 | 4246 => 2,
                240 => 8,
                4278 => material.lichen_faces()?.count_ones() as u8,
                4281 => material.pickle_count()?,
                4283 => 2,
                218 if drop == 604 => 2,
                198 => material.litter_count()?,
                4192 | 4199 => material.flower_count()?,
                4304 if material.shelf()?.1 => 2,
                4189 | 4198 if shears => 2,
                4200..=4216 => material.candle()?.0,
                4308 => material.resin_faces().count_ones() as u8,
                _ if material.is_double_slab() => 2,
                _ => 1,
            },
        });
    Some(Digging {
        required,
        per_tick,
        // Blade cuts on bamboo skip the timer but still pay for nonzero
        // hardness. Shears also wear on instant plants. Lifting a pot is free.
        wear: if block != 4328 && (hardness > 0 || shears && !material.is_fire()) {
            profile.block_cost
        } else {
            0
        },
        drop,
        harvestable: can_collect,
    })
}

#[test]
fn efficiency_adds_to_preferred_tool_speed_before_rounding() {
    let rate = digging_state(rustcraft_voxel::Block::Stone, 278, 3, false, true).unwrap();
    assert_eq!(rate.required.div_ceil(rate.per_tick), 3); // ceil(45 / (8 + 10))
    let wrong_tool = digging_state(rustcraft_voxel::Block::Stone, 277, 3, false, true).unwrap();
    assert_eq!(wrong_tool.required.div_ceil(wrong_tool.per_tick), 150);
}

#[test]
fn joinery_preserves_portable_species_and_bamboo_swords_cut_in_one_tick() {
    use rustcraft_voxel::Block;
    for &b in Block::ALL {
        if !b.is_joinery() {
            continue;
        }
        let plain = harvest_state(b, 0, false, true).unwrap();
        let axe = harvest_state(b, 279, false, true).unwrap();
        let pick = harvest_state(b, 278, false, true).unwrap();
        let mut drop = crate::placement::pick(b).unwrap();
        if b.is_double_slab() {
            drop.count = 2;
        }
        assert_eq!(plain.drop, Some(drop), "{b:?}");
        assert_eq!(pick.ticks, plain.ticks, "{b:?}");
        assert_eq!(axe.ticks < plain.ticks, b != Block::BambooShoot, "{b:?}");
        if b.launch_id() == 203 {
            assert_eq!(plain.ticks, 30);
            for sword in [268, 272, 267, 276, 283, 663, 761] {
                assert_eq!(harvest_state(b, sword, true, false).unwrap().ticks, 1);
            }
        }
    }
}

#[test]
fn blades_and_shears_use_their_own_plant_speeds_on_every_pose() {
    use rustcraft_voxel::Block;
    for &b in Block::ALL {
        let (blade, shears) = match b.launch_id() {
            30 => (750, 750),
            18 | 193 | 194 => (75, 750),
            106 | 4278 => (75, 100),
            86 | 91 | 103 | 201 | 4254 | 4256 | 4301 | 4302 => (75, 50),
            35 | 147 | 148 => (50, 250),
            1 | 200 => (50, 50),
            _ => continue,
        };
        for tool in [268, 272, 267, 276, 283, 663, 761, 359] {
            let expected = if tool == 359 { shears } else { blade };
            let dig = digging_state(b, tool, 0, false, true).unwrap();
            assert_eq!(dig.per_tick, expected, "{b:?} {tool}");
        }
    }
}

#[test]
fn switch_states_drop_the_unpowered_variant_even_without_a_tool() {
    use rustcraft_voxel::Block;
    for &b in Block::ALL {
        if !matches!(b.launch_id(), 72 | 206..=208) {
            continue;
        }
        let wooden = matches!(b.launch_id(), 72 | 206);
        for (held, ticks) in [
            (0, 15),
            (279, if wooden { 2 } else { 15 }),
            (278, if wooden { 15 } else { 2 }),
        ] {
            let dig = harvest_state(b, held, false, true).unwrap();
            assert_eq!(dig.ticks, ticks, "{b:?} {held}");
            assert_eq!(dig.drop, crate::placement::pick(b), "{b:?}");
        }
    }
}

#[test]
fn boards_favor_axes_and_chain_needs_a_pick() {
    use rustcraft_voxel::Block;
    for &b in Block::ALL {
        if let Some(sign) = b.sign() {
            for (tool, ticks) in [
                (0, 30),
                (271, 15),
                (275, 8),
                (258, 5),
                (279, 4),
                (286, 3),
                (278, 30),
            ] {
                let harvest = harvest_state(b, tool, false, true).unwrap();
                assert_eq!(harvest.ticks, ticks, "{b:?} held {tool}");
                assert_eq!(
                    harvest.drop,
                    Some(Stack {
                        id: sign.item(),
                        meta: u64::from(sign.kind),
                        count: 1
                    })
                );
            }
        } else if b.chain_axis().is_some() {
            for (tool, ticks) in [
                (0, 500),
                (270, 75),
                (274, 38),
                (257, 25),
                (278, 19),
                (285, 13),
                (279, 500),
            ] {
                let harvest = harvest_state(b, tool, false, true).unwrap();
                assert_eq!(harvest.ticks, ticks, "{b:?} held {tool}");
                assert_eq!(
                    harvest.drop,
                    (!matches!(tool, 0 | 279)).then_some(Stack {
                        id: b.launch_id(),
                        meta: u64::from(b.variant()),
                        count: 1,
                    })
                );
            }
        }
    }
}

#[test]
fn workshop_mining_strips_the_pose_but_keeps_the_wear_stage() {
    use rustcraft_voxel::Block;
    let mut count = 0;
    for &b in Block::ALL {
        let id = b.launch_id();
        if !matches!(id, 4296..=4300) {
            continue;
        }
        count += 1;
        let expected = Some(Stack::one(id));
        assert_eq!(crate::placement::pick(b), expected);
        let hand = harvest_state(b, 0, false, true).unwrap();
        let tool = harvest_state(b, if id == 4300 { 666 } else { 664 }, false, true).unwrap();
        assert_eq!(hand.drop, expected.filter(|_| id == 4300));
        assert_eq!(tool.drop, expected);
        assert!(tool.ticks < hand.ticks);
    }
    assert_eq!(count, 25);
}

#[test]
fn dust_dot_and_cross_share_the_portable_drop_and_pick() {
    use rustcraft_voxel::Block;
    for dot in [false, true] {
        for lit in [false, true] {
            let state = Block::wire_state(dot, lit);
            assert_eq!(state.launch_id(), 55);
            assert_eq!(state.mining_state(), Block::wire_state(dot, false));
            assert!(!state.is_solid());
            assert_eq!(crate::placement::pick(state), Some(Stack::one(331)));
            assert_eq!(
                harvest_state(state, 0, false, true).unwrap().drop,
                Some(Stack::one(331))
            );
        }
    }
}

#[test]
fn oriented_pistons_and_mossy_steps_keep_the_hardness_of_their_material() {
    use rustcraft_voxel::Block;
    let mut covered = [0; 3];
    for &b in Block::ALL {
        let (group, source) = match b.launch_id() {
            29 => (0, Block::Stone),
            33 => (1, Block::Stone),
            _ if b
                .stair()
                .is_some_and(|s| s.source() == Block::MossyCobblestone) =>
            {
                (2, Block::Cobblestone)
            }
            _ => continue,
        };
        let with_pick = harvest_state(b, 278, false, true).unwrap();
        assert_eq!(
            with_pick.ticks,
            harvest_state(source, 278, false, true).unwrap().ticks,
            "{b:?}"
        );
        assert_eq!(with_pick.drop, crate::placement::pick(b), "{b:?}");
        let by_hand = harvest_state(b, 0, false, true).unwrap();
        assert_eq!(by_hand.drop.is_some(), group != 2, "{b:?}");
        assert!(by_hand.ticks > with_pick.ticks);
        covered[group] += 1;
    }
    assert!(covered.into_iter().all(|poses| poses >= 6));
}
