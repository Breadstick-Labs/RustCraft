//! Build compatibility views on the recipient's private frame, after
//! replication. Keep the real blocks, stacks and other peers unchanged.
use super::*;
use rustcraft_survival::{Furnace, ItemSet, Slot, Stack};
use rustcraft_voxel::Block;
#[cfg(not(target_arch = "wasm32"))]
use rustcraft_voxel::machines::Instrument;

#[cfg(not(target_arch = "wasm32"))]
fn carrying(a: &Explorer, items: ItemSet) -> bool {
    let pack = &a.pack;
    pack.items
        .belt
        .iter()
        .chain(&pack.items.bag)
        .chain(&pack.grid.slots)
        .chain([&pack.cursor])
        .chain(&a.gear.armor)
        .chain(a.ender_slots())
        .flatten()
        .any(|&s| !items.allows(s))
}

fn smelting(f: &Furnace, items: ItemSet) -> bool {
    [f.input, f.output, f.fuel]
        .into_iter()
        .flatten()
        .any(|s| !items.allows(s))
}

fn locked_stand(life: &Life, cell: [i32; 3], items: ItemSet) -> bool {
    life.brewing.iter().any(|(at, stand)| {
        *at == cell
            && (!stand.accessible(items)
                || (!items.supports_stands() && stand.fuel != Default::default()))
    })
}

fn locked_chest(life: &Life, cell: [i32; 3], items: ItemSet) -> bool {
    life.chest_view(cell)
        .into_iter()
        .flatten()
        .flatten()
        .any(|s| !items.allows(s))
}

/// The earliest protocol 24 readers only know dry, lower stairs and slabs.
/// Use solid stone for an unsupported upper half to avoid advertising a gap.
fn proxy(block: Block, items: ItemSet) -> Option<Block> {
    if items != ItemSet::Current {
        // Keep the mounting face and non-colliding profile on readers
        // with oriented signs. Earlier palettes only know the two oak bases.
        if let Some(banner) = block.banner() {
            use rustcraft_voxel::signs::{Board, Mount};
            if !items.supports_inscriptions() {
                return Some(if banner.wall {
                    Block::WallSign
                } else {
                    Block::StandingSign
                });
            }
            return Board {
                kind: 0,
                mount: if banner.wall {
                    Mount::Wall
                } else {
                    Mount::Post
                },
                rotation: banner.rotation,
                wet: false,
            }
            .block();
        }
        match block.launch_id() {
            92 if block.cake_candle().is_some() => return Some(Block::Cake),
            // The first bite on six-serving readers also leaves x=3..15.
            92 if block == Block::CakeSix => return Some(Block::CakeFive),
            4200..=4216 if block.is_waterlogged() => return Some(Block::chain(1, true)),
            4200..=4216 => {
                return Some(if block.candle()?.1 {
                    Block::Torch
                } else {
                    Block::UnlitRedstoneTorch
                });
            }
            4256 => return Some(Block::Pumpkin),
            4273 => return Some(Block::MelonStem),
            4274 => return Some(Block::PumpkinStem),
            75 | 76 if block.support().is_some() => {
                return Block::from_launch_id(block.launch_id());
            }
            4275 => {
                let oak = if block.is_open_trapdoor() {
                    Block::OpenTrapdoor
                } else {
                    Block::Trapdoor
                };
                let panel = oak
                    .attached(block.hatch_side()?)?
                    .upper_hatch(block.is_upper_hatch())
                    .with_waterlogged(block.is_waterlogged());
                return if items.supports_joinery() {
                    Some(panel)
                } else {
                    panel.old_fixture()
                };
            }
            4276 => return Some(Block::RedstoneOre),
            4277 if block.emission() > 0 => return Some(Block::Glowstone),
            4277 => return Some(Block::Stone),
            4284 => {
                return Some(if block.sensor_power() > 0 {
                    Block::PoweredRepeater
                } else {
                    Block::Repeater
                });
            }
            4285 => return Some(Block::Slab),
            4286 | 4377 => return Some(Block::Dispenser),
            4378 => return Some(Block::CraftingTable),
            4394..=4400 => return Some(Block::Bedrock),
            4287 => return Some(Block::Wool),
            4288 => return Some(Block::GoldBlock),
            4289 => return Some(Block::Cauldron),
            4290 => return Some(Block::Bookshelf),
            4291..=4293 => return Some(Block::Planks),
            4294 | 4295 => {
                let look = block.furnace_front()?.map(|axis| -axis as f32);
                return Some(
                    Block::Furnace
                        .facing(look)
                        .furnace_state(block.is_lit_furnace()),
                );
            }
            4296..=4298 => return Some(Block::IronBlock),
            4299 => return Some(Block::Stone),
            4300 => return Some(Block::CraftingTable),
            // A vertical chain preserves the narrow silhouette and any source.
            4309..=4316 if items.supports_inscriptions() => {
                return Some(Block::chain(1, block.is_waterlogged()));
            }
            4309..=4316 => return Some(Block::Stone),
            4317 => {
                let wet = block.is_waterlogged() && items != ItemSet::Original;
                return Some(Block::Slab.with_waterlogged(wet));
            }
            4318 | 4319 => return Some(Block::Spawner),
            4320..=4326 => return Some(Block::Slab),
            4328 | 4354..=4366 if block.is_waterlogged() && items != ItemSet::Original => {
                return Some(Block::Slab.with_waterlogged(true));
            }
            4327 | 4354..=4366 => return Some(Block::Bookshelf),
            4328 => return Some(Block::Bricks),
            4329 | 4332 | 4333 => {
                return Some(
                    Block::Slab
                        .with_waterlogged(items != ItemSet::Original && block.is_waterlogged()),
                );
            }
            4330 | 4331 => return Some(Block::Obsidian),
            4334 => {
                return Some(if block.is_waterlogged() {
                    Block::Water
                } else {
                    Block::Vines
                });
            }
            4335 | 4336 => return block.brush_host(),
            4337..=4353 => return Some(Block::Stone),
            242 => return Some(Block::Dirt),
            243 => return Some(Block::Bricks),
            246 => return Some(Block::CobblestoneWall.with_waterlogged(block.is_waterlogged())),
            // Render the hook against its actual wall where the reader
            // supports mounted switches. A cord never emits power itself.
            247 if items.supports_switches() => return Block::OakButton.attached(block.support()?),
            247 if items.allows(Stack::one(178)) => {
                return Block::PolishedBlackstoneButton.attached(block.support()?);
            }
            247 => return Some(Block::StoneButton),
            248 => return Some(Block::RedstoneWire),
            249 if block.potted_plant().is_some() => return Some(Block::Flower),
            249 => return Some(Block::BrownMushroom),
            250 if matches!(block.variant(), 6 | 8..=10 | 12) => return Some(Block::Rose),
            250 => return Some(Block::Flower),
            // Older palettes have no paired flowers. Match their silhouette
            // with two cutouts and retain all four quarters of ground cover.
            4192 | 4199 if items.supports_gardens() => {
                return Some(Block::litter(block.plant_turn()?, block.flower_count()?));
            }
            4253 => return Some(Block::TallGrass),
            4254 => return Some(Block::BrownMushroom),
            4255 => return block.potato_age().map(Block::wheat),
            4367 => return block.beetroot_age().map(|age| Block::wheat(age * 7 / 3)),
            4368 if block.meadow_half() == Some(true) => return Some(Block::Flower),
            4368 => return block.pitcher_age().map(|age| Block::wheat(age * 7 / 4)),
            4369 => return Some(Block::TallGrass),
            4370 => return Some(Block::Rose),
            4371 => return block.torchflower_age().map(|age| Block::wheat(age * 3)),
            4373 if block.is_waterlogged() => return Some(Block::Water),
            4373 => return Some(Block::Snow),
            4374 => return Some(Block::LilyPad),
            4375 => return Some(Block::DragonEgg),
            4376 => return Some(Block::Cake),
            4379 if block.is_waterlogged() => return Some(Block::Water),
            4379 => return Some(Block::Ladder),
            4380 => return Some(Block::Glass),
            4381 if block.is_waterlogged() => return Some(Block::Water),
            4381 => return Some(Block::Torch),
            4382 => return Some(Block::EndPortal),
            4383 => return Some(Block::StoneBricks),
            4384 => return Some(Block::Obsidian),
            4389 => return Some(Block::Glass),
            4390 if block.is_waterlogged() => return Some(Block::Water),
            4390..=4393 => return Some(Block::Air),
            4301 => return Some(Block::PurpleWool),
            4302 => return Some(Block::Fence),
            4303 => return Some(Block::BrownMushroomBlock),
            4304 => return Some(Block::Slab),
            4189 => return Some(Block::Fern),
            4188 | 4198 => return Some(Block::TallGrass),
            4193 | 4195 | 4197 => return Some(Block::DeadBush),
            4187 | 4190 | 4191 | 4194 => return Some(Block::Rose),
            4192 | 4196 | 4199 => return Some(Block::Flower),
            254 if items.supports_inscriptions() => {
                return Some(Block::chain(block.chain_axis()?, block.is_waterlogged()));
            }
            254 => return Some(Block::Stone),
            4096 | 4100 => return Some(Block::Obsidian),
            4097 => return Some(Block::Sandstone),
            4098 => return Some(Block::MossyCobblestone),
            4099 | 4250 => return Some(Block::Planks),
            4101 => return Some(Block::GoldOre),
            4102 => return Some(Block::IronOre),
            4103 => return Some(Block::Obsidian),
            4104 => return Some(Block::CoalOre),
            4105 => return Some(Block::DiamondOre),
            4106 | 4110 => return Some(Block::GoldOre),
            4107 => return Some(Block::IronOre),
            4108 => return Some(Block::LapisOre),
            4109 if block.is_lit_redstone_ore() => return Some(Block::GlowingOre),
            4109 => return Some(Block::RedstoneOre),
            4111 => return Some(Block::MossyCobblestone),
            4112 => return Some(Block::StoneBricks),
            4113 => return Some(Block::Obsidian),
            4114 => return Some(Block::Glowstone),
            4122..=4125 => return Some(Block::RedTerracotta),
            4148 | 4149 => return Some(Block::MagentaTerracotta),
            4152 => return Some(Block::Obsidian),
            4135..=4138 | 4248 => return Some(Block::YellowTerracotta),
            4249 | 4252 | 4388 if items.supports_inscriptions() => {
                return Some(Block::chain(1, block.is_waterlogged()));
            }
            4249 | 4252 | 4388 if block.is_waterlogged() => return Some(Block::Water),
            4249 | 4252 | 4388 => return Some(Block::Torch),
            4251 => return Some(Block::Granite),
            4305 => return Some(Block::Flower),
            4306 => return Some(Block::Rose),
            4307 => return Some(Block::Log),
            4308 if items.supports_corals() => {
                return Some(Block::FireCoralFan.with_waterlogged(block.is_waterlogged()));
            }
            4308 if block.is_waterlogged() => return Some(Block::Water),
            4308 => return Some(Block::Vines),
            4154 | 4155 | 4171 | 4172 | 4385 | 4386 => return Some(Block::Ice),
            4159 | 4178 => return Some(Block::Snow),
            // A water level would advertise bottle and irrigation actions.
            118 if block.powder_level().is_some() || block == Block::LavaCauldron => {
                return Some(Block::Cauldron);
            }
            // Both halves have the same walking height as a legacy bed.
            // Project separately so even old single-cell clients see the full length.
            4173 => return Some(Block::Bed),
            4176 => return Block::Torch.attached(block.support()?),
            // Preserve the direction of a narrow rod and the fluid in a
            // suspended lamp on clients that already support chain axes.
            4177 if items.supports_inscriptions() => {
                let axis = block.end_rod_facing()?.iter().position(|&d| d != 0)?;
                return Some(Block::chain(axis, false));
            }
            4177 => return Some(Block::Torch),
            4174 | 4175 | 4179..=4186
                if items.supports_inscriptions()
                    && (block.is_waterlogged() || block.lantern_hanging() == Some(true)) =>
            {
                return Some(Block::chain(1, block.is_waterlogged()));
            }
            4174 | 4175 | 4179..=4186 if block.is_waterlogged() => return Some(Block::Water),
            4174 | 4175 | 4179..=4186 => return Some(Block::Torch),
            4163..=4170 if block.emission() > 0 => return Some(Block::Glowstone),
            4163 | 4167 => return Some(Block::OrangeTerracotta),
            4164 | 4168 => return Some(Block::BrownTerracotta),
            4165 | 4169 => return Some(Block::GreenTerracotta),
            4166 | 4170 => return Some(Block::CyanTerracotta),
            4217 | 4222 => return Some(Block::Bricks),
            4218 => return Some(Block::OrangeTerracotta),
            4223 | 4226 => return Some(Block::Obsidian),
            4224 | 4225 | 4228 => return Some(Block::Glowstone),
            4227 => return Some(Block::Glass),
            4229 => return Some(Block::Water),
            4230 => return Some(Block::Netherrack),
            4231 => return Some(Block::Dirt),
            4232 => return Some(Block::Sponge),
            4233 => return Some(Block::Fire),
            4240..=4245 => {
                let host = block.infested_host()?;
                return Some(proxy(host, items).unwrap_or(host));
            }
            // The rack is just under a half block. Keep the fluid and
            // walking height visible without exposing the cooking action.
            4246 | 4247 => {
                let wet = block.is_waterlogged() && items != ItemSet::Original;
                return Some(Block::Slab.with_waterlogged(wet));
            }
            4234 | 4236 => return Some(Block::PurpleTerracotta),
            4235 | 4237..=4239 | 4387 if items.supports_inscriptions() => {
                let axis = block
                    .amethyst_facing()
                    .or_else(|| block.ice_crystal_facing())?
                    .into_iter()
                    .position(|d| d != 0)?;
                return Some(Block::chain(axis, block.is_waterlogged()));
            }
            4235 | 4237..=4239 | 4387 if block.is_waterlogged() => return Some(Block::Water),
            4235 | 4237..=4239 | 4387 => return Some(Block::Torch),
            4278..=4283 if block.is_waterlogged() => return Some(Block::Water),
            4278 => return Some(Block::Vines),
            4281 => return Some(Block::BrownMushroom),
            4121 | 4132..=4134 | 4145..=4147 | 4158 | 4162 | 4221 => {
                return Some(Block::CobblestoneWall.with_waterlogged(block.is_waterlogged()));
            }
            _ => {}
        }
    }
    if !items.supports_apiary() {
        if matches!(block.launch_id(), 239..=241) {
            return Some(Block::Stone);
        }
        if block == Block::HoneyBlock {
            return Some(Block::Glass);
        }
        if block.bee_home() {
            return Some(Block::Planks);
        }
        if block == Block::BeeSpawner {
            return Some(Block::Spawner);
        }
    }
    if let Some(coral) = block.coral()
        && !items.supports_corals()
    {
        return Some(if coral.wet() {
            Block::Water
        } else if block.is_solid() {
            Block::Stone
        } else {
            Block::TallGrass
        });
    }
    // Preserve the existing shape projection below for slabs and stairs.
    if !items.supports_copper()
        && block.is_copper_addition()
        && !matches!(block.launch_id(), 224 | 225)
    {
        return Some(match block.launch_id() {
            218 if matches!(block, Block::CopperOre | Block::DeepslateCopperOre) => Block::IronOre,
            221 if items.supports_inscriptions() => {
                let axis = block.rod_facing()?.iter().position(|&x| x != 0)?;
                Block::chain(axis, block.is_waterlogged())
            }
            222 => Block::Stone,
            223 => Block::Torch.attached(block.support()?)?,
            // The existing pane and clear solid remain read-only proxies.
            226 => Block::IronBars,
            227 => Block::Glass,
            228 | 229 => {
                let panel = block.copper_as_oak()?;
                if items.supports_joinery() {
                    panel
                } else {
                    panel.old_fixture()?
                }
            }
            _ => Block::IronBlock,
        });
    }
    if block.is_garden() && !items.supports_gardens() {
        // Earlier landscapes may still contain new plantings. Keep the
        // terrain authoritative and make only the recipient's copy read-only.
        return Some(match block {
            Block::DirtPath => Block::Farmland,
            Block::MossCarpet => Block::GreenCarpet,
            Block::PaleMossCarpet => Block::LightGrayCarpet,
            Block::RootedDirt | Block::CoarseDirt | Block::Podzol => Block::Dirt,
            Block::MossBlock | Block::PaleMossBlock => Block::Grass,
            _ if block.is_leaves() => Block::Leaves,
            _ if block.launch_id() == 201 && block.is_solid() => Block::Farmland,
            _ if block.is_waterlogged() => Block::Water,
            _ if block.is_solid() => Block::Leaves,
            _ if matches!(block.launch_id(), 190 | 195 | 196 | 199) => Block::Vines,
            _ => Block::TallGrass,
        });
    }
    if block.launch_id() == 211 && !items.supports_hoppers() {
        return Some(Block::Rail);
    }
    if block.launch_id() == 210 && !items.supports_hoppers() {
        return Some(Block::Cauldron);
    }
    if !items.supports_stands() && block.brewing_wells().is_some_and(|mask| mask != 0) {
        return Some(Block::BrewingStand);
    }
    // Old worlds can acquire new species through placement, growth or
    // feeding netherrack. Only the recipient's exported patch is projected.
    if !items.supports_timber()
        && (Block::StrippedOakLog.state_id()..=Block::TwistingVines25.state_id())
            .contains(&block.state_id())
    {
        return Some(match block.launch_id() {
            5 => Block::Planks,
            6 if block.is_waterlogged() => Block::Water,
            6 => Block::Sapling,
            17 if block.variant() == 1 => Block::SpruceLog,
            17 if block.variant() == 2 => Block::BirchLog,
            17 | 151..=153 => Block::Log,
            18 | 154 => Block::Leaves,
            155 => Block::Dirt,
            156 => Block::SoulSand,
            157 if block == Block::Shroomlight => Block::Glowstone,
            157 => Block::Netherrack,
            158 if block.nether_vine() != 0 => Block::Vines,
            158 => Block::TallGrass,
            _ => return None,
        });
    }
    if block.is_inscription_addition() && !items.supports_inscriptions() {
        return Some(match block.launch_id() {
            // A newly placed beam or narrow iron chain can obstruct the
            // player. A full solid proxy prevents walking through it.
            213 | 214 => Block::Stone,
            _ if block.is_waterlogged() => Block::Water,
            68 => Block::WallSign,
            _ => Block::StandingSign,
        });
    }
    if block.is_switch_addition() && !items.supports_switches() {
        return block.old_switch(items.allows(Stack::one(178)));
    }
    let old = items == ItemSet::Original;
    let joinery = block.is_joinery() && !items.supports_joinery();
    if joinery && !matches!(block.launch_id(), 138 | 141) {
        return Some(match block {
            Block::BambooShoot => Block::Air,
            Block::BambooPlanks | Block::BambooMosaic => Block::Planks,
            b if b.launch_id() == 204 => Block::Log,
            b => b.old_fixture().unwrap_or(Block::Stone),
        });
    }
    let newer_wood = matches!(block.launch_id(), 138 | 141)
        && (joinery || block.variant() >= 3 && !items.supports_timber());
    match block.launch_id() {
        142..=144 if old => Some(Block::Stone),
        180 if !items.supports_elixirs() => block.carrot_age().map(Block::wheat),
        181 if !items.supports_elixirs() => Some(Block::Stone),
        // Old readers know the original one-cell bed. It shares the saw's
        // solid 9/16 height. Never run a bed action against this placeholder.
        149 if !items.allows(Stack::one(149)) => Some(Block::Bed),
        138
        | 145
        | 147
        | 164
        | 169
        | 175
        | 224
        | 244
        | 4115..=4117
        | 4126..=4128
        | 4139..=4141
        | 4150
        | 4153
        | 4156
        | 4160
        | 4219
            if newer_wood || !items.allows(Stack::one(block.launch_id())) =>
        {
            let slab = if block.is_double_slab() {
                Block::DoubleSlab
            } else if block.is_upper_slab() {
                if old {
                    return Some(Block::Stone);
                }
                Block::UpperSlab
            } else {
                Block::Slab
            };
            Some(slab.with_waterlogged(!old && block.is_waterlogged()))
        }
        141
        | 146
        | 148
        | 165
        | 170
        | 176
        | 225
        | 245
        | 4118..=4120
        | 4129..=4131
        | 4142..=4144
        | 4151
        | 4157
        | 4161
        | 4220
            if newer_wood || !items.allows(Stack::one(block.launch_id())) =>
        {
            let step = block.stair()?;
            if old && step.upper {
                return Some(Block::Stone);
            }
            Some(
                Block::CobbleStairs
                    .stair()?
                    .block(step.facing, step.upper, !old && step.wet),
            )
        }
        id if block.is_quarry() && !items.allows(Stack::one(id)) => Some(match block {
            Block::RedSand => Block::Sand,
            Block::PolishedBlackstonePressurePlate => Block::StonePlate,
            Block::DownPolishedBlackstonePressurePlate => Block::DownStonePlate,
            b if b.is_wall() => Block::CobblestoneWall.with_waterlogged(b.is_waterlogged()),
            _ => Block::Stone,
        }),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<S> Simulation<S> {
    pub(crate) fn check_terrain(&self, protocol: u32) -> Result<()> {
        use rustcraft_voxel::Generator;
        let home = self.layers[&Dimension::Overworld].world.generator();
        // A Trials home shares the Nether and End with CopperVeins. Test
        // the newest family first, before inspecting those parked layers.
        if self
            .layers
            .values()
            .any(|layer| layer.world.generator() == Generator::Trials)
        {
            ensure!(
                matches!(
                    protocol,
                    crate::wire::AGENT_PROTOCOL | crate::TRIAL_PROTOCOL
                ),
                "Update RustCraft to join. This world requires newer terrain support."
            );
            return Ok(());
        }
        // All three dimensions use the peer's generator, including parked
        // layers that can become active without a fresh admission.
        if self.layers.values().any(|layer| {
            matches!(
                layer.world.generator(),
                Generator::CopperVeins
                    | Generator::CopperVeinsWilderness
                    | Generator::NetherOres
                    | Generator::NetherOresWilderness
                    | Generator::FurnishedEnd
            )
        }) {
            ensure!(
                matches!(
                    protocol,
                    crate::wire::AGENT_PROTOCOL | crate::VEIN_PROTOCOL | crate::TRIAL_PROTOCOL
                ),
                "Update RustCraft to join. This world requires newer terrain support."
            );
            return Ok(());
        }
        let supported = match home {
            Generator::Tall | Generator::TallWilderness => protocol == crate::HEIGHT_PROTOCOL,
            Generator::Cages => matches!(protocol, crate::CAGE_PROTOCOL | crate::HEIGHT_PROTOCOL),
            Generator::Natural | Generator::NaturalWilderness => {
                matches!(
                    protocol,
                    crate::NATURAL_PROTOCOL | crate::CAGE_PROTOCOL | crate::HEIGHT_PROTOCOL
                )
            }
            Generator::Landmarks => {
                matches!(
                    protocol,
                    crate::LANDMARK_PROTOCOL
                        | crate::NATURAL_PROTOCOL
                        | crate::CAGE_PROTOCOL
                        | crate::HEIGHT_PROTOCOL
                )
            }
            _ => true,
        };
        ensure!(
            supported
                || matches!(
                    protocol,
                    crate::wire::AGENT_PROTOCOL
                        | crate::wire::BLOCK_PROTOCOL
                        | crate::VEIN_PROTOCOL
                        | crate::TRIAL_PROTOCOL
                ),
            "Update RustCraft to join. This world requires newer terrain support."
        );
        Ok(())
    }

    pub(crate) fn check_legacy(&self, id: &Id, items: ItemSet) -> Result<()> {
        ensure!(
            items != ItemSet::Original
                || !self.layers[&Dimension::Overworld]
                    .world
                    .generator()
                    .has_emeralds(),
            "Update RustCraft to join. This world requires emerald support."
        );
        ensure!(
            !self.layers[&Dimension::Overworld]
                .world
                .generator()
                .has_mason_houses()
                || items.allows(Stack::one(149)),
            "Update RustCraft to join. This world requires stonecutter support."
        );
        ensure!(
            items.supports_timber()
                || !self.layers[&Dimension::Overworld]
                    .world
                    .generator()
                    .has_woodlands(),
            "Update RustCraft to join. This world requires woodland support."
        );
        // A fence cannot represent a wall's wider center, lowered gates
        // or contained source. Check all dimensions, including unloaded
        // column edits on a restored server. Walls never generate naturally.
        ensure!(
            items.allows(Stack::one(150))
                || !self.layers.values().any(|layer| {
                    layer
                        .world
                        .edited_positions()
                        .any(|pos| layer.world.column_edits(pos).any(|(_, b)| b.is_wall()))
                }),
            "Update RustCraft to join. This world contains masonry walls."
        );
        ensure!(
            items.allows(Stack::one(161))
                || !self
                    .layers
                    .values()
                    .any(|l| l.world.generator().has_quarry()),
            "Update RustCraft to join. This world requires quarry terrain."
        );
        ensure!(
            items.supports_joinery()
                || !self
                    .layers
                    .values()
                    .any(|l| l.world.generator().has_bamboo()),
            "Update RustCraft to join. This world requires bamboo terrain."
        );
        ensure!(
            items.supports_gardens()
                || !self
                    .layers
                    .values()
                    .any(|l| l.world.generator().has_gardens()),
            "Update RustCraft to join. This world requires lush cave terrain."
        );
        ensure!(
            items.supports_corals()
                || !self
                    .layers
                    .values()
                    .any(|l| l.world.generator().has_reefs()),
            "Update RustCraft to join. This world requires reef terrain."
        );
        ensure!(
            items.supports_apiary()
                || !self
                    .layers
                    .values()
                    .any(|l| l.world.generator().has_apiaries()),
            "Update RustCraft to join. This world requires bee nest terrain."
        );
        // Unlike the new ceiling and wall mounts, the original button is
        // always drawn on the floor. All other added shapes have proxies.
        ensure!(
            items.allows(Stack::one(178))
                || !self
                    .layers
                    .values()
                    .any(|layer| layer.world.edited_positions().any(|pos| layer
                        .world
                        .column_edits(pos)
                        .any(|(_, b)| matches!(b.launch_id(), 178 | 206)))),
            "Update RustCraft to join. This world contains mounted blackstone buttons or wooden buttons."
        );
        ensure!(
            items.supports_inscriptions()
                || !self
                    .layers
                    .values()
                    .any(|layer| layer.world.edited_positions().any(|pos| layer
                        .world
                        .column_edits(pos)
                        .any(|(_, b)| matches!(b.launch_id(), 213 | 214 | 254)))),
            "Update RustCraft to join. This world contains chains or wall hanging signs."
        );
        ensure!(
            !self.explorers.get(id).is_some_and(|a| carrying(a, items)
                || (items != ItemSet::Current
                    && matches!(
                        a.station,
                        Station::Cartography(..)
                            | Station::Loom(_)
                            | Station::Crafter(..)
                            | Station::Dropper(_)
                    ))
                || (matches!(a.station, Station::Workshop(..) | Station::Beacon(_))
                    && items != ItemSet::Current)
                || (matches!(a.station, Station::Stonecutter(_))
                    && !items.allows(Stack::one(149)))),
            "Update RustCraft to join. Your saved inventory includes newer items."
        );
        Ok(())
    }

    pub(crate) fn placement_warning(&self, id: &Id) -> bool {
        self.online
            .get(id)
            .is_some_and(|p| p.placement_warning.is_some())
    }

    pub(crate) fn take_placement_warning(&mut self, id: &Id) -> Option<&'static str> {
        self.online.get_mut(id)?.placement_warning.take()
    }

    pub(crate) fn set_item_set(&mut self, id: Id, items: ItemSet) {
        let actor = self.explorers.get_mut(&id).expect("admitted explorer");
        actor.item_set = items;
        // A hot checkpoint can still contain an open window from a newer
        // session. Return its cursor before handing controls to an old peer.
        let projected_furnace = items != ItemSet::Current
            && matches!(actor.station, Station::Furnace(p) if self.layers[&actor.journey.dimension].world.edited_block(p)
                .is_some_and(|b| proxy(b, items).is_some()));
        if projected_furnace
            || (items != ItemSet::Current
                && matches!(actor.station, Station::Dropper(_) | Station::Crafter(..)))
            || (!items.supports_stands() && matches!(actor.station, Station::Brew(_)))
            || (!items.supports_hoppers()
                && matches!(actor.station, Station::Hopper(_) | Station::HopperCart(_)))
        {
            let layer = self
                .layers
                .get_mut(&actor.journey.dimension)
                .expect("loaded dimension");
            layer.life.close(actor, self.online[&id].player.feet);
        }
    }
}

/// Check the authoritative station at action time, even if a co-player
/// changed its contents after the older player opened the window.
pub(super) fn action(
    life: &Life,
    a: &Explorer,
    world: &World,
    aim: &Aim,
    mine: bool,
    cmd: Option<Command>,
) -> (bool, Option<Command>) {
    use Command::*;
    let items = a.item_set;
    let unavailable = |cell, block: Block| {
        (block == Block::SquidSpawner
            && !items.supports_glow_squid()
            && life
                .configured_egg(cell, block)
                .is_some_and(|egg| egg.kind == rustcraft_survival::life::Creature::GlowSquid))
            || proxy(block, items).is_some()
            || block.door_partner(cell).is_some_and(|(other, _)| {
                world
                    .loaded_block(other)
                    .is_some_and(|b| proxy(b, items).is_some())
            })
    };
    let protected = (mine || matches!(cmd, Some(PickBlock)))
        && aim.hit.is_some_and(|(cell, _)| {
            world.loaded_cell(cell).is_some_and(|block| {
                unavailable(cell, block)
                    || (block.launch_id() == 23
                        && life
                            .machines
                            .dispenser_stacks(cell)
                            .any(|(id, meta, count)| !items.allows(Stack { id, meta, count })))
                    || (block.launch_id() == 117 && locked_stand(life, cell, items))
                    || (block.is_chest() && locked_chest(life, cell, items))
                    || (block.launch_id() == 210
                        && !life.hopper_accessible(&Station::Hopper(cell), items))
                    || (block.is_furnace()
                        && life.furnace_at(cell).is_some_and(|f| smelting(f, items)))
            })
        });
    let cmd = cmd.filter(|&action| match action {
        Dismount | HorseSlot { .. } => items.supports_horses(),
        PickBlock => !protected,
        WriteBook { .. } | TurnPage { .. } | TakeBook { .. } => items == ItemSet::Current,
        Finish(request) => items==ItemSet::Current && request.input.iter().all(|&s|s.valid()),
        Workshop(..) | Beacon { .. } => items == ItemSet::Current,
        Cut(cut) => {
            items.allows(Stack::one(149)) && items.allows(cut.input) && items.allows(cut.result)
        }
        // Projected cells are read-only. In particular an older player
        // cannot drain a waterlogged shape or act through a substituted bed.
        Use | RepeatUse | Attack if items != ItemSet::Current => {
            !aim.hit.is_some_and(|(cell, adjacent)| {
                use rustcraft_survival::fish;
                // Keep explicit cave and void air read-only on old palettes.
                let face = world.loaded_cell(cell);
                // The bucket can reach a different cell than a placed block.
                let held = a.pack.items.belt.get(aim.slot).copied().flatten()
                    .filter(|_| matches!(action, Use)).map(|stack| stack.id);
                let bucket = held.zip(face).and_then(|(id, block)| {
                    rustcraft_survival::placement::bucket_target(id, block, (cell, adjacent))
                });
                face.is_some_and(|b| {
                    unavailable(cell, b)
                        || (!items.supports_stands()
                            && b.launch_id() == 117
                            && !matches!(action, Attack))
                }) || (bucket.map_or(aim.can_place, |at| at == adjacent)
                    && world.loaded_cell(adjacent).is_some_and(|b| {
                        (b.is_joinery() && !items.supports_joinery())
                            || (b.is_switch_addition() && !items.supports_switches())
                            || (b.is_inscription_addition() && !items.supports_inscriptions())
                            || (b.is_garden() && !items.supports_gardens())
                            || (b.coral().is_some() && !items.supports_corals())
                            || b.state_id() >= Block::PackedMud.state_id()
                            || (!items.supports_copper() && b.is_copper_addition())
                            || (!items.supports_apiary() && (b.bee_home() || matches!(b,Block::BeeSpawner|Block::HoneyBlock)))
                            // Indirect pours can also upgrade raw oak into a wet pose.
                            || (b.is_sign() && !items.supports_inscriptions() && matches!(held,Some(326|fish::REEF_BUCKET..=fish::PUFFER_BUCKET)))
                            // A filled fish bucket can also waterlog a track.
                            || (b.launch_id() == 211
                                && !items.supports_hoppers()
                                && matches!(held, Some(326 | fish::REEF_BUCKET..=fish::PUFFER_BUCKET)))
                    }))
            })
        }
        CreativeSlot(i)
        | CreativeAssign(i, _)
        | CreativePick(i, _)
        | CatalogSlot { index: Some(i), .. } => items.palette(usize::from(i)).is_some(),
        Click(..) | QuickMove(_) | MoveStack(..) | SwapBelt(..) | TakeOutput(_) | Spread(_) => {
            match a.station {
                Station::Dropper(_) | Station::Crafter(..) => items == ItemSet::Current,
                Station::Brew(p) => items.supports_stands() && !locked_stand(life, p, items),
                Station::Chest(_) => life.viewer_storage(a).into_iter().flatten().flatten().all(|s| items.allows(s)),
                Station::Hopper(_) | Station::HopperCart(_) => life.hopper_accessible(&a.station,items),
                Station::Furnace(p) => world.edited_block(p).is_none_or(|b| proxy(b, items).is_none())
                    && life.furnace_at(p).is_none_or(|f| !smelting(f, items)),
                Station::Pack | Station::Table(_)
                    if matches!(
                        action,
                        Click(Slot::CraftResult, _)
                            | QuickMove(Slot::CraftResult)
                            | MoveStack(Slot::CraftResult, _)
                            | SwapBelt(Slot::CraftResult, _)
                            | TakeOutput(Slot::CraftResult)
                    ) =>
                {
                    a.pack
                        .grid
                        .result(matches!(a.station, Station::Table(_)))
                        .is_none_or(|s| items.allows(s))
                }
                _ => true,
            }
        }
        _ => true,
    });
    (mine && !protected, cmd)
}

#[cfg(not(target_arch = "wasm32"))]
impl Frame {
    /// Sentry kinds and lift were introduced with the trial scene. Strip
    /// their enum values before encoding either historic transport family.
    pub(crate) fn hide_sentries(&mut self) {
        use rustcraft_survival::{
            alchemy::Effect,
            life::{Body, Creature},
        };
        let mut hidden = std::collections::BTreeSet::new();
        self.entities.retain(|e| {
            if matches!(
                e.body,
                Body::Creature(Creature::Shulker)
                    | Body::Young(Creature::Shulker)
                    | Body::ShulkerBullet { .. }
            ) {
                hidden.insert(e.id);
                return false;
            }
            true
        });
        if !hidden.is_empty() {
            self.courting.retain(|id| !hidden.contains(id));
        }
        self.explorer
            .gear
            .effects
            .retain(|d| d.effect != Effect::Levitation);
        let strip = |s: &mut rustcraft_survival::life::Status| {
            if s.effect == Some(Effect::Levitation) {
                s.effect = None;
            }
        };
        self.elixirs.peers.iter_mut().for_each(strip);
        // Peer statuses are positional. Creature statuses are sparse and
        // an empty record is invalid for both scene encodings.
        self.elixirs.creatures.retain_mut(|(id, status)| {
            strip(status);
            *status != Default::default() && !hidden.contains(id)
        });
    }

    pub(crate) fn legacy_view(&mut self, items: ItemSet, warned: &mut bool) {
        use rustcraft_survival::life::{Body, Creature};

        let mut affected = false;
        if items != ItemSet::Current {
            use rustcraft_survival::alchemy::Effect;
            let channel = |e| matches!(e, Effect::Haste | Effect::ConduitPower);
            self.explorer.gear.effects.retain(|d| !channel(d.effect));
            for status in self
                .elixirs
                .peers
                .iter_mut()
                .chain(self.elixirs.creatures.iter_mut().map(|(_, s)| s))
            {
                if status.effect.is_some_and(channel) {
                    status.effect = None;
                }
            }
            if matches!(self.explorer.station, Station::Beacon(_)) {
                self.explorer.station = Station::Closed;
                affected = true;
            }
            self.explorer.books = Default::default();
            self.furnishings.shelves.clear();
            self.furnishings.pots.clear();
            self.furnishings.banners.clear();
            // Old readers interpret Frost Walker as broken boots and reject
            // patterned pot metadata. Hide these only in this viewer's copy.
            let hide_stack = |s: Stack| {
                s.id == 403 || s.frost_walker_boots() != 0 || (s.id == 4328 && s.meta != 0)
            };
            let furnace = self
                .furnace
                .iter_mut()
                .flat_map(|f| [&mut f.input, &mut f.output, &mut f.fuel]);
            for slot in self.chest.iter_mut().flatten().chain(furnace) {
                if slot.is_some_and(hide_stack) {
                    *slot = None;
                    affected = true;
                }
            }
            self.entities.retain(|e| {
                let hide = matches!(e.body, Body::Drop(stack) if hide_stack(stack));
                affected |= hide;
                !hide
            });
            self.collections.retain(|c| {
                !matches!(c.kind, rustcraft_survival::life::Collected::Item { stack, .. } if hide_stack(stack))
            });
            for peer in &mut self.peers {
                if peer.held.is_some_and(hide_stack) {
                    peer.held = None;
                    affected = true;
                }
                if matches!(peer.armor[0], 4320..=4326) {
                    peer.armor[0] = 0;
                    affected = true;
                }
            }
            self.devices
                .retain(|event| !event.sound.requires_block_palette());
        }
        // The one-shot placement sound carries the original state number,
        // independently of the terrain patches projected below.
        if items != ItemSet::Current
            && self
                .placement
                .is_some_and(|(_, id)| id >= Block::PackedMud.state_id())
        {
            self.placement = None;
            affected = true;
        }
        if !items.supports_hoppers() {
            for e in &mut self.entities {
                if let Body::Vehicle(kind, _) = &mut e.body
                    && kind.hopper()
                {
                    *kind = rustcraft_voxel::vehicles::VehicleKind::ChestCart;
                    affected = true;
                }
            }
            if matches!(
                self.explorer.station,
                Station::Hopper(_) | Station::HopperCart(_)
            ) {
                self.explorer.station = Station::Closed;
                self.chest = None;
                affected = true;
            }
            if self.placement.is_some_and(|(_, id)| {
                Block::from_state_id(id).is_some_and(|b| matches!(b.launch_id(), 210 | 211))
            }) {
                self.placement = None;
                affected = true;
            }
        } else if matches!(
            self.explorer.station,
            Station::Hopper(_) | Station::HopperCart(_)
        ) && let Some(slots) = &mut self.chest
        {
            // Earlier readers validate all five slots before accepting this frame.
            // Mask the unavailable stacks only in this visitor's copy.
            for slot in slots {
                if slot.is_some_and(|s| !items.allows(s)) {
                    *slot = None;
                    affected = true;
                }
            }
        }
        if !items.supports_stands() {
            self.brewing = Default::default();
            if matches!(self.explorer.station, Station::Brew(_)) {
                self.explorer.station = Station::Closed;
                self.explorer.gear.stand = None;
                affected = true;
            }
        }
        if !items.supports_elixirs() {
            use rustcraft_survival::alchemy::Effect;
            self.elixirs = Default::default();
            self.explorer.gear.effects.retain(|d| {
                matches!(
                    d.effect,
                    Effect::Speed
                        | Effect::Slowness
                        | Effect::Strength
                        | Effect::Healing
                        | Effect::Harming
                        | Effect::Regeneration
                        | Effect::FireResistance
                        | Effect::Weakness
                        | Effect::Poison
                        | Effect::Hunger
                        | Effect::Nausea
                        | Effect::WaterBreathing
                )
            });
            if self
                .explorer
                .gear
                .stand
                .as_ref()
                .is_some_and(|s| !s.accessible(items))
            {
                self.explorer.gear.stand = None;
                affected = true;
            }
        }
        if !items.supports_gardens() {
            use rustcraft_voxel::machines::DeviceSound;
            self.devices.retain(|e| {
                !matches!(
                    e.sound,
                    DeviceSound::Dripleaf(_) | DeviceSound::GardenFall(_)
                )
            });
            self.field_actions.retain(|(_, a)| {
                !matches!(
                    a,
                    FieldAction::ClipVine | FieldAction::PickBerries | FieldAction::Flatten
                )
            });
        }
        if !items.supports_corals() {
            use rustcraft_voxel::machines::DeviceSound::CoralFall;
            self.devices
                .retain(|event| !matches!(event.sound, CoralFall(_)));
        }
        if !items.supports_inscriptions() {
            use rustcraft_voxel::machines::DeviceSound::{BeamFall, ChainFall};
            self.devices
                .retain(|event| !matches!(event.sound, BeamFall(_) | ChainFall));
        }
        if items.supports_joinery() && !items.supports_switches() {
            for event in &mut self.devices {
                event.sound = event.sound.before_switches();
            }
        } else if !items.supports_joinery() {
            self.devices.retain_mut(|event| {
                let Some(sound) = event.sound.legacy() else {
                    return false;
                };
                event.sound = sound;
                true
            });
        }
        if !items.supports_copper() {
            self.devices.retain(|e| {
                !matches!(
                    e.sound,
                    rustcraft_voxel::machines::DeviceSound::CopperFall(_)
                        | rustcraft_voxel::machines::DeviceSound::CopperHinge { .. }
                )
            });
            self.field_actions.retain(|(_, a)| {
                !matches!(
                    a,
                    FieldAction::Scrape | FieldAction::RemoveWax | FieldAction::Wax
                )
            });
            if self.placement.is_some_and(|(_, id)| {
                Block::from_state_id(id).is_some_and(Block::is_copper_addition)
            }) {
                self.placement = None;
                affected = true;
            }
        }
        if !items.supports_apiary() {
            self.devices
                .retain(|e| !matches!(e.sound, rustcraft_voxel::machines::DeviceSound::Apiary(_)));
            let mut hidden = std::collections::BTreeSet::new();
            self.entities.retain(|e| {
                if e.bee() {
                    hidden.insert(e.id);
                    return false;
                }
                if matches!(e.body,Body::Drop(s) if s.apiary_item()) {
                    affected = true;
                    return false;
                }
                true
            });
            if !hidden.is_empty() {
                self.courting.retain(|id| !hidden.contains(id));
                self.elixirs
                    .creatures
                    .retain(|(id, _)| !hidden.contains(id));
                affected = true;
            }
            for peer in &mut self.peers {
                if peer.held.is_some_and(Stack::apiary_item) {
                    peer.held = None;
                    affected = true;
                }
            }
            self.collections.retain(|c| {
                !matches!(c.kind,
                rustcraft_survival::life::Collected::Item{stack,..} if stack.apiary_item())
            });
            if self.placement.is_some_and(|(_, id)| {
                Block::from_state_id(id).is_some_and(|b| {
                    b.bee_home() || matches!(b, Block::BeeSpawner | Block::HoneyBlock)
                })
            }) {
                self.placement = None;
                affected = true;
            }
        }
        if items != ItemSet::Current
            && matches!(
                self.interaction.notice,
                Some((
                    rustcraft_survival::life::Feedback::AnchorSet
                        | rustcraft_survival::life::Feedback::AnchorMissing,
                    _
                ))
            )
        {
            self.interaction.notice = None;
        }
        if !items.supports_glow_squid() {
            if matches!(
                self.interaction.notice,
                Some((rustcraft_survival::life::Feedback::SignGlow(_), _))
            ) {
                self.interaction.notice = None;
            }
            self.field_actions
                .retain(|(_, a)| !matches!(a, FieldAction::Ink { .. }));
            for e in &mut self.entities {
                if e.glow_squid() {
                    e.body = Body::Creature(Creature::Squid);
                    e.fleece = 0;
                    affected = true;
                }
            }
            self.fish.cages.retain(|&(_, egg)| egg != 125);
        }
        if !items.supports_fish() {
            use rustcraft_survival::alchemy::Effect;
            // An earlier client cannot decode new enum values, even if
            // the dose was taken before reconnecting.
            self.explorer
                .gear
                .effects
                .retain(|d| !matches!(d.effect, Effect::Nausea | Effect::WaterBreathing));
            self.entities.retain(|e| {
                let fish = matches!(e.body, Body::Creature(k) | Body::Young(k) if k.fish());
                affected |= fish;
                !fish
            });
        }
        if !items.supports_horses() {
            self.entities.retain(|e| {
                if matches!(
                    e.body,
                    Body::Creature(Creature::Horse) | Body::Young(Creature::Horse)
                ) {
                    affected = true;
                    false
                } else {
                    true
                }
            });
            self.courting.retain(|&id| self.horses.animal(id).is_none());
        }
        if items != ItemSet::Current {
            let mut hidden = std::collections::BTreeSet::new();
            self.entities.retain(|e| {
                let incubated = matches!(e.body, Body::Young(k) | Body::Creature(k)
                    if k.incubated());
                if incubated {
                    hidden.insert(e.id);
                }
                !incubated
            });
            if !hidden.is_empty() {
                self.courting.retain(|id| !hidden.contains(id));
                self.elixirs
                    .creatures
                    .retain(|(id, _)| !hidden.contains(id));
                affected = true;
            }
            for entity in &mut self.entities {
                if let Body::FallingBlock { id, .. } = &mut entity.body {
                    *id = match *id {
                        163 if !items.allows(Stack::one(163)) => 12,
                        4296..=4298 | 4335 | 4379 | 4388 => 12,
                        4336 => 13,
                        _ => continue,
                    };
                    affected = true;
                }
            }
        }
        for patch in &mut self.patches {
            for (_, state) in &mut patch.cells {
                if let Some(block) = Block::from_state_id(*state).and_then(|b| proxy(b, items)) {
                    *state = block.state_id();
                    affected = true;
                }
            }
        }
        for note in &mut self.notes {
            if (!items.supports_copper() && note.instrument.trumpet().is_some())
                || (note.instrument == Instrument::Guitar && !items.allows(Stack::one(145)))
                || (note.instrument == Instrument::Bit && items == ItemSet::Original)
                || (matches!(
                    note.instrument,
                    Instrument::Banjo | Instrument::Xylophone | Instrument::Chime
                ) && items != ItemSet::Current)
            {
                note.instrument = Instrument::Harp;
                affected = true;
            }
        }
        // Numeric stack IDs survive on every version. Show an unknown
        // item instead of the price or name of a substitute.
        if !*warned
            && (affected
                || self
                    .peers
                    .iter()
                    .any(|p| p.held.is_some_and(|s| !items.allows(s)))
                || self
                    .entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if !items.allows(s)))
                || self
                    .chest
                    .iter()
                    .flatten()
                    .flatten()
                    .any(|&s| !items.allows(s))
                || self.furnace.as_ref().is_some_and(|f| smelting(f, items)))
        {
            self.chat.push("Update RustCraft to see horses and fish and use newer items. Some blocks appear as stone, cutters as read-only beds, hoppers as read-only cauldrons, notes as harp. Containers with newer items are read-only.".into());
            *warned = true;
        }
    }
}

#[test]
fn profile_notes_keep_their_pitch_and_use_a_known_instrument_on_older_clients() -> Result<()> {
    use rustcraft_voxel::machines::{DeviceEvent, DeviceSound, Note, ResourceSound};
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    realm.join(id, "Player".into(), 2)?;
    for protocol in [
        crate::TRIAL_PROTOCOL,
        crate::VEIN_PROTOCOL,
        crate::BLOCK_PROTOCOL,
        crate::NATURAL_PROTOCOL,
        crate::CHEST_PROTOCOL,
        crate::COPPER_PROTOCOL,
        crate::CORAL_PROTOCOL,
    ] {
        let tier = crate::wire::item_set(protocol);
        let mut frame = realm
            .frame(&id, &mut Baseline::default())?
            .with_protocol(protocol);
        frame.placement = Some((1, Block::HayBlockX.state_id()));
        let sounds = [
            DeviceSound::Lever(true),
            DeviceSound::TripwireAttach,
            DeviceSound::TripwireDetach,
            DeviceSound::TripwireClick(true),
            DeviceSound::TripwireClick(false),
            DeviceSound::MudFall(false),
            DeviceSound::MudFall(true),
            DeviceSound::PotFall,
            DeviceSound::ResourceFall(ResourceSound::Grass),
            DeviceSound::CopperFall(rustcraft_voxel::CopperSound::Chain),
            DeviceSound::CopperFall(rustcraft_voxel::CopperSound::Bulb),
            DeviceSound::CopperBulb(false),
            DeviceSound::CopperBulb(true),
        ];
        frame.devices = sounds
            .into_iter()
            .map(|sound| DeviceEvent {
                at: [0, 110, 0],
                tick: 1,
                sound,
            })
            .collect();
        frame.notes = [Block::HayBlock, Block::BoneBlock, Block::PackedIce]
            .into_iter()
            .map(|b| Note {
                at: [0, 110, 0],
                tick: 1,
                pitch: 14,
                instrument: Instrument::above(b),
            })
            .collect();
        let mut warned = false;
        frame.legacy_view(tier, &mut warned);
        assert_eq!(
            frame.placement,
            (tier == ItemSet::Current).then_some((1, Block::HayBlockX.state_id()))
        );
        let expected = if tier == ItemSet::Current {
            &sounds[..]
        } else {
            &sounds[..1]
        };
        assert_eq!(
            frame
                .devices
                .iter()
                .map(|event| event.sound)
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(frame.notes.len(), 3);
        for (note, voice) in
            frame
                .notes
                .iter()
                .zip([Instrument::Banjo, Instrument::Xylophone, Instrument::Chime])
        {
            assert_eq!(note.pitch, 14);
            assert_eq!(
                note.instrument,
                if tier == ItemSet::Current {
                    voice
                } else {
                    Instrument::Harp
                }
            );
        }
    }
    Ok(())
}

#[test]
fn added_blocks_are_read_only_on_older_palettes_even_through_buckets_and_crafting() {
    use rustcraft_survival::stonecutting::{Cut, Target};
    let mut world = World::new(43);
    let life = Life::default();
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    for i in (1292..=1321).chain(1430..=1583) {
        let stack = ItemSet::Current.palette(i).unwrap();
        assert!(stack.requires_block_palette());
        for older in [ItemSet::Chest, ItemSet::Copper, ItemSet::Original] {
            assert!(!older.allows(stack));
            assert_eq!(older.palette(i), None);
        }
    }
    // The recipe ingredients are both known to the previous client.
    actor.item_set = ItemSet::Chest;
    actor.station = Station::Pack;
    actor.pack.grid.slots[0] = Some(Stack::one(156));
    actor.pack.grid.slots[1] = Some(Stack::one(296));
    assert_eq!(actor.pack.grid.result(false), Some(Stack::one(242)));
    for c in [
        Command::Finish(rustcraft_survival::stations::Finish {
            station: [0, 116, 0],
            input: [
                Stack {
                    meta: 1,
                    ..Stack::one(358)
                },
                Stack::one(339),
            ],
            pattern: 0,
            target: Target::Cursor,
        }),
        Command::CreativeSlot(1292),
        Command::CreativeSlot(1297),
        Command::CreativeSlot(1310),
        Command::Click(Slot::CraftResult, false),
        Command::QuickMove(Slot::CraftResult),
        Command::SwapBelt(Slot::CraftResult, 0),
        Command::TakeOutput(Slot::CraftResult),
        Command::Cut(Cut {
            station: [0, 116, 0],
            input: Stack::one(243),
            result: Stack::one(246),
            target: Target::Inventory,
        }),
    ] {
        assert!(
            action(&life, &actor, &world, &aim, false, Some(c))
                .1
                .is_none(),
            "{c:?}"
        );
    }
    actor.station = Station::Closed;
    actor.pack.items.belt[0] = Some(Stack::one(326));
    for &b in Block::ALL
        .iter()
        .filter(|b| b.state_id() >= Block::PackedMud.state_id())
    {
        assert!(proxy(b, ItemSet::Current).is_none());
        assert!(proxy(b, ItemSet::Chest).is_some());
        if let Some(banner) = b.banner() {
            let old = proxy(b, ItemSet::Original).unwrap();
            assert_eq!(
                old,
                if banner.wall {
                    Block::WallSign
                } else {
                    Block::StandingSign
                }
            );
            let sign = proxy(b, ItemSet::Chest).unwrap().sign().unwrap();
            assert_eq!(sign.mount.side(), banner.wall);
            assert_eq!(sign.rotation, banner.rotation);
        }
        world.set(0, 116, 0, b);
        for cmd in [
            Command::Use,
            Command::RepeatUse,
            Command::Attack,
            Command::PickBlock,
        ] {
            let (mine, cmd) = action(&life, &actor, &world, &aim, true, Some(cmd));
            assert!(!mine && cmd.is_none(), "{b:?}");
        }
        world.set(0, 116, 0, Block::Stone);
        world.set(0, 116, 1, b);
        let blocked = Aim {
            can_place: false,
            ..aim
        };
        assert!(
            action(&life, &actor, &world, &blocked, false, Some(Command::Use))
                .1
                .is_none(),
            "{b:?}"
        );
    }
    for id in [287, 642] {
        assert!(ItemSet::Chest.allows(Stack::one(id)));
        assert_eq!(ItemSet::Original.allows(Stack::one(id)), id == 287);
    }
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 247 | 248))
    {
        let fallback = proxy(b, ItemSet::Original).unwrap();
        assert_eq!(
            fallback,
            if b.launch_id() == 247 {
                Block::StoneButton
            } else {
                Block::RedstoneWire
            }
        );
        if b.launch_id() == 247 {
            assert_eq!(proxy(b, ItemSet::Chest).unwrap().support(), b.support());
        }
    }
    assert!(!carrying(&actor, ItemSet::Chest));
    let mut ender = [None; 27];
    ender[26] = Some(Stack::one(246));
    actor.restore_ender_slots(ender);
    assert!(carrying(&actor, ItemSet::Chest));
    assert!(!carrying(&actor, ItemSet::Current));
}

#[test]
fn shulker_boxes_are_read_only_solid_proxies_for_older_palettes() {
    let mut world = World::new(43);
    let life = Life::default();
    let mut actor = Explorer::default();
    let p = [0, 116, 0];
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((p, [0, 116, 1])),
        can_place: true,
    };
    let mut poses = 0;
    for &block in Block::ALL.iter().filter(|b| b.is_shulker_box()) {
        poses += 1;
        world.set(p[0], p[1], p[2], block);
        assert_eq!(proxy(block, ItemSet::Current), None);
        for items in [ItemSet::Chest, ItemSet::Original] {
            actor.item_set = items;
            assert_eq!(proxy(block, items), Some(Block::Stone));
            assert!(!items.allows(Stack::one(block.launch_id())));
            assert!(!items.allows(Stack::one(683)));
            for cmd in [Command::Use, Command::PickBlock, Command::Attack] {
                let (mine, cmd) = action(&life, &actor, &world, &aim, true, Some(cmd));
                assert!(!mine && cmd.is_none());
            }
        }
    }
    assert_eq!(poses, 102);
}

#[test]
fn pre_apiary_clients_cannot_create_or_edit_new_chest_variants() {
    for id in [95].into_iter().chain(239..=241).chain(621..=643) {
        let stack = Stack::one(id);
        assert!(ItemSet::Current.allows(stack));
        assert!(!ItemSet::Copper.allows(stack));
    }
    for id in 239..=241 {
        let block = Block::from_item(id, 0).unwrap();
        assert_eq!(proxy(block, ItemSet::Copper), Some(Block::Stone));
        assert_eq!(proxy(block, ItemSet::Current), None);
    }
}

#[test]
fn every_colored_shape_projects_to_a_readable_state_without_losing_a_supported_half_turn_or_water()
{
    let mut count = 0;
    for &b in Block::ALL {
        if !(145..=148).contains(&b.launch_id())
            && !(matches!(b.launch_id(), 138 | 141) && b.variant() >= 3)
        {
            continue;
        }
        count += 1;
        assert_eq!(proxy(b, ItemSet::Current), None);
        let old = proxy(b, ItemSet::Original).unwrap();
        assert!(old.state_id() < 187);
        let shown = proxy(b, ItemSet::Emeralds).unwrap();
        assert!(shown.state_id() < 941);
        assert_eq!(shown.is_waterlogged(), b.is_waterlogged());
        if let Some(stair) = b.stair() {
            let replacement = shown.stair().unwrap();
            assert_eq!(
                (stair.facing, stair.upper),
                (replacement.facing, replacement.upper)
            );
            if !stair.upper {
                assert_eq!(old.stair().unwrap().facing, stair.facing);
            }
        } else {
            assert_eq!(shown.is_upper_slab(), b.is_upper_slab());
            assert_eq!(shown.is_lower_slab(), b.is_lower_slab());
            assert_eq!(shown.is_double_slab(), b.is_double_slab());
        }
    }
    assert_eq!(count, 672 + 11 * 21);
}

#[test]
fn every_woodland_edit_has_a_readable_previous_view() {
    for b in Block::ALL.iter().copied().filter(|b| {
        (Block::StrippedOakLog.state_id()..=Block::TwistingVines25.state_id())
            .contains(&b.state_id())
    }) {
        assert_eq!(proxy(b, ItemSet::Current), None);
        let displayed = proxy(b, ItemSet::Fish).unwrap_or_else(|| panic!("{b:?}"));
        assert!(displayed.state_id() < Block::StrippedOakLog.state_id());
        assert_eq!(b.is_solid(), displayed.is_solid(), "{b:?}");
        assert_eq!(proxy(displayed, ItemSet::Fish), None);
    }
}

#[test]
fn quarry_replacements_are_read_only_and_keep_water_mounts_and_facing() {
    let mut world = World::with_generator(43, rustcraft_voxel::Generator::MasonVillages);
    let life = Life::default();
    let mut a = Explorer::default();
    a.item_set = ItemSet::Walls;
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    let mut seen = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_quarry()) {
        seen += 1;
        assert!(proxy(b, ItemSet::Current).is_none());
        let stand_in = proxy(b, a.item_set).unwrap();
        assert!(a.item_set.allows(Stack::one(stand_in.launch_id())));
        assert_eq!(b.is_waterlogged(), stand_in.is_waterlogged());
        assert_eq!(b.is_wall(), stand_in.is_wall());
        assert_eq!(b.is_upper_slab(), stand_in.is_upper_slab());
        assert_eq!(b.is_lower_slab(), stand_in.is_lower_slab());
        assert_eq!(b.is_double_slab(), stand_in.is_double_slab());
        assert_eq!(
            b.stair().map(|s| (s.upper, s.facing)),
            stand_in.stair().map(|s| (s.upper, s.facing))
        );
        world.set(0, 116, 0, b);
        for cmd in [
            Command::Use,
            Command::RepeatUse,
            Command::Attack,
            Command::PickBlock,
        ] {
            let (mine, cmd) = action(&life, &a, &world, &aim, true, Some(cmd));
            assert!(!mine && cmd.is_none(), "{b:?}");
        }
    }
    assert_eq!(seen, 601);
    world.set(0, 116, 0, Block::Stone);
    let (mine, cmd) = action(&life, &a, &world, &aim, true, Some(Command::Use));
    assert!(mine && matches!(cmd, Some(Command::Use)));
}

#[test]
fn earlier_clients_cannot_harvest_substituted_crops_or_mine_substituted_slime() {
    let mut w = World::new(43);
    let l = Life::default();
    let mut a = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    for (real, shown) in (0..=7)
        .map(|age| (Block::carrots(age), Block::wheat(age)))
        .chain([(Block::SlimeBlock, Block::Stone)])
    {
        w.set(0, 116, 0, real);
        assert!(proxy(real, ItemSet::Current).is_none());
        assert_eq!(real.is_solid(), shown.is_solid());
        for items in [
            ItemSet::Quarry,
            ItemSet::Timber,
            ItemSet::Fish,
            ItemSet::Original,
        ] {
            a.item_set = items;
            assert_eq!(proxy(real, items), Some(shown));
            assert!(proxy(shown, items).is_none());
            for cmd in [
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
                Command::PickBlock,
            ] {
                let (mine, cmd) = action(&l, &a, &w, &aim, true, Some(cmd));
                assert!(!mine && cmd.is_none(), "{real:?}");
            }
        }
    }
}

#[test]
fn buckets_cannot_overwrite_a_projected_neighbor_occupied_by_a_player() {
    use rustcraft_survival::placement;
    let mut player = Player::new(43);
    player.feet = [0.5, 115., 3.5];
    player.yaw = 0.;
    let mut visitor = player;
    visitor.feet = [0.5, 116.25, 1.5];
    let wall = [0, 116, 0];
    let adjacent = [0, 116, 1];
    for (items, projected, id) in [
        (ItemSet::GlowSquid, Block::BrainCoralFan, 326),
        (ItemSet::GlowSquid, Block::DeadFireCoralFan, 327),
        (ItemSet::Switches, Block::MossCarpet, 326),
        (ItemSet::Stillroom, Block::BambooButton, 327),
        (ItemSet::Elixirs, Block::BambooTrapdoorNorth, 326),
    ] {
        // The ray clears the plant or fitting. A second player occupies
        // the pour cell, so the normal block placement check fails.
        for (face, held, expected) in [
            (Block::Stone, id, None),
            (Block::UpperSlab, 326, Some(Block::WetUpperSlab)),
        ] {
            let mut world = World::with_generator(43, rustcraft_voxel::Generator::Quarry);
            world.set(0, 115, 1, Block::Stone);
            world.set(0, 116, 1, projected);
            world.set(0, 116, 0, face);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.item_set = items;
            actor.pack.items.belt[0] = Some(Stack::one(held));
            let target = placement::target(&mut world, &player, actor.pack.items.belt[0]).unwrap();
            assert_eq!(target.hit, (wall, adjacent), "{projected:?}");
            assert!(target.clear_of(&player));
            assert!(!target.clear_of(&visitor));
            let aim = Aim {
                feet: player.feet,
                direction: player.forward().to_array(),
                slot: 0,
                hit: Some(target.hit),
                can_place: target.clear_of(&visitor),
            };
            let (mine, cmd) = action(&life, &actor, &world, &aim, false, Some(Command::Use));
            let result = life.act_from(&mut world, &mut actor, aim, mine, cmd, Some(&player));
            assert_eq!(world.loaded_block(adjacent), Some(projected), "{items:?}");
            assert_eq!(world.loaded_block(wall), Some(expected.unwrap_or(face)));
            assert_eq!(result.changed, expected.map(|_| wall));
            let after = expected.map_or(held, |_| 325);
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(after)));
        }
    }
}

#[test]
fn garden_projections_preserve_items_and_block_edits_on_older_sessions() {
    let mut world = World::with_generator(43, rustcraft_voxel::Generator::Bamboo);
    let life = Life::default();
    let mut actor = Explorer::default();
    let hit = [0, 116, 0];
    let beside = [0, 116, 1];
    let mut aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, beside)),
        can_place: true,
    };
    let mut poses = 0;
    world.set(0, 116, 1, Block::Stone);
    for &plant in Block::ALL.iter().filter(|b| b.is_garden()) {
        poses += 1;
        world.set(0, 116, 0, plant);
        assert_eq!(proxy(plant, ItemSet::Current), None);
        let pile = Stack::one(plant.launch_id());
        assert!(ItemSet::Current.allows(pile));
        for items in [
            ItemSet::Original,
            ItemSet::Quarry,
            ItemSet::Joinery,
            ItemSet::Stillroom,
            ItemSet::Switches,
        ] {
            actor.item_set = items;
            let shown = proxy(plant, items).unwrap();
            assert!(items.allows(Stack::one(shown.launch_id())));
            assert!(proxy(shown, items).is_none());
            assert!(!items.allows(pile));
            assert_eq!(
                shown.is_solid(),
                plant.is_solid(),
                "{plant:?} shown as {shown:?}"
            );
            if plant.is_waterlogged() && !plant.is_solid() {
                assert_eq!(shown, Block::Water);
            }
            aim.hit = Some((hit, beside));
            for cmd in [
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
                Command::PickBlock,
            ] {
                let pair = action(&life, &actor, &world, &aim, true, Some(cmd));
                assert!(!pair.0 && pair.1.is_none(), "{plant:?}");
            }
            aim.hit = Some((beside, hit));
            let pair = action(&life, &actor, &world, &aim, false, Some(Command::Use));
            assert!(pair.1.is_none());
            assert_eq!(world.loaded_block(hit), Some(plant));
        }
    }
    assert_eq!(poses, 151);
}

#[test]
fn power_views_keep_compatible_half_water_face_and_light() {
    use Block::*;
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 4275) {
        let oak = proxy(b, ItemSet::Chest).unwrap();
        assert_eq!(oak.launch_id(), 96);
        assert_eq!(oak.is_waterlogged(), b.is_waterlogged());
        assert_eq!(oak.hatch_side(), b.hatch_side());
        let shape = |block| rustcraft_voxel::shape::at(block, [Air; 4], true);
        assert_eq!(shape(oak).parts(), shape(b).parts());
        let plain = proxy(b, ItemSet::Original).unwrap();
        assert_eq!(plain == Stone, b.is_upper_hatch() && !b.is_open_trapdoor());
        assert!(proxy(plain, ItemSet::Original).is_none());
    }
    for (state, prior) in [
        (RedstoneBlock, RedstoneOre),
        (RedstoneLamp, Stone),
        (LitRedstoneLamp, Glowstone),
        (RedstoneWallTorchWest, RedstoneTorch),
        (UnlitRedstoneWallTorchNorth, UnlitRedstoneTorch),
    ] {
        for old in [ItemSet::Original, ItemSet::Chest] {
            assert_eq!(proxy(state, old), Some(prior));
            assert_eq!(proxy(prior, old), None);
        }
        assert_eq!(state.emission(), prior.emission());
    }
}

#[test]
fn joinery_projections_are_read_only_for_prior_readers() {
    let mut world = World::with_generator(43, rustcraft_voxel::Generator::Quarry);
    let life = Life::default();
    let mut actor = Explorer::default();
    let hit = [0, 116, 0];
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, [0, 116, 1])),
        can_place: true,
    };
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_joinery()) {
        count += 1;
        assert_eq!(proxy(b, ItemSet::Current), None);
        world.set(0, 116, 0, b);
        for items in [
            ItemSet::Original,
            ItemSet::Timber,
            ItemSet::Quarry,
            ItemSet::Elixirs,
        ] {
            actor.item_set = items;
            let substitute = proxy(b, items).unwrap_or_else(|| panic!("no old view for {b:?}"));
            assert!(!substitute.is_joinery());
            assert!(proxy(substitute, items).is_none());
            if matches!(b.launch_id(), 64 | 85 | 96 | 107) && substitute != Block::Stone {
                for neighbor in [Block::Air, Block::Stone] {
                    let form = |block| rustcraft_voxel::shape::at(block, [neighbor; 4], true);
                    assert_eq!(form(b).parts(), form(substitute).parts(), "{b:?}");
                }
            }
            for cmd in [
                Command::PickBlock,
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
            ] {
                let (mine, action) = action(&life, &actor, &world, &aim, true, Some(cmd));
                assert!(!mine && action.is_none(), "{b:?}");
            }
            assert_eq!(world.loaded_block(hit), Some(b));
        }
    }
    assert_eq!(count, 996);
}

#[test]
fn switch_projections_keep_their_signal_pose_and_protect_both_aimed_cells() {
    let mut world = World::with_generator(43, rustcraft_voxel::Generator::Quarry);
    let life = Life::default();
    let mut actor = Explorer::default();
    let hit = [0, 116, 0];
    let adjacent = [0, 116, 1];
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    };
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_switch_addition()) {
        count += 1;
        assert_eq!(proxy(b, ItemSet::Current), None);
        world.set(0, 116, 0, b);
        for items in [
            ItemSet::Original,
            ItemSet::Timber,
            ItemSet::Quarry,
            ItemSet::Elixirs,
            ItemSet::Joinery,
            ItemSet::Stillroom,
        ] {
            actor.item_set = items;
            let shown = proxy(b, items).unwrap();
            assert!(!shown.is_switch_addition());
            assert_eq!(proxy(shown, items), None);
            if b.launch_id() == 206 {
                assert_eq!(
                    shown.launch_id(),
                    if items.allows(Stack::one(178)) {
                        178
                    } else {
                        77
                    }
                );
                assert_eq!(shown != shown.mining_state(), b != b.mining_state());
                if shown.launch_id() == 178 {
                    assert_eq!(shown.support(), b.support());
                    assert_eq!(shown.button_turn(), b.button_turn());
                    let shape = |block| rustcraft_voxel::shape::at(block, [Block::Air; 4], false);
                    assert_eq!(shape(shown).parts(), shape(b).parts());
                }
            } else {
                assert_eq!(shown.launch_id(), 72);
                assert_eq!(
                    shown.plate_signal().unwrap() > 0,
                    b.plate_signal().unwrap() > 0
                );
            }
            for cmd in [
                Command::PickBlock,
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
            ] {
                let (mine, command) = action(&life, &actor, &world, &aim, true, Some(cmd));
                assert!(!mine && command.is_none(), "{items:?} {b:?}");
            }
            let aimed = Aim {
                hit: Some((adjacent, hit)),
                ..aim
            };
            let (_, command) = action(&life, &actor, &world, &aimed, false, Some(Command::Use));
            assert!(command.is_none());
            assert_eq!(world.loaded_block(hit), Some(b));
        }
    }
    assert_eq!(count, 368);
    for b in [Block::WoodPlate, Block::DownWoodPlate] {
        assert_eq!(proxy(b, ItemSet::Original), None);
    }
}

#[test]
fn inscription_proxies_protect_every_new_pose_and_leave_plain_oak_alone() {
    let mut world = World::new(82);
    let life = Life::default();
    let mut actor = Explorer::default();
    let hit = [0, 110, 0];
    let adjacent = [0, 110, 1];
    let aim = Aim {
        feet: [0.5, 109., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    };
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.is_inscription_addition()) {
        assert_eq!(proxy(b, ItemSet::Current), None);
        world.set(0, 110, 0, b);
        for items in [
            ItemSet::Original,
            ItemSet::Joinery,
            ItemSet::Stillroom,
            ItemSet::Switches,
            ItemSet::Garden,
            ItemSet::Hoppers,
        ] {
            actor.item_set = items;
            let shown = proxy(b, items).unwrap();
            assert_eq!(proxy(shown, items), None);
            assert_eq!(shown.is_solid(), matches!(b.launch_id(), 213 | 214));
            if !shown.is_solid() {
                assert_eq!(shown.is_water(), b.is_waterlogged());
            }
            for cmd in [
                Command::PickBlock,
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
            ] {
                let (mine, action) = action(&life, &actor, &world, &aim, true, Some(cmd));
                assert!(!mine && action.is_none(), "{items:?} {b:?}");
            }
            let reversed = Aim {
                hit: Some((adjacent, hit)),
                ..aim
            };
            assert!(
                action(&life, &actor, &world, &reversed, false, Some(Command::Use))
                    .1
                    .is_none()
            );
            assert_eq!(world.loaded_block(hit), Some(b));
        }
        count += 1;
    }
    assert_eq!(count, 1460);
    for b in [Block::StandingSign, Block::WallSign] {
        assert_eq!(proxy(b, ItemSet::Original), None);
    }
}

#[test]
fn copper_frames_keep_prior_visitors_read_only_and_filter_new_sounds() -> Result<()> {
    use crate::{COPPER_PROTOCOL, CORAL_PROTOCOL, Patch};
    use rustcraft_voxel::{
        CopperSound,
        machines::{DeviceEvent, DeviceSound, Note},
    };
    assert_eq!(COPPER_PROTOCOL, CORAL_PROTOCOL | (1 << 10));
    assert_eq!(
        crate::previous_protocol(COPPER_PROTOCOL),
        Some(CORAL_PROTOCOL)
    );
    let old = crate::wire::item_set(CORAL_PROTOCOL);
    assert_eq!(old, ItemSet::Coral);
    assert_eq!(crate::wire::item_set(COPPER_PROTOCOL), ItemSet::Copper);
    assert_eq!(
        crate::wire::item_set(crate::APIARY_PROTOCOL),
        ItemSet::Chest
    );
    assert!(old.allows(Stack::one(602)) && old.allows(Stack::one(513)));
    for id in [
        218, 219, 220, 221, 222, 223, 224, 225, 226, 227, 228, 229, 603, 604, 605, 606,
    ] {
        let s = Stack::one(id);
        assert!(!old.allows(s) && ItemSet::Current.allows(s));
    }
    let root = tempfile::tempdir()?;
    let mut r = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    r.join(id, "Player".into(), 2)?;
    let at = [0, 110, 0];
    let face = [0, 110, 1];
    let aim = Aim {
        feet: [0.5, 109., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((at, face)),
        can_place: true,
    };
    let mut world = World::new(49);
    let life = Life::default();
    let mut actor = Explorer::default();
    let mut count = 0;
    // Sealing a sign updates its text lock without changing the block.
    for (protocol, tier) in [
        (crate::GLOW_SQUID_PROTOCOL, ItemSet::GlowSquid),
        (CORAL_PROTOCOL, old),
        (COPPER_PROTOCOL, ItemSet::Copper),
        (crate::APIARY_PROTOCOL, ItemSet::Chest),
    ] {
        let mut f = r
            .frame(&id, &mut Baseline::default())?
            .with_protocol(protocol);
        f.patches.clear();
        f.placement = None;
        f.field_actions = vec![(7, FieldAction::Wax)];
        let mut warned = false;
        f.legacy_view(tier, &mut warned);
        assert_eq!(
            f.field_actions,
            if tier.supports_copper() {
                vec![(7, FieldAction::Wax)]
            } else {
                Vec::new()
            }
        );
    }
    for &b in Block::ALL.iter().filter(|b| b.is_copper_addition()) {
        count += 1;
        let expected = match b {
            Block::CopperOre | Block::DeepslateCopperOre => Block::IronOre,
            Block::HoneycombBlock => Block::Stone,
            _ if b.launch_id() == 226 => Block::IronBars,
            _ if b.launch_id() == 227 => Block::Glass,
            _ if b.copper_fixture().is_some() => {
                let panel = b.copper_as_oak().unwrap();
                assert_eq!(proxy(b, ItemSet::Original), panel.old_fixture());
                assert!(!panel.old_fixture().unwrap().is_joinery());
                panel
            }
            _ if b.launch_id() == 223 => Block::Torch.attached(b.support().unwrap()).unwrap(),
            _ if b.launch_id() == 224 => {
                let half = if b.is_double_slab() {
                    Block::DoubleSlab
                } else if b.is_upper_slab() {
                    Block::UpperSlab
                } else {
                    Block::Slab
                };
                assert_eq!(
                    proxy(b, ItemSet::Original),
                    Some(if b.is_upper_slab() {
                        Block::Stone
                    } else {
                        half
                    })
                );
                half.with_waterlogged(b.is_waterlogged())
            }
            _ if b.launch_id() == 225 => {
                let s = b.stair().unwrap();
                let profile = Block::CobbleStairs.stair().unwrap();
                assert_eq!(
                    proxy(b, ItemSet::Original),
                    Some(if s.upper {
                        Block::Stone
                    } else {
                        profile.block(s.facing, false, false)
                    })
                );
                profile.block(s.facing, s.upper, s.wet)
            }
            _ if b.launch_id() == 221 => {
                let [x, y, _] = b.rod_facing().unwrap();
                Block::chain(
                    if x != 0 {
                        0
                    } else if y != 0 {
                        1
                    } else {
                        2
                    },
                    b.is_waterlogged(),
                )
            }
            _ => Block::IronBlock,
        };
        world.set(0, 110, 0, b);
        for (protocol, tier) in [
            (crate::GLOW_SQUID_PROTOCOL, ItemSet::GlowSquid),
            (CORAL_PROTOCOL, old),
            (COPPER_PROTOCOL, ItemSet::Copper),
            (crate::APIARY_PROTOCOL, ItemSet::Chest),
        ] {
            actor.item_set = tier;
            let current = tier.supports_copper();
            assert_eq!(proxy(b, tier), (!current).then_some(expected));
            for cmd in [
                Command::PickBlock,
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
            ] {
                let (mine, cmd) = action(&life, &actor, &world, &aim, true, Some(cmd));
                assert_eq!((mine, cmd.is_some()), (current, current));
            }
            let reversed = Aim {
                hit: Some((face, at)),
                ..aim
            };
            assert_eq!(
                action(&life, &actor, &world, &reversed, false, Some(Command::Use))
                    .1
                    .is_some(),
                current
            );
            let mut f = r
                .frame(&id, &mut Baseline::default())?
                .with_protocol(protocol);
            f.patches = vec![Patch {
                x: 0,
                z: 0,
                cells: vec![(0, b.state_id())],
            }];
            f.placement = Some((1, b.state_id()));
            f.field_actions = vec![
                (1, FieldAction::Strip),
                (2, FieldAction::Scrape),
                (3, FieldAction::RemoveWax),
                (4, FieldAction::Wax),
            ];
            f.devices = [
                DeviceSound::ChainFall,
                DeviceSound::CopperFall(CopperSound::Copper),
                DeviceSound::CopperFall(CopperSound::Grate),
                DeviceSound::CopperHinge {
                    hatch: false,
                    open: true,
                },
                DeviceSound::CopperHinge {
                    hatch: true,
                    open: false,
                },
            ]
            .into_iter()
            .map(|sound| DeviceEvent { at, tick: 1, sound })
            .collect();
            f.notes = vec![Note {
                at,
                tick: 1,
                pitch: 12,
                instrument: Instrument::above(b),
            }];
            let mut warned = false;
            f.legacy_view(tier, &mut warned);
            assert_eq!(warned, !current);
            assert_eq!(f.placement, current.then_some((1, b.state_id())));
            assert_eq!(
                f.patches[0].cells[0].1,
                if current { b } else { expected }.state_id()
            );
            assert_eq!(
                f.notes[0].instrument,
                if current || !matches!(b.launch_id(), 219 | 220 | 224 | 225) {
                    Instrument::above(b)
                } else {
                    Instrument::Harp
                }
            );
            assert_eq!(f.field_actions[0], (1, FieldAction::Strip));
            assert_eq!(f.devices[0].sound, DeviceSound::ChainFall);
            assert_eq!(
                (f.field_actions.len(), f.devices.len()),
                if current { (4, 5) } else { (1, 1) }
            );
            assert_eq!(world.loaded_block(at), Some(b));
        }
    }
    assert_eq!(count, 425 + 1024);
    Ok(())
}

#[test]
fn personal_storage_stays_in_saves_and_only_in_negotiated_chest_frames() -> Result<()> {
    use crate::wire::ProtocolFrame;
    type Slots = [Option<Stack>; 27];

    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    realm.join(id, "Player".into(), 2)?;
    let mut frame = realm.frame(&id, &mut Baseline::default())?;
    let base = postcard::to_allocvec(&frame)?;
    let mut slots = [None; 27];
    slots[26] = Some(Stack::one(1));
    frame.explorer.restore_ender_slots(slots);
    let saved = serde_json::to_vec(&frame.explorer)?;
    let loaded: Explorer = serde_json::from_slice(&saved)?;
    assert_eq!(loaded.ender_slots(), &slots);
    assert_eq!(postcard::to_allocvec(&frame)?, base);
    let (legacy, rest) = postcard::take_from_bytes::<Frame>(&base)?;
    assert!(rest.is_empty());
    assert_eq!(legacy.explorer.ender_slots(), &[None; 27]);

    let extended = postcard::to_allocvec(&frame.chest_frame())?;
    assert_eq!(
        extended.len(),
        base.len() + postcard::to_allocvec(&slots)?.len()
    );
    let (owner, rest) = postcard::take_from_bytes::<ProtocolFrame<Slots>>(&extended)?;
    assert!(rest.is_empty());
    assert_eq!(owner.personal_storage, slots);
    assert_eq!(owner.tick, legacy.tick);
    Ok(())
}

#[test]
fn orchard_proxies_guard_every_pose_on_earlier_clients() {
    let mut w = World::new(43);
    let l = Life::default();
    let mut a = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    for (real, shown) in (0..8)
        .map(|age| (Block::potatoes(age), Block::wheat(age)))
        .chain((0..4).map(|age| (Block::sweet_berry_bush(age), Block::TallGrass)))
        .chain((0..12).map(|i| (Block::cocoa(i % 4, i / 4), Block::BrownMushroom)))
        .chain((0..4).map(|age| (Block::beetroots(age), Block::wheat(age * 7 / 3))))
        .chain([
            (Block::PitcherCrop, Block::Wheat0),
            (Block::PitcherCrop1, Block::Wheat1),
            (Block::PitcherCrop2, Block::Wheat3),
            (Block::PitcherCrop3, Block::Wheat5),
            (Block::PitcherCrop4, Block::Wheat),
            (Block::PitcherCrop3Upper, Block::Flower),
            (Block::PitcherCrop4Upper, Block::Flower),
            (Block::PitcherPlant, Block::TallGrass),
            (Block::PitcherPlantUpper, Block::TallGrass),
            (Block::TorchflowerCrop, Block::Wheat0),
            (Block::TorchflowerCrop1, Block::Wheat3),
            (Block::Torchflower, Block::Rose),
            (Block::PottedTorchflower, Block::Flower),
        ])
    {
        w.set(0, 116, 0, real);
        assert_eq!(proxy(real, ItemSet::Current), None);
        for items in [ItemSet::Chest, ItemSet::Quarry, ItemSet::Original] {
            a.item_set = items;
            assert_eq!(proxy(real, items), Some(shown));
            assert_eq!(proxy(shown, items), None);
            for cmd in [
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
                Command::PickBlock,
            ] {
                let (mine, cmd) = action(&l, &a, &w, &aim, true, Some(cmd));
                assert!(!mine && cmd.is_none(), "{real:?}");
            }
        }
    }
}

#[test]
fn gourds_keep_their_crop_or_solid_on_older_palettes() {
    use Block::*;
    for turn in 0..4 {
        for (block, old) in [
            (Block::carved_pumpkin(turn), Pumpkin),
            (PumpkinStem.attached_stem(turn), PumpkinStem),
            (MelonStem.attached_stem(turn), MelonStem),
        ] {
            assert_eq!(proxy(block, ItemSet::Current), None);
            for set in [ItemSet::Original, ItemSet::Chest] {
                assert_eq!(proxy(block, set), Some(old));
            }
        }
    }
}

#[test]
fn sensors_are_read_only_legacy_proxies_and_current_poses_keep_their_ids() {
    let mut count = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4284..=4287))
    {
        let stack = Stack::one(b.launch_id());
        assert!(ItemSet::Current.allows(stack));
        assert!(proxy(b, ItemSet::Current).is_none());
        for old in [ItemSet::Chest, ItemSet::Copper] {
            assert!(!old.allows(stack));
            let replacement = proxy(b, old).unwrap();
            assert!(replacement.launch_id() < 128);
            assert!(proxy(replacement, old).is_none());
        }
        count += 1;
    }
    assert_eq!(count, 76);
}

#[test]
fn workshop_poses_are_protected_on_older_clients() {
    let mut world = World::new(44);
    let life = Life::default();
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    for &block in Block::ALL {
        if !matches!(block.launch_id(), 4296..=4300) {
            continue;
        }
        world.set(0, 116, 0, block);
        assert!(proxy(block, ItemSet::Current).is_none());
        for older in [ItemSet::Original, ItemSet::Chest] {
            actor.item_set = older;
            assert!(proxy(block, older).is_some());
            assert!(!older.allows(Stack::one(block.launch_id())));
            assert!(!action(&life, &actor, &world, &aim, true, None).0);
            assert!(
                action(&life, &actor, &world, &aim, false, Some(Command::Use))
                    .1
                    .is_none()
            );
        }
    }
    for id in 662..=671 {
        assert!(ItemSet::Current.allows(Stack::one(id)));
        assert!(!ItemSet::Chest.allows(Stack::one(id)));
    }
}

#[test]
fn workshop_quote_round_trip_is_checked_against_the_live_server_input() -> Result<()> {
    use rustcraft_survival::stonecutting::Target;
    let mut life = Life::default();
    let mut world = World::new(44);
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    world.set(0, 116, 0, Block::SmithingTable);
    life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
    for (slot, id) in actor.pack.grid.slots.iter_mut().zip([662, 276, 644]) {
        *slot = Some(Stack::one(id));
    }
    let view: Explorer = postcard::from_bytes(&postcard::to_allocvec(&actor)?)?;
    let quote = view.workshop().unwrap();
    let cmd: Command =
        postcard::from_bytes(&postcard::to_allocvec(&quote.command(Target::Cursor))?)?;
    let mut older = view;
    older.item_set = ItemSet::Chest;
    assert!(
        action(&life, &older, &world, &aim, false, Some(cmd))
            .1
            .is_none()
    );
    actor.pack.grid.slots[1] = Some(Stack::one(278));
    life.act(&mut world, &mut actor, aim, false, Some(cmd));
    assert!(actor.pack.cursor.is_none());
    assert_eq!(actor.pack.grid.slots[0], Some(Stack::one(662)));
    actor.pack.grid.slots[1] = Some(Stack::one(276));
    life.act(&mut world, &mut actor, aim, false, Some(cmd));
    assert_eq!(actor.pack.cursor, Some(Stack::one(663)));
    assert!(actor.pack.grid.slots.iter().all(Option::is_none));
    Ok(())
}

#[test]
fn wild_growth_has_read_only_views_for_older_peers() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4301..=4304))
    {
        assert_eq!(proxy(b, ItemSet::Current), None);
        let stack = Stack::one(b.launch_id());
        assert!(ItemSet::Current.allows(stack));
        for old in [ItemSet::Chest, ItemSet::Copper, ItemSet::Original] {
            let shown = proxy(b, old).unwrap();
            assert_eq!(proxy(shown, old), None, "{b:?} {old:?}");
            assert!(old.allows(Stack::one(shown.launch_id())));
            assert!(!old.allows(stack));
        }
    }
}

#[test]
fn relic_proxies_hide_every_phase_only_from_older_peers() {
    for &block in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4317..=4319))
    {
        for items in [ItemSet::Original, ItemSet::Chest] {
            assert_eq!(
                proxy(block, items),
                Some(if block.launch_id() == 4317 {
                    Block::Slab.with_waterlogged(
                        block == Block::WetHeavyCore && items != ItemSet::Original,
                    )
                } else {
                    Block::Spawner
                })
            );
            assert!(!items.allows(Stack::one(block.launch_id())));
        }
        assert_eq!(proxy(block, ItemSet::Current), None);
    }
}

#[test]
fn frost_walker_and_patterned_pots_require_current_readers() -> Result<()> {
    use rustcraft_survival::life::{Body, Collected, Collection};
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let viewer = [41; 32];
    let wearer = [42; 32];
    realm.join(viewer, "Viewer".into(), 2)?;
    realm.join(wearer, "Wearer".into(), 2)?;
    let book = Stack {
        meta: 1,
        ..Stack::one(403)
    };
    let mut boots = Stack::one(313);
    boots.enchant(book.spells());
    realm.explorers.get_mut(&wearer).unwrap().gear.armor[3] = Some(boots);
    assert!(realm.check_legacy(&wearer, ItemSet::Chest).is_err());
    realm.check_legacy(&wearer, ItemSet::Current)?;
    let warm = Stack {
        meta: (1 << 12) | 3,
        ..Stack::one(4328)
    };
    let cold = Stack {
        meta: (1 << 20) | 6,
        ..Stack::one(4328)
    };
    let plain = Stack::one(4328);
    for stack in [boots, book, warm, cold] {
        let copy: Stack = postcard::from_bytes(&postcard::to_allocvec(&stack)?)?;
        assert_eq!(copy, stack);
        for items in [ItemSet::Chest, ItemSet::Current] {
            let mut frame = realm.frame(&viewer, &mut Baseline::default())?;
            frame.peers[0].held = Some(stack);
            frame.chest = Some(vec![Some(stack), Some(plain)]);
            frame.furnace = Some(Furnace {
                input: Some(stack),
                ..Default::default()
            });
            let mut life = Life::default();
            life.entity([0.; 3], Body::Drop(stack), 1);
            frame.entities = life.entities;
            frame.collections.push(Collection {
                tick: 0,
                at: [0.; 3],
                feet: [0.; 3],
                local: false,
                kind: Collected::Item {
                    entity: frame.entities[0].id,
                    stack,
                    complete: true,
                },
            });
            let mut warned = false;
            frame.legacy_view(items, &mut warned);
            let expected = (items == ItemSet::Current).then_some(stack);
            assert_eq!(frame.peers[0].held, expected);
            assert_eq!(frame.chest.unwrap(), [expected, Some(plain)]);
            assert_eq!(frame.furnace.unwrap().input, expected);
            assert_eq!(frame.entities.is_empty(), expected.is_none());
            assert_eq!(frame.collections.is_empty(), expected.is_none());
            assert_eq!(warned, expected.is_none());
        }
    }
    Ok(())
}

#[test]
fn mounted_heads_keep_wearer_identity_private_to_capable_palettes() -> Result<()> {
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let viewer = [41; 32];
    let wearer = [42; 32];
    realm.join(viewer, "Viewer".into(), 2)?;
    realm.join(wearer, "Wearer".into(), 2)?;
    for id in 4320..=4326 {
        realm.explorers.get_mut(&wearer).unwrap().gear.armor[0] = Some(Stack::one(id));
        for (items, expected) in [(ItemSet::Chest, 0), (ItemSet::Current, id)] {
            let mut frame = realm.frame(&viewer, &mut Baseline::default())?;
            let mut warned = false;
            frame.legacy_view(items, &mut warned);
            assert_eq!(frame.peers[0].armor[0], expected);
            assert_eq!(warned, items != ItemSet::Current);
        }
    }
    Ok(())
}

#[test]
fn sculk_old_readers_get_compatible_geometry_and_no_new_device_sounds() {
    use rustcraft_voxel::machines::DeviceSound;
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4329..=4334))
    {
        assert_eq!(proxy(b, ItemSet::Current), None);
        for tier in [ItemSet::Chest, ItemSet::Original] {
            let old = proxy(b, tier).unwrap();
            assert_eq!(old.is_solid(), b.is_solid());
            assert!(old.launch_id() < 256);
            if tier == ItemSet::Chest {
                assert_eq!(
                    old.is_waterlogged() || old == Block::Water,
                    b.is_waterlogged()
                );
            }
            assert!(!tier.allows(Stack::one(b.launch_id())));
        }
    }
    for s in [
        DeviceSound::SculkSensor(true),
        DeviceSound::SculkSensor(false),
        DeviceSound::SculkBloom,
        DeviceSound::SculkShriek,
    ] {
        assert!(s.requires_block_palette());
        assert_eq!(s.legacy(), None);
    }
}

#[test]
fn archaeology_poses_are_read_only_hosts_to_older_visitors() {
    let mut world = World::new(43);
    let life = Life::default();
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    for &b in Block::ALL.iter().filter(|b| b.dusted().is_some()) {
        world.set(0, 116, 0, b);
        assert!(proxy(b, ItemSet::Current).is_none());
        for items in [ItemSet::Original, ItemSet::Chest] {
            actor.item_set = items;
            assert_eq!(proxy(b, items), b.brush_host());
            for c in [
                Command::Use,
                Command::RepeatUse,
                Command::PickBlock,
                Command::Attack,
            ] {
                let (mine, cmd) = action(&life, &actor, &world, &aim, true, Some(c));
                assert!(!mine && cmd.is_none(), "{b:?}");
            }
        }
    }
}

#[test]
fn incubation_scaffolding_and_rime_poses_are_interactive_only_on_current_clients() {
    let mut w = World::new(43);
    let l = Life::default();
    let mut a = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    let mut checked = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4373..=4376 | 4379 | 4385..=4388))
    {
        w.set(0, 116, 0, b);
        assert_eq!(proxy(b, ItemSet::Current), None);
        for items in [ItemSet::Chest, ItemSet::Quarry, ItemSet::Original] {
            let shown = proxy(b, items).unwrap();
            assert_eq!(proxy(shown, items), None, "{b:?}");
            a.item_set = items;
            for cmd in [
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
                Command::PickBlock,
            ] {
                let (mine, cmd) = action(&l, &a, &w, &aim, true, Some(cmd));
                assert!(!mine && cmd.is_none(), "{b:?}");
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 48 + 32 + 40);
}

#[test]
fn older_frames_omit_sentries_shots_and_lift_without_mutating_other_players() -> Result<()> {
    use rustcraft_survival::{
        alchemy::{Dose, Effect},
        life::{Body, Creature, Status},
    };
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    realm.join(id, "Player".into(), 2)?;
    let mut frame = realm.frame(&id, &mut Baseline::default())?;
    let mut life = Life::default();
    life.entity([0.; 3], Body::Creature(Creature::Shulker), 30);
    life.entity(
        [0.; 3],
        Body::ShulkerBullet {
            velocity: [0.1, 0., 0.],
        },
        1,
    );
    life.entity([0.; 3], Body::Creature(Creature::Sheep), 8);
    frame.entities = life.entities;
    let sheep = frame.entities[2].id;
    frame.courting = frame.entities.iter().map(|e| e.id).collect();
    for effect in [Effect::Levitation, Effect::SlowFalling] {
        frame.explorer.gear.effects.push(Dose {
            effect,
            ticks: 200,
            amplifier: 0,
            splash: false,
        });
        frame.elixirs.peers.push(Status {
            effect: Some(effect),
            ..Default::default()
        });
    }
    frame.elixirs.creatures = frame
        .entities
        .iter()
        .map(|e| (e.id, frame.elixirs.peers[0]))
        .collect();
    let mut projected = realm.frame(&id, &mut Baseline::default())?;
    projected.entities.clone_from(&frame.entities);
    projected
        .explorer
        .gear
        .effects
        .clone_from(&frame.explorer.gear.effects);
    projected.courting.clone_from(&frame.courting);
    projected.elixirs.clone_from(&frame.elixirs);
    projected.hide_sentries();
    assert_eq!(projected.entities.len(), 1);
    assert_eq!(projected.entities[0].id, sheep);
    assert_eq!(projected.courting, [sheep]);
    assert!(projected.elixirs.creatures.is_empty());
    assert!(
        projected
            .elixirs
            .valid(&projected.entities, 2, projected.simulation_clock)
    );
    assert_eq!(projected.elixirs.peers[0].effect, None);
    assert_eq!(projected.elixirs.peers[1].effect, Some(Effect::SlowFalling));
    assert_eq!(projected.explorer.gear.effects.len(), 1);
    assert_eq!(
        projected.explorer.gear.effects[0].effect,
        Effect::SlowFalling
    );
    assert_eq!(frame.entities.len(), 3);
    assert_eq!(frame.explorer.gear.effects.len(), 2);
    Ok(())
}

#[test]
fn incubation_creatures_do_not_escape_into_older_frames() -> Result<()> {
    use rustcraft_survival::life::{Body, Creature};
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    realm.join(id, "Player".into(), 2)?;
    let mut frame = realm.frame(&id, &mut Baseline::default())?;
    let mut l = Life::default();
    for k in [
        Creature::HappyGhast,
        Creature::Frog,
        Creature::Turtle,
        Creature::Sniffer,
    ] {
        l.entity([0.; 3], Body::Young(k), 6);
        l.entity([0.; 3], Body::Creature(k), 10);
    }
    l.entity([0.; 3], Body::Creature(Creature::Sheep), 8);
    frame.entities = l.entities;
    frame.courting = frame.entities.iter().map(|e| e.id).collect();
    frame.legacy_view(ItemSet::Current, &mut false);
    assert_eq!(frame.entities.len(), 9);
    frame.legacy_view(ItemSet::Chest, &mut false);
    assert_eq!(frame.entities.len(), 1);
    assert!(matches!(
        frame.entities[0].body,
        Body::Creature(Creature::Sheep)
    ));
    assert_eq!(frame.courting, [frame.entities[0].id]);
    Ok(())
}

#[test]
fn falling_scaffolding_and_rime_keep_current_identity_and_project_on_historical_clients()
-> Result<()> {
    use rustcraft_survival::life::Body;
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [42; 32];
    realm.join(id, "Player".into(), 2)?;
    let mut frame = realm.frame(&id, &mut Baseline::default())?;
    let mut l = Life::default();
    for id in [4379, 4388] {
        l.entity([0.; 3], Body::FallingBlock { id, descent: 81 }, 1);
    }
    frame.entities = l.entities;
    frame.legacy_view(ItemSet::Current, &mut false);
    for (i, id) in [4379, 4388].into_iter().enumerate() {
        assert!(
            matches!(frame.entities[i].body, Body::FallingBlock { id: material, descent: 81 } if material == id)
        );
    }
    frame.legacy_view(ItemSet::Chest, &mut false);
    assert_eq!(frame.entities.len(), 2);
    for e in frame.entities {
        assert!(matches!(
            e.body,
            Body::FallingBlock {
                id: 12,
                descent: 81
            }
        ));
    }
    Ok(())
}

#[test]
fn operator_blocks_are_read_only_in_projected_views() {
    let mut w = World::new(43);
    let life = Life::default();
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], [0, 116, 1])),
        can_place: true,
    };
    for &b in Block::ALL
        .iter()
        .filter(|b| (4389..=4393).contains(&b.launch_id()))
    {
        w.set(0, 116, 0, b);
        assert_eq!(proxy(b, ItemSet::Current), None);
        let shown = match b {
            Block::Barrier | Block::WetBarrier => Block::Glass,
            _ if b.is_waterlogged() => Block::Water,
            _ => Block::Air,
        };
        for items in [ItemSet::Chest, ItemSet::Original] {
            assert_eq!(proxy(b, items), Some(shown));
            actor.item_set = items;
            if !b.is_air() {
                for cmd in [
                    Command::Use,
                    Command::RepeatUse,
                    Command::Attack,
                    Command::PickBlock,
                ] {
                    let (mine, cmd) = action(&life, &actor, &w, &aim, true, Some(cmd));
                    assert!(!mine && cmd.is_none(), "{b:?}");
                }
            }
        }
        assert_eq!(w.block_state([0, 116, 0]), b);
    }
}

#[test]
fn channel_legacy_poses_payments_and_effects() -> Result<()> {
    use rustcraft_survival::{
        alchemy::{Dose, Effect},
        life::Status,
    };
    let mut w = World::new(43);
    let l = Life::default();
    let mut a = Explorer::default();
    let at = [0, 116, 0];
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((at, [0, 116, 1])),
        can_place: true,
    };
    let mut checked = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4380 | 4381))
    {
        w.set(0, 116, 0, b);
        assert_eq!(proxy(b, ItemSet::Current), None);
        for items in [ItemSet::Chest, ItemSet::Copper, ItemSet::Original] {
            assert_eq!(proxy(proxy(b, items).unwrap(), items), None);
            a.item_set = items;
            for cmd in [
                Command::Use,
                Command::RepeatUse,
                Command::Attack,
                Command::PickBlock,
                Command::Beacon {
                    at,
                    expected: Stack::one(265),
                    primary: 1,
                    secondary: 0,
                },
            ] {
                let (mine, cmd) = action(&l, &a, &w, &aim, true, Some(cmd));
                assert!(!mine && cmd.is_none());
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 18);
    let root = tempfile::tempdir()?;
    let mut realm = Realm::open(root.path(), "49", None)?;
    let id = [41; 32];
    realm.join(id, "Player".into(), 2)?;
    let mut frame = realm.frame(&id, &mut Baseline::default())?;
    frame.explorer.station = Station::Beacon(at);
    for effect in [Effect::Haste, Effect::ConduitPower] {
        frame.explorer.gear.effects.push(Dose {
            effect,
            ticks: 200,
            amplifier: 0,
            splash: false,
        });
        frame.elixirs.peers.push(Status {
            effect: Some(effect),
            ..Default::default()
        });
    }
    frame.legacy_view(ItemSet::Current, &mut false);
    assert_eq!(frame.explorer.gear.effects.len(), 2);
    frame.legacy_view(ItemSet::Chest, &mut false);
    assert_eq!(frame.explorer.station, Station::Closed);
    assert!(frame.explorer.gear.effects.is_empty());
    assert!(frame.elixirs.peers.iter().all(|s| s.effect.is_none()));
    Ok(())
}

#[test]
fn passage_old_palettes_receive_only_familiar_blocks() {
    for (b, fallback) in [
        (Block::EndGateway, Block::EndPortal),
        (Block::Lodestone, Block::StoneBricks),
        (Block::RespawnAnchor, Block::Obsidian),
        (Block::RespawnAnchor4, Block::Obsidian),
    ] {
        assert_eq!(proxy(b, ItemSet::Chest), Some(fallback));
    }
}

#[test]
fn logic_poses_are_read_only_solid_proxies_for_older_clients() {
    let mut world = World::new(30);
    let life = Life::default();
    let mut actor = Explorer::default();
    let p = [0, 116, 0];
    let aim = Aim {
        feet: [0.5, 115., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((p, [0, 116, 1])),
        can_place: true,
    };
    let mut checked = 0;
    for &b in Block::ALL
        .iter()
        .filter(|b| Block::is_logic_item(b.launch_id()))
    {
        world.set(0, 116, 0, b);
        assert_eq!(proxy(b, ItemSet::Current), None);
        for items in [ItemSet::Chest, ItemSet::Copper, ItemSet::Original] {
            actor.item_set = items;
            assert_eq!(proxy(b, items), Some(Block::Bedrock));
            for cmd in [
                Command::Use,
                Command::Attack,
                Command::RepeatUse,
                Command::PickBlock,
            ] {
                let (mine, cmd) = action(&life, &actor, &world, &aim, true, Some(cmd));
                assert!(!mine && cmd.is_none());
            }
        }
        checked += 1;
    }
    assert_eq!(checked, 61);
}

#[test]
fn logic_operator_queue_restart_and_live_aim() -> Result<()> {
    use crate::operators::{Action, Operators};
    use rustcraft_survival::progress::Mode;
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    let id = [8; 32];
    let guest = [7; 32];
    ops.joined(id, "Maker".into());
    ops.joined(guest, "Other".into());
    let program = "/logic command repeat unconditional always night";
    assert!(ops.run(Some(id), program, 0).is_err());
    assert!(ops.run(None, "give Maker 4394", 0).is_err());
    ops.run(None, "op Maker", 0)?;
    assert!(ops.run(Some(id), "/give Other 4397", 50).is_err());
    let mut r = Realm::open_with_rules(dir.path(), "99", None, Mode::Creative, true)?;
    r.join(id, "Maker".into(), 3)?;
    let (Action::Give(player, item), _) = ops.run(Some(id), "/give Maker 4394", 100)? else {
        panic!()
    };
    r.give(player, item)?;
    let actor = r.explorers.get_mut(&id).unwrap();
    assert!(actor.pack.items.belt.contains(&Some(item)));
    let slot = actor
        .pack
        .items
        .belt
        .iter()
        .position(|s| *s == Some(item))
        .unwrap() as u8;
    r.online.get_mut(&id).unwrap().relocate([0.5, 115., 2.5]);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 114, 2, Block::Stone);
    layer.world.set(0, 116, -1, Block::Stone);
    let place = Input {
        slot,
        command: Some(Command::Use),
        ..Default::default()
    };
    let wire = postcard::to_allocvec(&place)?;
    r.input(&id, postcard::from_bytes(&wire)?)?;
    ops.run(None, "deop Maker", 150)?;
    r.refresh_logic_access(|p| ops.is_operator(p));
    r.step();
    let block = |r: &mut Realm| {
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(0, 116, 0)
    };
    assert_eq!(block(&mut r), Block::Air);
    ops.run(None, "op Maker", 200)?;
    r.input(&id, postcard::from_bytes(&wire)?)?;
    r.refresh_logic_access(|p| ops.is_operator(p));
    r.step();
    assert_eq!(block(&mut r), Block::CommandBlock);
    let (Action::Logic(who, edit), _) = ops.run(Some(id), program, 250)? else {
        panic!()
    };
    assert_eq!(who, id);
    // A nearer obstruction appearing before application takes precedence.
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(0, 116, 1, Block::Stone);
    assert!(r.edit_logic(who, edit).is_err());
    r.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(0, 116, 1, Block::Air);
    assert!(r.edit_logic(who, edit)?.contains("armed"));
    r.step();
    r.step();
    assert_eq!(block(&mut r), Block::RepeatingCommandBlock);
    assert_eq!(r.layers[&Dimension::Overworld].life.world_time(), 13000);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "99", None)?;
    r.join(id, "Maker".into(), 3)?;
    r.set_time(1000);
    for _ in 0..3 {
        r.step();
    }
    assert_eq!(block(&mut r), Block::RepeatingCommandBlock);
    assert!(!r.layers[&Dimension::Overworld].life.night());
    assert!(
        r.edit_logic(
            who,
            rustcraft_survival::life::logic::Edit::parse("inspect").unwrap()
        )?
        .contains("inactive")
    );
    r.explorers.get_mut(&id).unwrap().mode = Mode::Survival;
    assert!(r.edit_logic(who, edit).is_err());
    assert!(r.give(id, item).is_err());
    for (i, bad) in [
        "mode 1",
        "save 0 1 1",
        "save 4 4 5",
        "save 1 1 1 extra",
        "connect 9",
        "command impulse unconditional power stop",
        "command repeat conditional always day extra",
        "inspect 0 116 0",
    ]
    .iter()
    .enumerate()
    {
        assert!(
            ops.run(Some(id), &format!("/logic {bad}"), 300 + 50 * i as u64)
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn logic_game_test_operator_permissions_and_persistent_result() -> Result<()> {
    use crate::operators::{Action, Operators};
    use rustcraft_survival::progress::Mode;
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    let id = [8; 32];
    ops.joined(id, "Maker".into());
    ops.joined([7; 32], "Guest".into());
    assert!(ops.run(Some(id), "/test run", 0).is_err());
    assert!(ops.run(None, "test run", 0).is_err());
    ops.run(None, "op Maker", 0)?;
    assert!(ops.run(Some(id), "/give Guest 4399", 50).is_err());
    assert!(ops.run(Some(id), "/give Guest 4400", 50).is_err());
    assert!(ops.run(Some(id), "/test log /op Guest", 50).is_err());
    let mut r = Realm::open_with_rules(dir.path(), "99", None, Mode::Creative, true)?;
    r.join(id, "Maker".into(), 3)?;
    for item_id in [4399, 4400] {
        let (Action::Give(player, item), _) =
            ops.run(Some(id), &format!("/give Maker {item_id}"), 100)?
        else {
            panic!()
        };
        r.give(player, item)?;
        assert!(r.explorers[&id].pack.items.belt.contains(&Some(item)));
    }
    r.online.get_mut(&id).unwrap().relocate([0.5, 115., 2.5]);
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(0, 114, 2, Block::Stone);
    layer.world.set(0, 116, 0, Block::TestInstanceBlock);
    layer.world.set(1, 116, 0, Block::TestBlock);
    layer.world.set(2, 116, 0, Block::TestAccept);
    let (Action::Logic(who, edit), _) = ops.run(Some(id), "/test run", 150)? else {
        panic!()
    };
    assert_eq!(who, id);
    let block = |r: &mut Realm| {
        r.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .world
            .get(0, 116, 0)
    };
    r.explorers.get_mut(&id).unwrap().mode = Mode::Survival;
    assert!(r.edit_logic(who, edit).is_err());
    assert_eq!(block(&mut r), Block::TestInstanceBlock);
    r.explorers.get_mut(&id).unwrap().mode = Mode::Creative;
    // Looking at the nearby Start must never run the instance by proximity.
    r.online.get_mut(&id).unwrap().player.yaw = 0.53;
    assert!(r.edit_logic(who, edit).is_err());
    assert_eq!(block(&mut r), Block::TestInstanceBlock);
    r.online.get_mut(&id).unwrap().player.yaw = 0.;
    assert!(r.edit_logic(who, edit)?.contains("Running"));
    assert_eq!(block(&mut r), Block::TestRunning);
    r.step();
    assert_eq!(block(&mut r), Block::TestPassed);
    r.checkpoint().write()?;
    drop(r);
    let mut r = Realm::open(dir.path(), "99", None)?;
    r.join(id, "Maker".into(), 3)?;
    assert_eq!(block(&mut r), Block::TestPassed);
    ops.run(None, "deop Maker", 200)?;
    assert!(ops.run(Some(id), "/test reset", 250).is_err());
    Ok(())
}
