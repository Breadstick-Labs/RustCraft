use super::*;
use crate::{
    environment::{Lightning, Weather},
    life::Life,
};
use rustcraft_voxel::climate::Biome;

#[test]
fn rods_use_the_signed_world_height_of_the_edit() {
    let mut w = World::with_generator(72, rustcraft_voxel::Generator::Tall);
    for y in -13..w.max_y() {
        w.set(-17, y, -1, Block::Air);
    }
    for y in [-13, 319] {
        let p = [-17, y, -1];
        w.set(-17, y, -1, Block::LightningRod);
        assert_eq!(divert(&w, p), Some(p));
    }
    assert_eq!(divert(&w, [-17, -13, -1]), None);
}

#[test]
fn radius_is_spherical_ties_are_stable_and_ceiling_checks_every_block() {
    for x in [-144, -129, -16, 0, 15, 128] {
        let mut w = World::new(72);
        // Leave eight blocks for the cover test above an open sky column.
        let y = w.max_y() - 10;
        let z = -17;
        let origin = [x, y, z];
        for side in [-1, 1] {
            for (r, extra, expected) in [
                (127, 0, true),
                (128, 0, true),
                (129, 0, false),
                (128, 1, false),
            ] {
                let p = [x + side * r, y + extra, z];
                w.set(p[0], p[1], z, Block::WaxedOxidizedLightningRod);
                let count = w.loaded_count();
                assert_eq!(divert(&w, origin), expected.then_some(p));
                assert_eq!(count, w.loaded_count());
                w.set(p[0], p[1], z, Block::Air);
            }
        }
        let left = [x - 16, y, z];
        let right = [x + 16, y, z];
        for q in [right, left] {
            w.set(q[0], y, z, Block::LightningRod);
        }
        assert_eq!(divert(&w, origin), Some(left));
        for cover in [Block::Glass, Block::Water, Block::Torch, Block::Stone] {
            w.set(left[0], y + 8, z, cover);
            assert_eq!(divert(&w, origin), Some(right));
        }
        w.set(left[0], y + 8, z, Block::Air);
        let border = ChunkPos::at(left[0], z);
        w.unload(border);
        assert_eq!(divert(&w, origin), Some(right));
        assert!(w.loaded(border).is_none());
        w.set(x, y + 1, z, Block::LightningRod);
        assert_eq!(divert(&w, origin), Some([x, y + 1, z]));
    }
}

#[test]
fn natural_storm_strikes_a_rod_instead_of_the_ground_and_preserves_a_wax_seal() {
    let mut w = World::new(7);
    let seed = w.seed();
    let x = (0..256)
        .find(|&x| {
            !matches!(
                w.surface(x, 0).biome,
                Biome::Desert | Biome::SandstoneBluffs | Biome::Savanna
            )
        })
        .unwrap();
    let t = (1..20_000)
        .find(|t| mix(seed ^ *t).is_multiple_of(960))
        .unwrap();
    let roll = mix(seed ^ t);
    let observer = [
        (x - ((roll >> 24) % 65) as i32 + 32) as f32 + 0.5,
        121.,
        (32 - ((roll >> 40) % 65) as i32) as f32 + 0.5,
    ];
    let p = [x - 19, 120, -17];
    for (before, after) in [
        (Block::OxidizedLightningRod, Block::LightningRod),
        (
            Block::WaxedOxidizedLightningRod,
            Block::WaxedOxidizedLightningRod,
        ),
    ] {
        let mut life = Life::default();
        life.time = t - 1;
        life.environment.weather = Weather::Thunder;
        life.environment.until = t + 600;
        for y in 121..HEIGHT as i32 {
            w.set(p[0], y, p[2], Block::Air);
            w.set(x, y, 0, Block::Air);
        }
        w.set(x, 120, 0, Block::WeatheredCopper);
        w.set(p[0], 119, p[2], Block::Stone);
        w.set(p[0], 120, p[2], before);
        life.tick(&mut w, &[observer]);
        assert_eq!(
            life.environment.lightning,
            Some(Lightning {
                at: [p[0], 121, p[2]],
                tick: t
            })
        );
        assert_eq!(w.get(x, 120, 0), Block::WeatheredCopper);
        assert_eq!(w.get(x, 121, 0), Block::Air);
        assert_eq!(w.get(p[0], 119, p[2]), Block::Stone);
        assert_eq!(w.get(p[0], 120, p[2]), after.rod_power(true));
        assert_eq!(life.machines.signal(p), 15);
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        for elapsed in 1..=8 {
            life.tick(&mut w, &[observer]);
            assert_eq!(life.machines.signal(p), if elapsed < 8 { 15 } else { 0 });
            assert_eq!(w.get(p[0], 120, p[2]), after.rod_power(elapsed < 8));
        }
    }
}

#[test]
fn redirected_damage_extends_two_below_and_ten_above_the_base() {
    let mut w = World::new(78);
    w.set(15, 104, -16, Block::LightningRod);
    let hit = Lightning {
        at: [15, 105, -16],
        tick: 1,
    };
    for (offset, expected) in [
        (-2.001, false),
        (-2., true),
        (0., true),
        (9.999, true),
        (10., false),
    ] {
        assert_eq!(hit.hits(&mut w, [15.5, 104. + offset, -15.5]), expected);
    }
    for axis in [0, 2] {
        for sign in [-1., 1.] {
            let mut point = [15.5, 105., -15.5];
            point[axis] += sign * 3.;
            assert!(!hit.hits(&mut w, point));
            point[axis] -= sign * 0.001;
            assert!(hit.hits(&mut w, point));
        }
    }
}

#[test]
fn sparks_require_air_and_a_fire_base_or_adjacent_fuel() {
    let mut w = World::new(42);
    let mut storm = Environment::default();
    let p = [2, 116, 5];
    w.set(2, 116, 5, Block::LightningRod);
    w.set(2, 115, 5, Block::Log);
    let air = [2, 117, 5];
    assert!(!catches(&w, air));
    w.set(3, 117, 5, Block::Log);
    assert!(catches(&w, air));
    w.set(2, 117, 5, Block::Water);
    assert!(!catches(&w, air));
    w.set(2, 117, 5, Block::Air);
    w.set(1, 116, 5, Block::Stone);
    assert!(catches(&w, [1, 117, 5]));
    w.set(1, 116, 4, Block::SoulSand);
    w.set(1, 116, 6, Block::Slab);
    assert!(!catches(&w, [1, 117, 6]));
    for t in 0..120 {
        storm.spark_rod(&mut w, t, p);
    }
    assert_eq!(w.get(2, 115, 5), Block::Log);
    assert_eq!(w.get(2, 116, 5), Block::LightningRod);
    assert_eq!(w.get(2, 117, 5), Block::Fire);
    assert_eq!(w.get(1, 117, 5), Block::Fire);
    assert_eq!(w.get(1, 117, 4), Block::SoulFire);
    assert_eq!(w.get(1, 117, 6), Block::Air);
    assert_eq!(w.get(3, 117, 5), Block::Log);
    assert_eq!(w.get(4, 117, 5), Block::Air);
}
