//! Original contact sounds. A soft, short low knock carries the weight.
//! The surface adds a damped resonance and a handful of filtered grains.
//! Breaks scatter those grains across the tail. Taps never play the fracture.
use rustcraft_voxel::{Block, GardenSound, machines::ResourceSound};

pub(super) mod garden;
use std::f32::consts::TAU;

const RATE: f32 = 24_000.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Impact {
    Step,
    Tap,
    Till,
    Strip,
    Place,
    Break,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Surface {
    Garden(GardenSound),
    Bone,
    Netherite,
    Debris,
    GoldOre,
    Cinnabar,
    Sulfur,
    ChiseledSoulshale,
    PackedIce,
    BlueIce,
    Stone,
    Sculk,
    SculkSensor,
    SculkVein,
    SculkCatalyst,
    SculkShrieker,
    WetGrass,
    Pickle,
    Reef,
    Deepslate,
    DarkBrick,
    DarkTile,
    PolishedSlate,
    Tuff,
    TuffBrick,
    PolishedTuff,
    Calcite,
    Basalt,
    Gilded,
    NetherOre,
    NetherBrick,
    Nylium,
    Wart,
    Fungus,
    Shelf,
    Tendril,
    Wood,
    Bookshelf,
    Cherry,
    NetherWood,
    Bamboo,
    Scaffolding,
    Stalk,
    Shoot,
    Bark,
    Metal,
    Anvil,
    Copper,
    Grate,
    Chain,
    Bulb,
    Lantern,
    Wax,
    Heart,
    Resin,
    ResinBrick,
    Froglight,
    Glass,
    Pottery,
    Dirt,
    PackedMud,
    MudBrick,
    Grass,
    Bramble,
    Crop,
    Leaves,
    Sand,
    Gravel,
    Cloth,
    Snow,
    Water,
}

impl Surface {
    fn of(block: Block) -> Self {
        let block = block.infested_host().unwrap_or(block);
        use rustcraft_voxel::wood::Sound;
        if let Some(resource) = ResourceSound::of(block) {
            return match resource {
                ResourceSound::Stone if matches!(block.launch_id(), 4217 | 4219..=4222) => {
                    Self::ResinBrick
                }
                ResourceSound::Stone => Self::Stone,
                ResourceSound::Bone => Self::Bone,
                ResourceSound::Grass => Self::Grass,
                ResourceSound::Netherite => Self::Netherite,
                ResourceSound::Debris => Self::Debris,
                ResourceSound::Deepslate => Self::Deepslate,
                ResourceSound::GoldOre => Self::GoldOre,
                ResourceSound::Glass => Self::Glass,
                ResourceSound::Cinnabar => Self::Cinnabar,
                ResourceSound::Sulfur => Self::Sulfur,
                ResourceSound::ChiseledSoulshale => Self::ChiseledSoulshale,
                ResourceSound::PackedIce => Self::PackedIce,
                ResourceSound::BlueIce => Self::BlueIce,
                ResourceSound::Snow => Self::Snow,
            };
        }
        if block.is_aquatic_plant() {
            return match block.launch_id() {
                4278 => Self::Grass,
                4281 => Self::Pickle,
                _ => Self::WetGrass,
            };
        }
        if let Some(coral) = block.coral() {
            return if !coral.alive() {
                Self::Stone
            } else if coral.form() == rustcraft_voxel::CoralForm::Cube {
                Self::Reef
            } else {
                Self::WetGrass
            };
        }
        if let Some(m) = block.copper() {
            return match m.sound {
                rustcraft_voxel::CopperSound::Stone => Self::Stone,
                rustcraft_voxel::CopperSound::Deepslate => Self::Deepslate,
                rustcraft_voxel::CopperSound::Copper => Self::Copper,
                rustcraft_voxel::CopperSound::Grate => Self::Grate,
                rustcraft_voxel::CopperSound::Chain => Self::Chain,
                rustcraft_voxel::CopperSound::Bulb => Self::Bulb,
            };
        }
        if let Some(m) = block.garden() {
            return Self::Garden(m.sound);
        }
        if block.scaffolding().is_some() {
            return Self::Scaffolding;
        }
        if block.is_banner() {
            return Self::Wood;
        }
        if block.launch_id() == 203 {
            return if block == Block::BambooShoot {
                Self::Shoot
            } else {
                Self::Stalk
            };
        }
        if let Some(kind) = block.wood_kind() {
            match kind.sound {
                Sound::Cherry => return Self::Cherry,
                Sound::Nether => return Self::NetherWood,
                Sound::Bamboo => return Self::Bamboo,
                Sound::Wood => {}
            }
        }
        // The original slab IDs also cover stone, brick and sandstone.
        if block.is_wood_shelf()
            || matches!(block.launch_id(), 138 | 141)
            || block.slab().is_some_and(|s| s.lower == Block::WoodenSlab)
        {
            return Self::Wood;
        }
        match block.launch_id() {
            4218 | 4308 => return Self::Resin,
            4307 => return Self::Heart,
            4224 | 4225 | 4228 => return Self::Froglight,
            _ => {}
        }
        if let Some(rock) = block.quarry_source() {
            return match rock {
                Block::RedSand => Self::Sand,
                Block::NetherQuartzOre => Self::NetherOre,
                Block::GildedBlackstone => Self::Gilded,
                Block::Deepslate | Block::CobbledDeepslate => Self::Deepslate,
                Block::PolishedDeepslate => Self::PolishedSlate,
                Block::DeepslateTiles | Block::CrackedDeepslateTiles => Self::DarkTile,
                Block::DeepslateBricks
                | Block::CrackedDeepslateBricks
                | Block::ChiseledDeepslate => Self::DarkBrick,
                Block::Tuff | Block::ChiseledTuff => Self::Tuff,
                Block::TuffBricks | Block::ChiseledTuffBricks => Self::TuffBrick,
                Block::PolishedTuff => Self::PolishedTuff,
                Block::Calcite
                | Block::CalcitePillar
                | Block::PolishedCalcite
                | Block::PolishedCalciteBricks => Self::Calcite,
                Block::Basalt | Block::PolishedBasalt | Block::SmoothBasalt => Self::Basalt,
                _ => Self::Stone,
            };
        }
        // Shared IDs can carry both ordinary and fired Nether masonry.
        let material = block
            .wall_source()
            .or_else(|| block.stair().map(|s| s.source()))
            .or_else(|| block.slab().map(|s| s.source))
            .unwrap_or(block);
        if material == Block::MudBricks {
            return Self::MudBrick;
        }
        if matches!(
            material,
            Block::NetherBricks
                | Block::RedNetherBricks
                | Block::CrackedNetherBricks
                | Block::ChiseledNetherBricks
                | Block::NetherFence
        ) {
            return Self::NetherBrick;
        }
        match block.launch_id() {
            2
            | 6
            | 31
            | 32
            | 37..=40
            | 59
            | 81
            | 83
            | 86
            | 91
            | 99
            | 100
            | 103..=105
            | 110
            | 115
            | 250
            | 4187..=4199
            | 4287
            | 4305
            | 4306 => Self::Grass,
            3 | 60 | 82 | 88 => Self::Dirt,
            5
            | 25
            | 29
            | 33
            | 34
            | 36
            | 47
            | 50
            | 53
            | 54
            | 58
            | 63..=65
            | 68
            | 72
            | 75
            | 76
            | 84
            | 85
            | 95
            | 96
            | 107
            | 206
            | 212
            | 213
            | 223
            | 236
            | 237
            | 247
            | 4291..=4293 => Self::Wood,
            4317 => Self::Netherite,
            4318 | 4319 => Self::Metal,
            4327 => Self::Bookshelf,
            4328 => Self::Pottery,
            214 => Self::Chain,
            4174 | 4175 | 4179..=4186 => Self::Lantern,
            4176
            | 4177
            | 4246
            | 4247
            | 4250
            | 4254
            | 4256
            | 4273
            | 4274
            | 4285
            | 4289
            | 4290
            | 4301..=4303 => Self::Wood,
            4288 => Self::Metal,
            4200..=4216 => Self::Wax,
            8..=11 | 4229 => Self::Water,
            4231 => Self::Dirt,
            4234..=4239 | 4385..=4388 => Self::Glass,
            4248 | 4249 => Self::Sulfur,
            4251 | 4252 | 4377 | 4378 => Self::Stone,
            4232 => Self::Cloth,
            4253 => Self::Bramble,
            4255 => Self::Crop,
            4304 => Self::Shelf,
            12 | 252 | 4335 => Self::Sand,
            13 | 4336 => Self::Gravel,
            17 | 151..=154 => Self::Bark,
            155 | 156 => Self::Dirt,
            242 => Self::PackedMud,
            4296..=4298 => Self::Anvil,
            4300 => Self::Wood,
            248 | 249 | 4299 => Self::Stone,
            157 if block.nylium() => Self::Nylium,
            4329 | 4332 => Self::SculkSensor,
            4330 => Self::Sculk,
            4331 => Self::SculkCatalyst,
            4333 => Self::SculkShrieker,
            4334 => Self::SculkVein,
            157 => Self::Wart,
            158 if block.nether_vine() != 0 => Self::Tendril,
            158 => Self::Fungus,
            18 | 106 | 111 => Self::Leaves,
            19 | 26 | 30 | 35 | 46 | 92 | 147 | 148 | 171 => Self::Cloth,
            20 | 79 | 89 | 102 | 160 | 253 | 4277 => Self::Glass,
            27 | 28 | 41 | 42 | 52 | 57 | 66 | 71 | 101 | 117 | 118 | 144 | 207 | 208 | 210
            | 211 | 4275 | 4276 => Self::Metal,
            143 => Self::Deepslate,
            78 | 80 | 4178 => Self::Snow,
            _ => Self::Stone,
        }
    }

    // Pitch (Hz), resonance level and decay (s), grain filter and level.
    fn voice(self) -> (f32, f32, f32, f32, f32) {
        match self {
            Self::Garden(sound) => garden::voice(sound),
            Self::Bramble => (394., 0.19, 0.016, 0.58, 1.22),
            Self::Crop => (249., 0.16, 0.018, 0.41, 1.19),
            // A hollow, dry click and a heavy alloy with a low, damped ring.
            Self::Bone => (628., 0.52, 0.012, 0.39, 0.77),
            Self::Netherite => (264., 0.41, 0.043, 0.26, 0.91),
            Self::Debris => (192., 0.43, 0.037, 0.25, 1.28),
            Self::GoldOre => (411., 0.29, 0.023, 0.48, 1.12),
            // Cinnabar rings above a dry, granular sulfur impact.
            Self::Cinnabar => (386., 0.48, 0.029, 0.38, 0.93),
            Self::Sulfur => (243., 0.23, 0.018, 0.32, 1.44),
            Self::ChiseledSoulshale => (168., 0.52, 0.048, 0.22, 1.07),
            Self::PackedIce => (676., 0.33, 0.027, 0.46, 1.03),
            Self::BlueIce => (944., 0.45, 0.047, 0.51, 0.78),
            Self::NetherBrick => (469., 0.49, 0.034, 0.40, 0.86),
            Self::Deepslate => (227., 0.39, 0.026, 0.25, 1.12),
            Self::Nylium => (219., 0.26, 0.021, 0.21, 1.34),
            Self::Wart => (148., 0.38, 0.041, 0.14, 1.17),
            Self::Fungus => (288., 0.25, 0.016, 0.32, 1.26),
            Self::Tendril => (368., 0.2, 0.017, 0.48, 1.18),
            Self::DarkBrick => (294., 0.44, 0.025, 0.30, 1.02),
            Self::DarkTile => (328., 0.47, 0.034, 0.36, 0.92),
            Self::PolishedSlate => (274., 0.51, 0.029, 0.35, 0.89),
            Self::Tuff => (214., 0.28, 0.017, 0.27, 1.31),
            Self::PolishedTuff => (241., 0.42, 0.021, 0.38, 1.05),
            Self::TuffBrick => (289., 0.35, 0.022, 0.34, 1.15),
            Self::Calcite => (577., 0.44, 0.033, 0.49, 0.98),
            Self::Basalt => (184., 0.38, 0.025, 0.22, 1.27),
            Self::Gilded => (414., 0.43, 0.037, 0.48, 0.94),
            Self::NetherOre => (372., 0.34, 0.021, 0.37, 1.30),
            Self::Stone => (343., 0.35, 0.019, 0.31, 1.00),
            Self::Pickle => (284., 0.57, 0.028, 0.13, 0.87),
            // A muted, soft landing with longer resonances in the hollow bones.
            Self::Sculk => (142., 0.37, 0.033, 0.12, 1.09),
            Self::SculkVein => (236., 0.27, 0.022, 0.21, 1.18),
            Self::SculkSensor => (337., 0.46, 0.039, 0.24, 0.91),
            Self::SculkCatalyst => (198., 0.47, 0.052, 0.19, 1.07),
            Self::SculkShrieker => (454., 0.52, 0.047, 0.32, 0.87),
            Self::WetGrass => (225., 0.11, 0.014, 0.17, 1.31),
            Self::Reef => (526., 0.45, 0.024, 0.47, 1.17),
            Self::Shelf => (168., 0.74, 0.056, 0.16, 0.63),
            Self::Wood => (261., 0.55, 0.038, 0.23, 0.86),
            // A hollow low knock with a papery scuff.
            Self::Bookshelf => (208., 0.60, 0.044, 0.34, 0.75),
            Self::Cherry => (323., 0.64, 0.045, 0.29, 0.74),
            Self::NetherWood => (192., 0.43, 0.052, 0.17, 0.95),
            Self::Scaffolding => (487., 0.79, 0.047, 0.39, 0.59),
            Self::Bamboo => (424., 0.67, 0.036, 0.45, 0.73),
            Self::Stalk => (531., 0.51, 0.029, 0.32, 0.78),
            Self::Shoot => (207., 0.10, 0.019, 0.21, 1.37),
            Self::Bark => (194., 0.57, 0.034, 0.29, 1.12),
            Self::Copper => (481., 0.48, 0.073, 0.38, 0.83),
            // Thin ribs sustain a higher and shorter ring than a solid plate.
            Self::Grate => (679., 0.38, 0.049, 0.44, 0.91),
            Self::Anvil => (836., 0.68, 0.092, 0.29, 0.46),
            Self::Metal => (557., 0.34, 0.060, 0.37, 0.80),
            Self::Chain => (834., 0.43, 0.067, 0.41, 0.64),
            Self::Lantern => (742., 0.51, 0.063, 0.38, 0.53),
            // The split core carries a lower, longer resonance than ordinary wood.
            Self::Heart => (165., 0.64, 0.081, 0.17, 0.78),
            // The brief tap of hard wax dies away before the dry flakes.
            Self::Resin => (345., 0.26, 0.013, 0.35, 0.66),
            Self::ResinBrick => (528., 0.39, 0.021, 0.63, 0.83),
            Self::Froglight => (310., 0.33, 0.031, 0.28, 0.68),
            Self::Wax => (416., 0.25, 0.009, 0.29, 0.64),
            Self::Bulb => (568., 0.76, 0.072, 0.35, 0.33),
            Self::Pottery => (534., 0.64, 0.081, 0.29, 0.61),
            Self::Glass => (808., 0.27, 0.055, 0.42, 0.63),
            Self::Dirt => (129., 0.21, 0.019, 0.21, 1.58),
            // Packed earth has a muffled thud. Dry edges add a short,
            // higher knock and a finer crumble to the cut brick shapes.
            Self::PackedMud => (181., 0.28, 0.015, 0.18, 1.53),
            Self::MudBrick => (321., 0.42, 0.023, 0.29, 1.21),
            Self::Grass => (152., 0.13, 0.016, 0.37, 1.47),
            Self::Leaves => (296., 0.09, 0.010, 0.49, 1.52),
            Self::Sand => (192., 0.09, 0.013, 0.28, 1.80),
            Self::Gravel => (410., 0.24, 0.016, 0.43, 1.28),
            Self::Cloth => (110., 0.14, 0.022, 0.14, 1.25),
            Self::Snow => (264., 0.14, 0.019, 0.19, 1.62),
            Self::Water => (360., 0.16, 0.027, 0.25, 1.43),
        }
    }
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.0 >> 8) as f32 / 8388608. - 1.
    }
}

pub(super) fn render(hit: Impact, block: Block, gain: f32, variant: u32) -> Vec<f32> {
    let block = block.infested_host().unwrap_or(block);
    // Fruit stems share the woody fracture, but planting sounds like a
    // crop. Footsteps and light hits on soft foliage rustle like grass.
    let surface = match (Surface::of(block), hit) {
        (Surface::Bramble | Surface::Crop, Impact::Step | Impact::Tap) => Surface::Grass,
        (Surface::Wood, Impact::Place) if matches!(block.launch_id(), 4273 | 4274) => Surface::Crop,
        (other, _) => other,
    };
    let (pitch, ring, decay, color, grit) = surface.voice();
    let hanging = matches!(block.launch_id(), 212 | 213);
    let gain = gain
        * match (surface, hit) {
            (Surface::Garden(sound), _) => garden::tuning(sound, hit, variant).0,
            (Surface::Bramble, Impact::Place | Impact::Break) => 0.8,
            (Surface::Crop, Impact::Place) => 0.45,
            (Surface::Crop, Impact::Break) => 0.9,
            (Surface::Anvil, Impact::Step) => 0.3,
            (Surface::Anvil, _) => 0.65,
            (Surface::Heart, Impact::Break) => 0.5,
            (Surface::Scaffolding, Impact::Place) => 0.9,
            (Surface::Scaffolding, Impact::Break) => 0.8,
            (Surface::Bone, Impact::Place | Impact::Break) => 0.9,
            (Surface::Netherite, Impact::Place | Impact::Break) => 0.95,
            (Surface::PackedMud, _) => 0.3,
            (Surface::MudBrick, _) => 0.5,
            (Surface::Chain, Impact::Place | Impact::Break) => 0.5,
            (Surface::Chain, Impact::Tap) => 0.8,
            (Surface::WetGrass, Impact::Place | Impact::Break) => 0.8,
            (Surface::Bamboo, Impact::Place | Impact::Break) if hanging => 0.8,
            (Surface::Bamboo, Impact::Tap) if hanging => 0.7,
            (Surface::NetherWood, Impact::Tap) if hanging => 0.8,
            (Surface::NetherBrick, Impact::Place | Impact::Break) => 0.8,
            (Surface::Bamboo, Impact::Place | Impact::Break | Impact::Tap) => 0.9,
            (Surface::DarkBrick, Impact::Place | Impact::Break)
            | (Surface::DarkTile, Impact::Place) => 0.85,
            (Surface::DarkTile, Impact::Break) => 0.92,
            (Surface::Calcite, Impact::Place) => 0.94,
            (Surface::Calcite, Impact::Break) => 0.9,
            _ => 1.,
        };
    let standard_pitch = block.is_head()
        || block.is_shulker_box()
        || matches!(block.launch_id(), 248..=250 | 4187..=4239 | 4246..=4256 | 4273 | 4274 | 4278..=4287 | 4296..=4300 | 4305..=4308 | 4327..=4336 | 4377 | 4378 | 4385..=4388)
        || ResourceSound::of(block).is_some();
    let pitch = pitch
        * match (surface, hit) {
            (Surface::Garden(sound), _) => garden::tuning(sound, hit, variant).1,
            (Surface::Crop, Impact::Place) if variant & 1 == 1 => 0.96,
            (Surface::Scaffolding, Impact::Break) => 1.12,
            (Surface::Scaffolding, Impact::Place) => 0.8,
            (Surface::Scaffolding, Impact::Tap) => 0.5,
            (Surface::PackedMud, Impact::Step) => 0.95,
            (Surface::PackedMud | Surface::MudBrick, Impact::Tap) => 0.5,
            (Surface::PackedMud | Surface::MudBrick, Impact::Place | Impact::Break) => 0.8,
            (Surface::Netherite, Impact::Place | Impact::Break) if variant & 1 == 1 => 0.72,
            (Surface::Cinnabar | Surface::Sulfur, _) => 1.,
            (_, Impact::Tap) if standard_pitch => 0.5,
            (_, Impact::Place | Impact::Break) if standard_pitch => 0.8,
            (_, Impact::Tap) if block.copper().is_some() => 0.5,
            (_, Impact::Place | Impact::Break) if block.copper().is_some() => 0.8,
            (Surface::Metal, Impact::Tap) if block.launch_id() == 207 => 0.75,
            (Surface::Metal, Impact::Place | Impact::Break) if block.launch_id() == 207 => 1.2,
            (Surface::Metal, Impact::Step) if block.launch_id() == 207 => 1.5,
            (Surface::Metal, Impact::Tap) if block.launch_id() == 208 => 0.5,
            (Surface::Metal, Impact::Place | Impact::Break) if block.launch_id() == 208 => 0.8,
            (Surface::Reef, Impact::Step) => 1.5,
            (_, Impact::Tap) if block.coral().is_some() => 0.5,
            (_, Impact::Place | Impact::Break) if block.coral().is_some() => 0.8,
            (Surface::Bamboo, Impact::Tap) if hanging => 0.55,
            (_, Impact::Tap) if hanging || surface == Surface::Chain => 0.5,
            (_, Impact::Place | Impact::Break) if hanging || surface == Surface::Chain => 0.8,
            (Surface::NetherWood, Impact::Tap) => 0.45,
            (Surface::NetherWood, Impact::Place | Impact::Break) => 0.72,
            (Surface::Wood | Surface::Cherry | Surface::Bamboo, Impact::Tap) => 0.5,
            (Surface::Wood | Surface::Cherry | Surface::Bamboo, Impact::Place | Impact::Break) => {
                0.8
            }
            (Surface::DarkTile, Impact::Tap | Impact::Break) => 1.3,
            (Surface::DarkTile | Surface::PolishedTuff, _) => 1.2,
            _ => 1.,
        };
    let mut rng = Noise(variant.wrapping_mul(0x9e37_79b9));
    // Gain, body pitch, damping, texture spread, contacts, total length in ms.
    let (level, weight, duration, spread, count, ms) = match hit {
        Impact::Step => (0.061, 97., 0.031, 0.066, 4, 220),
        Impact::Tap => (0.086, 158., 0.018, 0.017, 3, 140),
        // Drag the hoe through the soil after the initial impact.
        Impact::Till => (0.155, 131., 0.027, 0.136, 9, 270),
        Impact::Strip => (0.142, 157., 0.018, 0.080, 4, 300),
        Impact::Place => (0.156, 112., 0.033, 0.033, 4, 220),
        Impact::Break => (0.194, 118., 0.038, 0.110, 8, 350),
    };
    let step = hit == Impact::Step;
    let fracture = hit == Impact::Break;
    let wet = surface == Surface::Water;
    let shards = fracture
        && (block.pot_cracked()
            || matches!(
                surface,
                Surface::Glass | Surface::PackedIce | Surface::BlueIce
            ));
    let speed = 1. + 0.091 * rng.next();
    let pitch = pitch * speed * if step { 0.77 } else { 1. };
    let weight = weight * (1. + 0.09 * rng.next());
    let mut out = vec![0.; RATE as usize * ms / 1000];
    let decay = decay * if step || hit == Impact::Tap { 0.72 } else { 1. };
    let ring = ring * if step { 0.55 } else { 1. };
    let mass = if matches!(
        surface,
        Surface::Leaves
            | Surface::Pickle
            | Surface::WetGrass
            | Surface::Sand
            | Surface::Snow
            | Surface::Wax
            | Surface::Resin
            | Surface::Froglight
            | Surface::Water
            | Surface::Garden(
                GardenSound::AzaleaLeaves
                    | GardenSound::MossCarpet
                    | GardenSound::LeafLitter
                    | GardenSound::SporeBlossom
                    | GardenSound::CaveVines
                    | GardenSound::HangingRoots
            )
    ) {
        0.36
    } else {
        0.60
    };
    let attack = if step { 360. } else { 980. };
    for (i, s) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        let onset = 1. - (-attack * t).exp();
        let thump = TAU * weight * (t + 0.008 * (1. - (-76. * t).exp()));
        // A short pitch scoop gives the fleshy tube a rubbery pop.
        let note = TAU
            * pitch
            * if surface == Surface::Pickle {
                t + 0.012 * (1. - (-94. * t).exp())
            } else {
                t
            };
        *s = onset
            * (mass * thump.sin() * (-t / duration).exp()
                + ring * (note.sin() + 0.42 * (note * 2.47).sin()) * (-t / decay).exp());
    }
    // Irregular heel-to-toe scuff, splinters or falling pieces. Band-limit
    // each little burst separately so its tail cannot turn into steady hiss.
    for n in 0..count {
        let u = n as f32 / count as f32;
        let start = (RATE * spread * u * (1. + 0.24 * rng.next())) as usize;
        let strength = (1. - 0.63 * u) * (0.86 + 0.14 * rng.next());
        let width = if fracture || wet { 0.028 } else { 0.016 } * (1. + 0.29 * rng.next());
        let filter = color * (1. + 0.20 * rng.next()) * if step { 0.76 } else { 1. };
        // A short metal reply rides on the board's wood resonance.
        let clink = if hanging || surface == Surface::Chain {
            (1040. + 110. * rng.next()) * speed
        } else if surface == Surface::Scaffolding {
            // Loose canes knock against each other as the bindings give.
            pitch * (1.33 + 0.20 * rng.next())
        } else if wet
            || shards
            || (fracture
                && matches!(
                    surface,
                    Surface::Gravel
                        | Surface::MudBrick
                        | Surface::Garden(GardenSound::Gravel)
                        | Surface::Wood
                        | Surface::Heart
                        | Surface::Bookshelf
                        | Surface::Bark
                ))
        {
            pitch * (1.51 + 0.59 * rng.next())
        } else {
            0.
        };
        let (mut fast, mut smooth, mut slow) = (0., 0., 0.);
        for (i, s) in out[start..]
            .iter_mut()
            .take((RATE * width * 5.) as usize)
            .enumerate()
        {
            let t = i as f32 / RATE;
            fast += filter * (rng.next() - fast);
            smooth += filter * (fast - smooth);
            slow += 0.052 * (smooth - slow);
            let env = (1. - (-attack * t).exp()) * (-t / width).exp();
            let mut sound = grit * (smooth - slow);
            if clink > 0. {
                let time = if wet { t + 5. * t * t } else { t };
                sound += (TAU * clink * time).sin() * if wet || shards { 0.30 } else { 0.24 };
            }
            *s += strength * env * sound;
        }
    }
    // The edge catches before it travels down the grain. Successive
    // fibres lift faster at the end, with less pressure on the blade.
    if hit == Impact::Strip {
        let mut fast = 0.;
        let mut slow = 0.;
        let pitch = 28. + rng.next() * 3.;
        for (i, sample) in out.iter_mut().enumerate() {
            let t = i as f32 / RATE;
            let u = ((t - 0.024) / 0.232).clamp(0., 1.);
            let pressure = 4. * u * (1. - u);
            let fibre = (TAU * pitch * (u + 0.7 * u * u)).sin();
            fast += (0.29 + 0.16 * u) * (rng.next() - fast);
            slow += 0.08 * (fast - slow);
            *sample += (0.89 + 0.42 * fibre) * pressure * (fast - slow);
        }
    }
    let volume = level * (1. + 0.075 * rng.next()) * gain;
    let len = out.len();
    for (i, s) in out.iter_mut().enumerate() {
        // A short release also protects against cuts through a ringing tail.
        *s *= volume * ((len - 1 - i) as f32 / 240.).min(1.);
    }
    out
}

#[test]
fn archaeology_respects_each_host_surface_through_all_dust_stages() {
    for &block in Block::ALL {
        if let Some(host) = block.brush_host() {
            assert!(Surface::of(block) == Surface::of(host));
            for hit in [Impact::Step, Impact::Tap, Impact::Place, Impact::Break] {
                assert_eq!(
                    render(hit, block, 1., 1),
                    render(hit, Block::from_item(block.launch_id(), 0).unwrap(), 1., 1),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculk_contact_follows_the_material_across_water_and_activation() {
        use Impact::*;
        let mut distinct = Vec::new();
        for id in 4330..=4334 {
            let block = Block::from_item(id, 0).unwrap();
            let clip = render(Break, block, 1., 7);
            assert!(!distinct.contains(&clip));
            assert_ne!(clip, render(Break, Block::Stone, 1., 7));
            assert_ne!(clip, render(Tap, block, 1., 7));
            distinct.push(clip);
        }
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4329..=4334))
        {
            let id = if b.launch_id() == 4329 {
                4332
            } else {
                b.launch_id()
            };
            assert!(Surface::of(b) == Surface::of(Block::from_item(id, 0).unwrap()));
        }
    }

    #[test]
    fn earthen_contacts_follow_the_wood_and_fired_clay_through_rotation() {
        use Impact::*;
        for hit in [Step, Tap, Place, Break] {
            let play = |block| render(hit, block, 1., 17);
            let oak = play(Block::ChiseledBookshelf);
            assert_ne!(oak, play(Block::Planks));
            let clay = play(Block::DecoratedPot);
            assert!(clay != oak && clay != play(Block::Stone) && clay != play(Block::Glass));
            for turn in 0..4 {
                assert_eq!(play(Block::chiseled_bookshelf(turn, 42)), oak);
                assert_eq!(play(Block::decorated_pot(turn, true, false)), clay);
                assert_eq!(
                    play(Block::decorated_pot(turn, false, true)) != clay,
                    hit == Break
                );
            }
        }
    }

    #[test]
    fn craft_station_contacts_sound_like_wood_in_every_pose() {
        for impact in [Impact::Place, Impact::Tap, Impact::Break, Impact::Step] {
            let wood = render(impact, Block::Planks, 1., 6);
            for &block in Block::ALL
                .iter()
                .filter(|b| matches!(b.launch_id(), 4291..=4293))
            {
                assert_eq!(render(impact, block, 1., 6), wood, "{block:?}");
            }
        }
    }

    #[test]
    fn banner_contacts_use_the_oak_voice_in_every_pose() {
        for &block in Block::ALL.iter().filter(|b| b.is_banner()) {
            assert!(Surface::of(block) == Surface::Wood);
        }
        for impact in [Impact::Place, Impact::Tap, Impact::Break, Impact::Step] {
            let wood = render(impact, Block::Planks, 1., 6);
            assert_eq!(render(impact, Block::WhiteBanner, 1., 6), wood);
            assert_eq!(render(impact, Block::BlackWallBannerW, 1., 6), wood);
            assert_ne!(render(impact, Block::Wool, 1., 6), wood);
        }
    }

    #[test]
    fn wild_growth_materials_follow_each_state_and_avoid_stone_fallback() {
        for &block in Block::ALL {
            match block.launch_id() {
                4301..=4303 => assert!(Surface::of(block) == Surface::Wood),
                4304 => assert!(Surface::of(block) == Surface::Shelf),
                _ => {}
            }
        }
        for hit in [Impact::Step, Impact::Place, Impact::Break, Impact::Tap] {
            let shelf = render(hit, Block::ShelfMushroom, 1., 3);
            assert!(shelf.iter().any(|s| s.abs() > 0.005));
            assert_ne!(shelf, render(hit, Block::Planks, 1., 3));
            assert_ne!(shelf, render(hit, Block::Stone, 1., 3));
        }
    }

    #[test]
    fn earthen_profiles_hooks_and_potted_plants_keep_their_contact_material() {
        use Block::*;
        use Impact::*;
        for action in [Step, Tap, Place, Break] {
            let play = |block| render(action, block, 1., 17);
            let brick = play(MudBricks);
            let packed = play(PackedMud);
            assert!(brick != packed && packed != play(Mud) && brick != play(Bricks));
            let wood = play(Planks);
            let stone = play(CopperOre);
            assert!(wood != stone && play(PottedDandelion) != play(Flower));
            for &block in Block::ALL {
                let expected = match block.launch_id() {
                    244..=246 => &brick,
                    247 => &wood,
                    248 | 249 | 4320..=4326 => &stone,
                    _ => continue,
                };
                assert!(&play(block) == expected, "{block:?}");
            }
        }
    }

    #[test]
    fn reef_materials_distinguish_living_colonies_from_the_stony_skeleton() {
        use Surface::*;
        let mut count = [0; 3];
        for &block in Block::ALL.iter().filter(|b| b.coral().is_some()) {
            let index = if block.variant() >= 5 {
                0
            } else if block.launch_id() == 216 {
                1
            } else {
                2
            };
            assert!(
                Surface::of(block) == [Stone, Reef, WetGrass][index],
                "{block:?}"
            );
            count[index] += 1;
        }
        assert_eq!(count, [65, 5, 60]);
        for hit in [Impact::Step, Impact::Tap, Impact::Place, Impact::Break] {
            let samples = [
                Block::TubeCoral,
                Block::TubeCoralBlock,
                Block::DeadTubeCoralBlock,
            ]
            .map(|b| render(hit, b, 1., 32));
            for wave in &samples {
                assert!(wave.iter().all(|x| x.is_finite() && x.abs() < 1.));
                assert!(wave.iter().any(|x| x.abs() > 0.001));
            }
            assert_ne!(samples[0], samples[1]);
            assert_ne!(samples[1], samples[2]);
            assert_ne!(samples[0], samples[2]);
        }
    }

    #[test]
    fn surfaces_follow_variants_and_shared_slab_ids() {
        use Surface::*;
        for (block, family) in [
            (Block::CopperTorch, Wood),
            (Block::CopperWallTorchWest, Wood),
            (Block::LightningRod, Copper),
            (Block::WetChargedWaxedOxidizedLightningRodWest, Copper),
            (Block::CopperOre, Stone),
            (Block::RawCopperBlock, Stone),
            (Block::DeepslateCopperOre, Deepslate),
            (Block::CopperBlock, Copper),
            (Block::WaxedWeatheredCopper, Copper),
            (Block::Anvil, Anvil),
            (Block::ChippedAnvilWest, Anvil),
            (Block::DamagedAnvilSouth, Anvil),
            (Block::GrindstoneCeilingEast, Stone),
            (Block::SmithingTable, Wood),
            (Block::Hopper, Metal),
            (Block::DisabledHopperEast, Metal),
            (Block::ActivatorRail, Metal),
            (Block::WetActiveActivatorRailUpNorth, Metal),
            (Block::WoodenSlab, Wood),
            (Block::DoubleWoodenSlab, Wood),
            (Block::WetUpperBlackWoolStairsEast, Cloth),
            (Block::DoubleOrangeWoolSlab, Cloth),
            (Block::DoublePinkConcreteSlab, Stone),
            (Block::MagentaConcreteStairs, Stone),
            (Block::EmeraldOre, Stone),
            (Block::NetherFence, NetherBrick),
            (Block::RedNetherBrickSlab, NetherBrick),
            (Block::NetherBrickWall, NetherBrick),
            (Block::WetRedNetherBrickWall, NetherBrick),
            (Block::WetMossyStoneBrickWall, Stone),
            (Block::DeepslateEmeraldOre, Deepslate),
            (Block::WetDeepslateBrickWall, DarkBrick),
            (Block::CrackedDeepslateTiles, DarkTile),
            (Block::PolishedDeepslateSlab, PolishedSlate),
            (Block::WetUpperTuffStairsEast, Tuff),
            (Block::ChiseledTuffBricks, TuffBrick),
            (Block::PolishedTuffSlab, PolishedTuff),
            (Block::CalcitePillarX, Calcite),
            (Block::PolishedBasaltZ, Basalt),
            (Block::GildedBlackstone, Gilded),
            (Block::NetherQuartzOre, NetherOre),
            (Block::RedSand, Sand),
            (Block::EmeraldBlock, Metal),
            (Block::LightWeightedPressurePlate, Metal),
            (Block::HeavyWeightedPressurePlate15, Metal),
            (Block::Slab, Stone),
            (Block::DoubleSlab, Stone),
            (Block::Bed, Cloth),
            (Block::GlassPane, Glass),
            (Block::FlowingWater, Water),
            (Block::SnowLayer, Snow),
            (Block::PowderSnow, Snow),
            (Block::OpenWoodDoor, Wood),
            (Block::OpenIronDoor, Metal),
            (Block::IronTrapdoor, Metal),
            (Block::RedstoneBlock, Metal),
            (Block::RedstoneLamp, Glass),
            (Block::LitRedstoneLamp, Glass),
            (Block::RedstoneWallTorchNorth, Wood),
            (Block::UnlitRedstoneWallTorchSouth, Wood),
        ] {
            assert!(Surface::of(block) == family, "{block:?}");
        }
        for &block in Block::ALL {
            if matches!(block.launch_id(), 218 | 219) {
                let family = match block {
                    Block::CopperOre | Block::RawCopperBlock => Stone,
                    Block::DeepslateCopperOre => Deepslate,
                    Block::CopperBlock
                    | Block::ExposedCopper
                    | Block::WeatheredCopper
                    | Block::OxidizedCopper
                    | Block::WaxedCopperBlock
                    | Block::WaxedExposedCopper
                    | Block::WaxedWeatheredCopper
                    | Block::WaxedOxidizedCopper => Copper,
                    _ => panic!("unclassified copper sound {block:?}"),
                };
                assert!(Surface::of(block) == family, "{block:?}");
            } else if block.launch_id() == 203 {
                assert!(
                    Surface::of(block)
                        == if block == Block::BambooShoot {
                            Shoot
                        } else {
                            Stalk
                        }
                );
            } else if let Some(kind) = block.wood_kind() {
                let family = match kind.meta {
                    7 => Cherry,
                    10 | 11 => NetherWood,
                    12 => Bamboo,
                    _ if matches!(block.launch_id(), 17 | 151..=153) => Bark,
                    _ => Wood,
                };
                assert!(Surface::of(block) == family, "{block:?}");
            } else if block.slab().is_some_and(|s| s.lower == Block::WoodenSlab) {
                assert!(Surface::of(block) == Wood, "{block:?}");
            } else if matches!(block.launch_id(), 157 | 158) {
                let family = match block {
                    Block::CrimsonNylium | Block::WarpedNylium => Nylium,
                    Block::NetherWartBlock | Block::WarpedWartBlock | Block::Shroomlight => Wart,
                    Block::CrimsonRoots
                    | Block::WarpedRoots
                    | Block::CrimsonFungus
                    | Block::WarpedFungus
                    | Block::NetherSprouts => Fungus,
                    _ => {
                        assert_ne!(block.nether_vine(), 0);
                        Tendril
                    }
                };
                assert!(Surface::of(block) == family, "{block:?}");
            } else if let Some(coral) = block.coral() {
                // Only living variants share their family's first voice.
                // Dead plants, fans and blocks all use the stone surface.
                let base = if coral.alive() {
                    Block::from_launch_id(block.launch_id()).unwrap()
                } else {
                    Block::Stone
                };
                assert!(Surface::of(block) == Surface::of(base), "{block:?}");
            } else if block.launch_id() == 4153 {
                // Petrified oak uses the plank texture but sounds like stone.
                assert!(Surface::of(block) == Stone, "{block:?}");
            } else if let Some(parent) = block
                .wall_source()
                .or_else(|| block.slab().map(|s| s.source))
                .or_else(|| block.stair().map(|s| s.source()))
            {
                assert!(Surface::of(block) == Surface::of(parent), "{block:?}");
            } else {
                let base = block
                    .quarry_source()
                    .unwrap_or_else(|| Block::from_launch_id(block.launch_id()).unwrap());
                assert!(Surface::of(block) == Surface::of(base), "{block:?}");
            }
        }
    }

    #[test]
    fn copper_ore_breaks_match_raw_storage_and_finish_does_not_change_the_plate() {
        use Block::*;
        use Impact::*;
        for action in [Step, Tap, Place, Break] {
            for variant in [0, 1, 2, 3, u32::MAX] {
                let play = |b| render(action, b, 1., variant);
                let ore = play(CopperOre);
                let deep = play(DeepslateCopperOre);
                let plate = play(CopperBlock);
                assert!(ore == play(RawCopperBlock));
                assert!(ore != deep && deep != plate && plate != ore);
                assert!(plate != play(IronBlock));
                assert_eq!(ore == play(Stone), action == Step);
                assert_eq!(deep == play(Deepslate), action == Step);
                for finish in [
                    ExposedCopper,
                    WeatheredCopper,
                    OxidizedCopper,
                    WaxedCopperBlock,
                    WaxedExposedCopper,
                    WaxedWeatheredCopper,
                    WaxedOxidizedCopper,
                ] {
                    assert!(plate == play(finish), "{finish:?}");
                }
            }
        }
    }

    #[test]
    fn copper_carving_rod_pose_and_torch_mount_keep_their_contact_voice() {
        use Impact::*;
        let mut count = 0;
        for &block in Block::ALL {
            let control = match block.launch_id() {
                220 | 221 | 224..=226 => Block::CopperBlock,
                227 => Block::CopperGrate,
                254 => Block::IronChain,
                4163..=4170 => Block::CopperBulb,
                223 => Block::Torch,
                _ => continue,
            };
            for hit in [Step, Tap, Place, Break] {
                let sound = render(hit, block, 1., 6);
                if matches!(block.launch_id(), 227 | 4163..=4170) {
                    assert!(sound.iter().any(|sample| sample.abs() > 0.01));
                    assert!(sound != render(hit, Block::CopperBlock, 1., 6));
                    assert!(sound != render(hit, Block::IronBars, 1., 6));
                }
                assert!(sound == render(hit, control, 1., 6), "{block:?}");
            }
            count += 1;
        }
        assert_eq!(count, 413 + 48 + 32);
    }

    #[test]
    fn amber_impacts_follow_material_across_orientations_and_shapes() {
        let mut seen = 0;
        for &block in Block::ALL {
            let surface = match block.launch_id() {
                4217 | 4219..=4222 => Surface::ResinBrick,
                4218 => Surface::Resin,
                4223 => Surface::Stone,
                4224 | 4225 | 4228 => Surface::Froglight,
                4226 => Surface::Deepslate,
                4227 => Surface::Glass,
                _ => continue,
            };
            assert!(Surface::of(block) == surface, "{block:?}");
            seen += 1;
        }
        assert_eq!(seen, 38);
        for hit in [Impact::Place, Impact::Break, Impact::Step, Impact::Tap] {
            for block in [Block::ResinBlock, Block::ResinBricks, Block::OchreFroglight] {
                let sound = render(hit, block, 1., 6);
                assert!(sound.iter().all(|v| v.is_finite() && v.abs() <= 1.));
                assert!(sound.iter().any(|v| v.abs() > 0.01));
                assert!(sound != render(hit, Block::Stone, 1., 6));
            }
        }
    }

    #[test]
    fn wax_impacts_keep_their_voice_across_colors_counts_and_water() {
        let mut seen = 0;
        for &block in Block::ALL {
            if block.candle().is_some() {
                assert!(Surface::of(block) == Surface::Wax, "{block:?}");
                seen += 1;
            } else if block.cake_candle().is_some() {
                assert!(Surface::of(block) == Surface::Cloth, "{block:?}");
            }
        }
        assert_eq!(seen, 204);
        for hit in [Impact::Place, Impact::Break, Impact::Step, Impact::Tap] {
            let base = render(hit, Block::Candle, 1., 6);
            assert!(base.iter().all(|v| v.is_finite() && v.abs() <= 1.));
            assert!(base.iter().any(|v| v.abs() > 0.01));
            assert!(base != render(hit, Block::Stone, 1., 6));
            assert!(base != render(hit, Block::Candle, 1., 7));
            for &(lit, wet) in &[(true, false), (false, true)] {
                let pose = Block::RedCandle.with_candles(4, lit, wet).unwrap();
                assert!(base == render(hit, pose, 1., 6));
            }
        }
    }

    #[test]
    fn fixture_voices_survive_hanging_water_and_weather() {
        let mut seen = 0;
        for &b in Block::ALL {
            let sample = match b.launch_id() {
                4174 | 4175 | 4179..=4186 => Block::Lantern,
                4176 | 4177 => Block::Torch,
                _ => continue,
            };
            for hit in [Impact::Place, Impact::Break, Impact::Step, Impact::Tap] {
                let actual = render(hit, b, 1., 6);
                assert!(actual == render(hit, sample, 1., 6), "{b:?}");
                assert!(actual.iter().any(|v| v.abs() > 0.01));
                if sample == Block::Lantern {
                    assert!(actual != render(hit, Block::CopperBlock, 1., 6));
                }
            }
            seen += 1;
        }
        assert_eq!(seen, 51);
    }

    #[test]
    fn axe_strip_gives_one_sustained_rasp_after_the_bite() {
        let mut shapes = std::collections::HashSet::new();
        for n in 0..8 {
            let x = render(Impact::Strip, Block::Log, 0.8, n);
            assert_eq!(x.len(), 7200);
            assert!(x.iter().all(|f| f.is_finite() && f.abs() < 0.35));
            for hit in [Impact::Tap, Impact::Till, Impact::Place, Impact::Break] {
                assert_ne!(x[..1600], render(hit, Block::Log, 0.8, n)[..1600]);
            }
            for window in x[1200..4800].as_chunks::<600>().0 {
                assert!(window.iter().any(|s| s.abs() > 0.02));
            }
            assert_eq!(x.first(), Some(&0.));
            assert_eq!(x.last(), Some(&0.));
            assert!(shapes.insert(x[3000].to_bits()));
        }
    }

    #[test]
    fn hoe_scrapes_past_the_initial_knock_without_sounding_like_placement() {
        for variant in 0..8 {
            let hoe = render(Impact::Till, Block::Dirt, 0.8, variant);
            let dirt = render(Impact::Place, Block::Dirt, 0.8, variant);
            assert_eq!(hoe.len(), 6480);
            assert_ne!(hoe[..2400], dirt[..2400]);
            assert!(hoe[2400..].iter().any(|x| x.abs() > 0.005));
            assert_eq!(hoe.last(), Some(&0.));
        }
    }

    #[test]
    fn hanging_boards_carry_both_the_wood_and_the_links() {
        use rustcraft_voxel::{
            signs::{Board, Mount},
            wood,
        };
        for hit in [Impact::Tap, Impact::Place, Impact::Break, Impact::Step] {
            let mut timbres = std::collections::HashSet::new();
            for k in wood::ALL {
                let face = |mount, wet| {
                    Board {
                        kind: k.meta,
                        mount,
                        rotation: 4,
                        wet,
                    }
                    .block()
                    .unwrap()
                };
                let plain = render(hit, face(Mount::Wall, false), 1., 7);
                let tied = render(hit, face(Mount::Converging, false), 1., 7);
                assert_eq!(plain, render(hit, k.planks, 1., 7));
                assert_ne!(plain, tied);
                for mount in [Mount::Bracket, Mount::Parallel] {
                    assert_eq!(tied, render(hit, face(mount, true), 1., 7));
                }
                timbres.insert(tied.iter().map(|v| (v * 32767.) as i16).collect::<Vec<_>>());
            }
            assert_eq!(timbres.len(), 4);
            let chain = render(hit, Block::IronChain, 1., 7);
            assert_ne!(chain, render(hit, Block::IronBlock, 1., 7));
            assert_eq!(chain, render(hit, Block::WetIronChainX, 1., 7));
        }
    }
    #[test]
    fn shulker_contacts_use_the_same_stone_voice_in_all_dyes_and_directions() {
        for hit in [Impact::Tap, Impact::Step, Impact::Place, Impact::Break] {
            let reference = render(hit, Block::ShulkerBox, 1., 27);
            assert!(reference.iter().any(|s| s.abs() > 0.01));
            for &b in Block::ALL.iter().filter(|b| b.is_shulker_box()) {
                assert!(Surface::of(b) == Surface::Stone, "{b:?}");
                assert_eq!(render(hit, b, 1., 27), reference, "{b:?}");
            }
        }
    }

    #[test]
    fn bundles_and_flowers_rustle_while_resource_columns_keep_their_voice_when_turned() {
        for &b in Block::ALL {
            let expected = match b.launch_id() {
                250 | 4098 | 4099 | 4187..=4199 => Surface::Grass,
                4096 | 4101 | 4102 => Surface::Stone,
                4097 => Surface::Bone,
                4100 => Surface::Netherite,
                4103 => Surface::Debris,
                4104..=4109 => Surface::Deepslate,
                4110 => Surface::GoldOre,
                4114 => Surface::Glass,
                4111..=4113 | 4115..=4121 | 4148..=4151 | 4153 => Surface::Stone,
                4122..=4134 => Surface::Cinnabar,
                4135..=4147 => Surface::Sulfur,
                4152 => Surface::ChiseledSoulshale,
                4229 => Surface::Water,
                4230 => Surface::Stone,
                4231 => Surface::Dirt,
                4232 => Surface::Cloth,
                4233 => Surface::of(Block::Fire),
                4234..=4239 | 4385..=4388 => Surface::Glass,
                4248 | 4249 => Surface::Sulfur,
                4250 => Surface::Wood,
                4251 | 4252 | 4377 | 4378 => Surface::Stone,
                4154..=4158 | 4171 => Surface::PackedIce,
                4159..=4162 => Surface::Snow,
                4172 => Surface::BlueIce,
                4253 => Surface::Bramble,
                4254 | 4256 | 4273 | 4274 => Surface::Wood,
                4255 => Surface::Crop,
                4284 | 4286 => Surface::Stone,
                4285 => Surface::Wood,
                4287 => Surface::Grass,
                _ => continue,
            };
            assert!(Surface::of(b) == expected, "{b:?}");
            for hit in [Impact::Tap, Impact::Step, Impact::Place, Impact::Break] {
                let base = Block::from_launch_id(b.launch_id()).unwrap();
                assert_eq!(render(hit, b, 1., 27), render(hit, base, 1., 27), "{b:?}");
            }
        }
    }

    #[test]
    fn forge_contacts_keep_their_material_across_poses() {
        for hit in [Impact::Step, Impact::Tap, Impact::Place, Impact::Break] {
            let strike = |b| render(hit, b, 1., 5);
            let ringing = strike(Block::Anvil);
            assert_ne!(ringing, strike(Block::IronBlock));
            assert_eq!(strike(Block::SmithingTable), strike(Block::Planks));
            for &block in Block::ALL {
                match block.launch_id() {
                    4296..=4298 => assert_eq!(strike(block), ringing),
                    4299 => assert_eq!(strike(block), strike(Block::FlowerPot)),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn contacts_are_immediate_varied_and_quieter_before_fracture() {
        use Block::*;
        use Impact::*;
        let mut sounds = std::collections::HashSet::new();
        for block in [
            Stone,
            BoneBlock,
            Cinnabar,
            Sulfur,
            ChiseledSoulshale,
            PackedIce,
            BlueIce,
            NetheriteBlock,
            DeepslateEmeraldOre,
            CrackedDeepslateTiles,
            DeepslateBricks,
            PolishedDeepslate,
            Tuff,
            TuffBricks,
            PolishedTuff,
            Calcite,
            Basalt,
            GildedBlackstone,
            NetherQuartzOre,
            NetherBrickWall,
            Planks,
            Log,
            IronBlock,
            Anvil,
            IronChain,
            OakHangingSign,
            Glass,
            Dirt,
            PackedMud,
            MudBricks,
            Grass,
            Leaves,
            Sand,
            Gravel,
            Wool,
            Snow,
            CopperBlock,
            Water,
        ] {
            for variant in [0, 1, 2, 3, u32::MAX] {
                let mut energy = [0.; 4];
                for (i, hit) in [Step, Tap, Place, Break].into_iter().enumerate() {
                    let full = render(hit, block, 1., variant);
                    assert!(full[..24].iter().any(|x| x.abs() > 0.0005));
                    assert_eq!((full[0], full[full.len() - 1]), (0., 0.));
                    let ceiling = if hit == Step { 0.08 } else { 0.45 };
                    assert!(
                        full.iter().all(|x| x.is_finite() && x.abs() < ceiling),
                        "{block:?} {variant} {i}"
                    );
                    assert!(
                        render(hit, block, 0.5, variant)
                            .iter()
                            .zip(&full)
                            .all(|(a, b)| *a == 0.5 * b)
                    );
                    assert!(
                        sounds.insert(full[..96].iter().map(|s| s.to_bits()).collect::<Vec<_>>()),
                        "{block:?} {variant} {i}"
                    );
                    energy[i] = full.iter().map(|x| x * x).sum::<f32>();
                }
                assert!(
                    energy[0] < energy[3] * 0.22
                        && energy[1] < energy[3] * 0.35
                        && energy[2] < energy[3]
                );
            }
        }
    }

    #[test]
    fn ocean_contacts_follow_the_plant_instead_of_the_water_cell() {
        for &block in Block::ALL.iter().filter(|b| b.is_aquatic_plant()) {
            let expected = match block.launch_id() {
                4278 => Surface::Grass,
                4281 => Surface::Pickle,
                _ => Surface::WetGrass,
            };
            assert!(Surface::of(block) == expected);
        }
        for hit in [Impact::Place, Impact::Break] {
            let [wet, dry] =
                [Block::WetSeaPickle4, Block::SeaPickle].map(|b| render(hit, b, 1., 4));
            assert_eq!(wet, dry);
            assert_ne!(wet, render(hit, Block::Seagrass, 1., 4));
            assert!(wet.iter().all(|v| v.is_finite() && v.abs() < 1.));
            assert!(wet.iter().any(|v| v.abs() > 0.01));
        }
    }

    #[test]
    fn pale_contacts_use_grass_clay_resin_and_a_distinct_hollow_heart() {
        use Block::*;
        for &b in Block::ALL {
            let expected = match b.launch_id() {
                4305 | 4306 => Surface::Grass,
                4307 => Surface::Heart,
                4308 => Surface::Resin,
                249 if b.is_eyeblossom() => Surface::of(FlowerPot),
                _ => continue,
            };
            assert!(Surface::of(b) == expected, "{b:?}");
        }
        for hit in [Impact::Step, Impact::Tap, Impact::Place, Impact::Break] {
            let sound = |block| render(hit, block, 1., 0);
            let heart = sound(CreakingHeart);
            assert!(heart != sound(PaleOakLog) && heart != sound(Stone));
            assert!(heart.iter().all(|v| v.is_finite()) && heart.iter().any(|v| v.abs() > 0.01));
            assert_eq!(sound(OpenEyeblossom), sound(ClosedEyeblossom));
            assert_eq!(sound(ResinClump), sound(WetResinClump63));
        }
    }
}

#[test]
fn relic_contacts_keep_alloy_and_cage_profiles_across_all_phases() {
    for hit in [Impact::Step, Impact::Tap, Impact::Place, Impact::Break] {
        let play = |b| render(hit, b, 1., 17);
        let core = play(Block::HeavyCore);
        let cage = play(Block::Spawner);
        assert!(core != cage && core != play(Block::Stone));
        for &block in Block::ALL {
            match block.launch_id() {
                4317 => assert!(play(block) == core),
                4318 | 4319 => assert!(play(block) == cage),
                _ => {}
            }
        }
    }
}

#[test]
fn scaffold_canes_keep_the_same_hollow_knock_for_every_support_and_water_state() {
    for hit in [Impact::Step, Impact::Tap, Impact::Place, Impact::Break] {
        let play = |b| render(hit, b, 1., 3);
        let sound = play(Block::Scaffolding);
        assert!(sound != play(Block::BambooPlanks) && sound != play(Block::Stone));
        assert!(sound.iter().all(|s| s.abs() < 1.));
        assert!(sound.iter().any(|s| s.abs() > 0.01));
        for &b in Block::ALL.iter().filter(|b| b.scaffolding().is_some()) {
            assert!(play(b) == sound, "{b:?}");
        }
    }
}
