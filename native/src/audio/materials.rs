//! Original contact sounds. A soft, short low knock carries the weight.
//! The surface adds a damped resonance and a handful of filtered grains.
//! Breaks scatter those grains across the tail. Taps never play the fracture.
use rustcraft_voxel::Block;
use std::f32::consts::TAU;

const RATE: f32 = 24_000.;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Impact {
    Step,
    Tap,
    Till,
    Place,
    Break,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Surface {
    Stone,
    Deepslate,
    NetherBrick,
    Wood,
    Bark,
    Metal,
    Glass,
    Dirt,
    Grass,
    Leaves,
    Sand,
    Gravel,
    Cloth,
    Snow,
    Water,
}

impl Surface {
    fn of(block: Block) -> Self {
        // The original slab IDs also cover stone, brick and sandstone.
        if matches!(block.launch_id(), 138 | 141)
            || block.slab().is_some_and(|s| s.lower == Block::WoodenSlab)
        {
            return Self::Wood;
        }
        // Shared IDs can carry both ordinary and fired Nether masonry.
        let material = block
            .wall_source()
            .or_else(|| block.stair().map(|s| s.source()))
            .or_else(|| block.slab().map(|s| s.source))
            .unwrap_or(block);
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
            | 115 => Self::Grass,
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
            | 107 => Self::Wood,
            8..=11 => Self::Water,
            12 | 252 => Self::Sand,
            13 => Self::Gravel,
            17 => Self::Bark,
            18 | 106 | 111 => Self::Leaves,
            19 | 26 | 30 | 35 | 46 | 92 | 147 | 148 | 171 => Self::Cloth,
            20 | 79 | 89 | 102 | 160 | 253 => Self::Glass,
            27 | 28 | 41 | 42 | 52 | 57 | 66 | 71 | 101 | 117 | 118 | 144 => Self::Metal,
            143 => Self::Deepslate,
            78 | 80 => Self::Snow,
            _ => Self::Stone,
        }
    }

    // Pitch (Hz), resonance level and decay (s), grain filter and level.
    fn voice(self) -> (f32, f32, f32, f32, f32) {
        match self {
            Self::NetherBrick => (469., 0.49, 0.034, 0.40, 0.86),
            Self::Deepslate => (227., 0.39, 0.026, 0.25, 1.12),
            Self::Stone => (343., 0.35, 0.019, 0.31, 1.00),
            Self::Wood => (261., 0.55, 0.038, 0.23, 0.86),
            Self::Bark => (194., 0.57, 0.034, 0.29, 1.12),
            Self::Metal => (557., 0.34, 0.060, 0.37, 0.80),
            Self::Glass => (808., 0.27, 0.055, 0.42, 0.63),
            Self::Dirt => (129., 0.21, 0.019, 0.21, 1.58),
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
    let surface = Surface::of(block);
    let (pitch, ring, decay, color, grit) = surface.voice();
    let gain = if surface == Surface::NetherBrick && matches!(hit, Impact::Place | Impact::Break) {
        gain * 0.8
    } else {
        gain
    };
    let mut rng = Noise(variant.wrapping_mul(0x9e37_79b9));
    // Gain, body pitch, damping, texture spread, contacts, total length in ms.
    let (level, weight, duration, spread, count, ms) = match hit {
        Impact::Step => (0.061, 97., 0.031, 0.066, 4, 220),
        Impact::Tap => (0.086, 158., 0.018, 0.017, 3, 140),
        // Drag the hoe through the soil after the initial impact.
        Impact::Till => (0.155, 131., 0.027, 0.136, 9, 270),
        Impact::Place => (0.156, 112., 0.033, 0.033, 4, 220),
        Impact::Break => (0.194, 118., 0.038, 0.110, 8, 350),
    };
    let step = hit == Impact::Step;
    let fracture = hit == Impact::Break;
    let wet = surface == Surface::Water;
    let shards = fracture && surface == Surface::Glass;
    let speed = 1. + 0.091 * rng.next();
    let pitch = pitch * speed * if step { 0.77 } else { 1. };
    let weight = weight * (1. + 0.09 * rng.next());
    let mut out = vec![0.; RATE as usize * ms / 1000];
    let decay = decay * if step || hit == Impact::Tap { 0.72 } else { 1. };
    let ring = ring * if step { 0.55 } else { 1. };
    let mass = if matches!(
        surface,
        Surface::Leaves | Surface::Sand | Surface::Snow | Surface::Water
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
        let note = TAU * pitch * t;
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
        let clink = if wet
            || shards
            || (fracture && matches!(surface, Surface::Gravel | Surface::Wood | Surface::Bark))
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
    let volume = level * (1. + 0.075 * rng.next()) * gain;
    let len = out.len();
    for (i, s) in out.iter_mut().enumerate() {
        // A short release also protects against cuts through a ringing tail.
        *s *= volume * ((len - 1 - i) as f32 / 240.).min(1.);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surfaces_follow_variants_and_shared_slab_ids() {
        use Surface::*;
        for (block, family) in [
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
            (Block::EmeraldBlock, Metal),
            (Block::Slab, Stone),
            (Block::DoubleSlab, Stone),
            (Block::Bed, Cloth),
            (Block::GlassPane, Glass),
            (Block::FlowingWater, Water),
            (Block::SnowLayer, Snow),
            (Block::OpenWoodDoor, Wood),
            (Block::OpenIronDoor, Metal),
        ] {
            assert!(Surface::of(block) == family, "{block:?}");
        }
        for &block in Block::ALL {
            if block.slab().is_some_and(|s| s.lower == Block::WoodenSlab) {
                assert!(Surface::of(block) == Wood, "{block:?}");
            } else if let Some(parent) = block
                .wall_source()
                .or_else(|| block.slab().map(|s| s.source))
                .or_else(|| block.stair().map(|s| s.source()))
            {
                assert!(Surface::of(block) == Surface::of(parent), "{block:?}");
            } else {
                let base = Block::from_launch_id(block.launch_id()).unwrap();
                assert!(Surface::of(block) == Surface::of(base), "{block:?}");
            }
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
    fn contacts_are_immediate_varied_and_quieter_before_fracture() {
        use Block::*;
        use Impact::*;
        let mut sounds = std::collections::HashSet::new();
        for block in [
            Stone,
            DeepslateEmeraldOre,
            NetherBrickWall,
            Planks,
            Log,
            IronBlock,
            Glass,
            Dirt,
            Grass,
            Leaves,
            Sand,
            Gravel,
            Wool,
            Snow,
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
                        sounds.insert(full[..96].iter().map(|s| s.to_bits()).collect::<Vec<_>>())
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
}
