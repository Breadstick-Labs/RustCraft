//! A body's volume and a camera's interpolated surface are distinct queries.
use glam::Vec3;
use rustcraft_voxel::{
    Block::{self, *},
    ChunkPos, Column, Generator, World,
    player::{Player, body_contact},
    water::{corners, height},
};

fn space() -> World {
    let mut w = World::with_generator(7, Generator::Trials);
    for x in -1..=0 {
        for z in -1..=0 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    w
}

#[test]
fn a_body_over_a_liquid_touches_only_below_the_local_amount() {
    let mut w = space();
    // At an exposed tip the rendered slope can be well below the
    // underlying amount. Sample an upright player and a cow-sized body.
    for (radius, size) in [(0.29, 1.8), (0.45, 1.4)] {
        for (b, below, above) in [
            (Lava, 0.887, 0.890),
            (LavaFlow2, 0.665, 0.668),
            (LavaFlow6, 0.220, 0.223),
            (LavaFlow7, 0.110, 0.112),
            (FallingLava, 0.887, 0.890),
            (Water, 0.887, 0.890),
            (WaterFlow7, 0.110, 0.112),
            (FallingWater, 0.887, 0.890),
            (Air, 0.0, 0.001),
            (Stone, 0.0, 0.001),
        ] {
            w.set(-1, -29, 0, b);
            for (y, touches) in [(below, true), (above, false)] {
                let sample = body_contact([-0.5, -29. + y, 0.5], radius, size, |q| {
                    w.loaded_block(q).unwrap()
                });
                assert_eq!(sample.lava, touches && b.is_lava(), "{b:?} {y}");
                assert_eq!(sample.water, touches && b.is_water(), "{b:?} {y}");
            }
        }
    }
}

#[test]
fn water_quenches_and_lava_burns_at_the_last_fraction_of_a_block() {
    // Java 26.4 distinguishes direct contact and immersion for movement.
    for y in [-29, 10, 17, 24, 110] {
        for level in 0..=8 {
            let amount = if level == 8 { 8 } else { 8 - level };
            let top = y as f32 + f32::from(amount) / 9.;
            for (feet, touches) in [
                (top - 0.0005, true),
                (top.next_down(), true),
                (top, false),
                (top.next_up(), false),
            ] {
                let touch = |block| {
                    body_contact([0.5, feet, 0.5], 0.29, 1.8, |[_, h, _]| {
                        if h == y { block } else { Air }
                    })
                };
                assert_eq!(touch(Block::water(level)).water, touches, "{level} {feet}");
                assert_eq!(touch(Block::lava(level)).lava, touches, "{level} {feet}");
            }
        }
    }
}

#[test]
fn a_fall_only_reaches_the_roof_with_matching_fluid_above() {
    // Java 26.4 reports 8/9 even for a free level-8 fall. A wet bottom
    // slab above water raises the contact plane despite its sealed face.
    // Use a shallow probe so the box cannot touch the upper block.
    let mut w = space();
    for (fall, cover, full) in [
        (FallingWater, Air, false),
        (FallingWater, Slab, false),
        (FallingWater, WetSlab, true),
        (FallingWater, WaterFlow7, true),
        (FallingWater, FallingWater, true),
        (FallingLava, Air, false),
        (FallingLava, Lava, true),
        (FallingLava, FallingLava, true),
    ] {
        w.set(-1, -29, 0, fall);
        w.set(-1, -28, 0, cover);
        let at = [-0.5, -28.1, 0.5];
        let hit = body_contact(at, 0.125, 0.05, |p| w.loaded_block(p).unwrap());
        assert_eq!(hit.water, full && fall.is_water(), "{fall:?} {cover:?}");
        assert_eq!(hit.lava, full && fall.is_lava(), "{fall:?} {cover:?}");
        // Visual columns meet continuously at the block edge.
        assert_eq!(w.loaded_medium(at), fall);
    }
}

#[test]
fn the_eye_and_sight_ray_use_the_same_two_triangles_at_both_sides_of_zero() {
    let mut w = space();
    let mut player = Player::new(7);
    for b in [
        Lava,
        LavaFlow2,
        LavaFlow6,
        LavaFlow7,
        FallingLava,
        WaterFlow7,
    ] {
        let lead = if b.is_lava() { LavaFlow2 } else { WaterFlow2 };
        w.set(-1, -29, 0, lead);
        w.set(0, -29, 0, b);
        let [a, d] = [-1, 0].map(|x| corners([x, -29, 0], |p| w.loaded_block(p).unwrap()));
        assert_eq!([a[3], a[2]], [d[0], d[1]]);
        for (x, z) in [(0.25, 0.75), (0.5, 0.5), (0.75, 0.25)] {
            let surface = -29. + height(d, x, z);
            assert_eq!(w.loaded_medium([x, surface - 0.001, z]), b);
            assert_eq!(w.medium([x, surface + 0.001, z]), Air);
            player.relocate([x, -28., z]);
            let (hit, distance) = player.sight(&mut w, -Vec3::Y, 5.).unwrap();
            assert_eq!(hit.to_array(), [0, -29, 0]);
            assert!(
                (player.eye().y - distance - surface).abs() < 0.0001,
                "{b:?} {x}"
            );
        }
    }
}

#[test]
fn only_matching_neighbors_raise_a_liquid_surface() {
    for (b, other, fall) in [
        (Block::LavaFlow6, Water, FallingLava),
        (WaterFlow6, Lava, FallingWater),
    ] {
        let sample = |side, above| {
            corners([0, 0, 0], |p| match p {
                [0, 0, 0] => b,
                [0, 1, 0] => above,
                [1, 0, 0] => side,
                _ => Stone,
            })
        };
        let low = sample(Stone, Air);
        assert_eq!(low, [57. / 256.; 4]);
        assert_eq!(sample(other, other), low);
        assert_eq!(sample(Stone, fall), [1.; 4]);
        assert_eq!(sample(fall, Air), [low[0], low[1], 1., 1.]);
    }
}
