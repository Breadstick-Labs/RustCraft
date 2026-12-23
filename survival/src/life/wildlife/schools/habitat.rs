use super::*;
use rustcraft_voxel::climate::Habitat;
impl Life {
    pub(in crate::life::wildlife) fn water_column(
        w: &mut World,
        [x, y, z]: Cell,
        kind: Creature,
    ) -> bool {
        ((50..=63).contains(&y)
            || kind == Creature::TropicalFish && w.habitat(x, y, z) == Habitat::LushCaves)
            && terrain::breathable_water(w.get(x, y + 1, z))
            && [y, y - 1].into_iter().all(|h| {
                let b = w.get(x, h, z);
                terrain::breathable_water(b) || b.is_waterlogged()
            })
    }
}
#[test]
fn reef_zone_retains_every_signed_school_boundary_across_generators() {
    use crate::environment::mix;
    use rustcraft_voxel::climate::Biome;
    use rustcraft_voxel::{Generator, climate::ocean_zone};
    let points = [
        i32::MIN,
        -193,
        -192,
        -191,
        -98,
        -97,
        -96,
        -95,
        -1,
        0,
        1,
        95,
        96,
        97,
        191,
        192,
        i32::MAX,
    ];
    for seed in [0, 17, 79, u64::MAX] {
        for x in points {
            for z in points {
                let zone = mix(seed
                    ^ (x.div_euclid(96) as u64).rotate_left(32)
                    ^ u64::from(z.div_euclid(96) as u32))
                    % 4;
                assert_eq!(
                    u64::from(ocean_zone(seed, x.into(), z.into())),
                    zone,
                    "{x} {z}"
                );
            }
        }
    }
    let old = World::with_generator(79, Generator::LushCaves);
    let fresh = World::with_generator(79, Generator::Reefs);
    assert_eq!(old.surface(152, 8).biome, Biome::Ocean);
    assert_eq!(fresh.surface(152, 8).biome, Biome::WarmOcean);
}
