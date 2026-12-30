//! Contact timbre and the relative gain and tuning of each plant family.
//! The ordinary step and tap levels already include their category gain.
use super::{Impact, Surface};
use rustcraft_voxel::GardenSound::{self, *};

pub(in crate::audio) fn voice(kind: GardenSound) -> (f32, f32, f32, f32, f32) {
    match kind {
        Gravel => Surface::Gravel.voice(),
        Grass => Surface::Grass.voice(),
        RootedDirt => (170., 0.27, 0.024, 0.24, 1.57),
        Moss => (117., 0.08, 0.014, 0.15, 1.43),
        MossCarpet => (142., 0.11, 0.012, 0.22, 1.35),
        Azalea => (252., 0.30, 0.026, 0.34, 1.49),
        FloweringAzalea => (308., 0.24, 0.021, 0.38, 1.45),
        AzaleaLeaves => (355., 0.08, 0.012, 0.50, 1.50),
        HangingRoots => (222., 0.34, 0.028, 0.33, 1.29),
        SporeBlossom => (491., 0.23, 0.035, 0.23, 1.21),
        LeafLitter => (415., 0.14, 0.014, 0.63, 1.76),
        CaveVines => (369., 0.29, 0.027, 0.48, 1.23),
        SmallDripleaf => (334., 0.21, 0.024, 0.35, 1.33),
        BigDripleaf => (190., 0.32, 0.032, 0.30, 1.38),
    }
}

pub(super) fn tuning(kind: GardenSound, hit: Impact, variant: u32) -> (f32, f32) {
    match hit {
        Impact::Step => match kind {
            MossCarpet => (0.9, 1.1),
            SmallDripleaf => (0.9, 1.2),
            AzaleaLeaves => (0.85, 1.),
            _ => (1., 1.),
        },
        Impact::Tap => match kind {
            MossCarpet => (0.9, 0.55),
            SmallDripleaf => (0.8, 0.6),
            AzaleaLeaves => (0.8, 0.5),
            _ => (1., 0.5),
        },
        Impact::Break | Impact::Place => match kind {
            Azalea | FloweringAzalea => (1., 1.),
            AzaleaLeaves => (0.85, if variant & 1 == 0 { 0.8 } else { 0.736 }),
            Moss if hit == Impact::Break && variant.is_multiple_of(5) => (0.95, 0.8),
            Moss => (0.93, 0.8),
            MossCarpet => (0.9, 0.88),
            SmallDripleaf => (0.9, 0.96),
            _ => (1., 0.8),
        },
        Impact::Strip | Impact::Till => (1., 1.),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::materials::render;
    use rustcraft_voxel::Block;

    #[test]
    fn every_garden_pose_uses_its_material_voice() {
        let mut count = 0;
        let mut voices = Vec::new();
        for &block in Block::ALL {
            let Some(material) = block.garden() else {
                continue;
            };
            assert!(Surface::of(block) == Surface::Garden(material.sound));
            assert!(Surface::of(block) == Surface::of(material.base));
            count += 1;
            if block == material.base && !voices.contains(&material.sound) {
                voices.push(material.sound);
                for hit in [Impact::Step, Impact::Tap, Impact::Break, Impact::Place] {
                    let a = render(hit, block, 1., 54);
                    let b = render(hit, block, 0.5, 54);
                    assert_eq!(a.len(), b.len());
                    assert!(a.iter().zip(b).all(|(&x, y)| x.is_finite() && x * 0.5 == y));
                    assert!(a.iter().any(|x| x.abs() > 0.002));
                    assert_eq!(a.last(), Some(&0.));
                    assert_ne!(a, render(hit, block, 1., 55));
                }
            }
        }
        // All 15 nonempty pale moss fringe masks share the same material voice.
        assert_eq!((count, voices.len()), (165, 14));
        assert_eq!(tuning(Moss, Impact::Break, 5), (0.95, 0.8));
        assert_eq!(tuning(Moss, Impact::Place, 5), (0.93, 0.8));
        assert_eq!(tuning(AzaleaLeaves, Impact::Step, 1), (0.85, 1.));
        assert_eq!(tuning(SmallDripleaf, Impact::Tap, 1), (0.8, 0.6));
        assert_eq!(tuning(MossCarpet, Impact::Place, 1), (0.9, 0.88));
    }
}
