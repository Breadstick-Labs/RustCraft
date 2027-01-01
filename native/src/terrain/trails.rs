use super::*;
use rustcraft_voxel::{Block::*, World};

#[test]
fn packed_trail_mesh_meets_each_step_at_the_column_seam() {
    for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        let mut world = World::new(19);
        let (x, z) = (if dx < 0 { 0 } else { 15 }, if dz < 0 { 0 } else { 15 });
        let y = 115;
        let pos = ChunkPos::at(x, z);
        world.set(x, y - 1, z, Stone);
        world.set(x + dx, y, z + dz, Stone);
        for block in [
            Rail,
            PoweredRail,
            ActiveRail,
            DetectorRail,
            ActiveDetectorRail,
            RedstoneWire,
            LitWire,
        ] {
            world.set(x, y, z, block);
            for joined in [true, false, true] {
                world.set(x + dx, y + 1, z + dz, if joined { block } else { Air });
                let (mesh, _) = mesh_column(
                    pos,
                    world.loaded(pos).unwrap(),
                    neighbors(pos).map(|p| world.loaded(p)),
                );
                let mut min = 2.0_f32;
                let mut max = -1.0_f32;
                for vertex in mesh.iter().filter(|v| v.material & 511 == 509) {
                    let [u, h, v] = vertex.position();
                    let height = h - y as f32;
                    min = min.min(height);
                    max = max.max(height);
                    if block.launch_id() != 55 {
                        let along = (u - x as f32 - 0.5) * dx as f32
                            + (v - z as f32 - 0.5) * dz as f32
                            + 0.5;
                        let grade = if joined { along } else { 0. };
                        assert!(
                            (-0.003..0.12).contains(&(height - grade)),
                            "{block:?} [{dx},{dz}] {height} vs {grade}"
                        );
                    }
                }
                // The first tie is inset. The steel reaches the low edge
                // 0.057 blocks above the floor and runs up one full block.
                if block.launch_id() != 55 && joined {
                    assert!((min - 0.057).abs() < 0.003, "{block:?} [{dx},{dz}] {min}");
                    assert!((max - 1.107).abs() < 0.003, "{block:?} [{dx},{dz}] {max}");
                } else {
                    assert!(min.abs() < 0.02, "{block:?} [{dx},{dz}] {min}");
                    assert_eq!(max >= 1., joined, "{block:?} [{dx},{dz}] {max}");
                }
            }
        }
    }
}

#[test]
fn exposed_dust_has_a_matching_underside_without_extra_faces_on_stone() {
    for wire in [RedstoneWire, LitWire] {
        let mesh = |support| {
            let mut vertices = Vec::new();
            crate::machine_art::device(&mut vertices, [0.; 3], wire, |p| {
                if p == [0, -1, 0] { support } else { Air }
            });
            vertices
        };
        let solid = mesh(Stone);
        assert!(!solid.is_empty());
        for support in [Air, Glass] {
            let exposed = mesh(support);
            assert_eq!(exposed.len(), solid.len() * 2, "{wire:?} on {support:?}");
            for (top, pair) in solid
                .as_chunks::<6>()
                .0
                .iter()
                .zip(exposed.as_chunks::<12>().0)
            {
                for (i, j) in [0, 5, 2, 0, 2, 1].into_iter().enumerate() {
                    assert_eq!(pair[i].pos, top[i].pos);
                    assert_eq!(pair[i + 6].pos, top[j].pos);
                    assert_eq!(pair[i + 6].color, top[j].color);
                }
            }
        }
    }
}

#[test]
fn dust_edges_follow_flat_links_in_all_sixteen_layouts() {
    let dirs = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];
    let atlas = crate::textures::original();
    let top = 55 * 3 + 1;
    for mask in 0_u8..16 {
        for (wire, other) in [(RedstoneWire, LitWire), (LitWire, RedstoneWire)] {
            let mut mesh = Vec::new();
            crate::machine_art::device(&mut mesh, [0.; 3], wire, |p| {
                if p[1] == -1 {
                    Stone
                } else if dirs
                    .iter()
                    .position(|&d| d == p)
                    .is_some_and(|i| mask & (1 << i) != 0)
                {
                    other
                } else {
                    Air
                }
            });
            assert!(!mesh.is_empty());
            assert!(mesh.iter().all(|v| v.pos[1] > 0. && v.pos[1] <= 1. / 64.));
            // A shared edge is fine. Two faces over the same grain would
            // compete for depth at grazing angles.
            let mut covered = [[false; 16]; 16];
            for face in mesh.as_chunks::<6>().0 {
                let [x0, _, z0] = face[0].pos.map(|n| (n * 16.) as u32);
                let [x1, _, z1] = face[2].pos.map(|n| (n * 16.) as u32);
                assert!(x1 > x0 && z1 > z0);
                for z in z0..z1 {
                    for x in x0..x1 {
                        assert!(!std::mem::replace(
                            &mut covered[z as usize][x as usize],
                            true
                        ));
                    }
                }
            }
            if mask == 0 {
                for (z, row) in covered.iter().enumerate() {
                    for (x, &occupied) in row.iter().enumerate() {
                        let alpha =
                            atlas[(top % 16 * 16 + x as u32, top / 16 * 16 + z as u32)].0[3];
                        assert_eq!(occupied, alpha == 255);
                    }
                }
            }
            for (i, [dx, _, dz]) in dirs.into_iter().enumerate() {
                let extent = mesh
                    .iter()
                    .map(|v| (v.pos[0] - 0.5) * dx as f32 + (v.pos[2] - 0.5) * dz as f32)
                    .fold(0.0_f32, f32::max);
                let expected = if mask & (1 << i) != 0 {
                    0.5
                } else if mask == 0 || mask == (1 << (i ^ 1)) {
                    5. / 16.
                } else {
                    2. / 16.
                };
                assert_eq!(extent, expected, "mask {mask:04b}, direction {i}");
            }
        }
    }
}

#[test]
fn dust_never_branches_toward_unconnected_hardware() {
    for (block, linked) in [
        (Lever, true),
        (OnLever, true),
        (RedstoneBlock, true),
        (RedstoneLamp, false),
        (LitRedstoneLamp, false),
        (RedstoneWallTorchNorth, true),
        (UnlitRedstoneWallTorchEast, true),
        (RedstoneTorch, true),
        (UnlitRedstoneTorch, true),
        (StonePlate, true),
        (WoodPlate, true),
        (StoneButton, true),
        (DownButton, true),
        (DetectorRail, true),
        (ActiveDetectorRail, true),
        (PoweredRail, false),
        (Rail, false),
        (Stone, false),
        (Piston, false),
        (Repeater, false),
        (PoweredRepeater, false),
        (RepeaterEast, true),
        (PoweredRepeaterEast, true),
        (RepeaterWest, true),
        (PoweredRepeaterWest, true),
        (RepeaterNorth, false),
        (PoweredRepeaterNorth, false),
        (RepeaterSouth, false),
        (PoweredRepeaterSouth, false),
        (Comparator, false),
        (PoweredComparatorEast, true),
        (SubtractComparatorWest, true),
        (DaylightDetector, true),
        (InvertedDaylightDetector15, true),
        (ObserverWest, false),
        (ObserverUp, false),
        (ObserverEast, true),
        (PoweredObserverEast, true),
        (Target, true),
        (Target15, true),
    ]
    .into_iter()
    .chain(
        Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 70 | 72 | 77 | 178 | 179 | 206..=208))
            .map(|&b| (b, true)),
    ) {
        let mut mesh = Vec::new();
        crate::machine_art::device(&mut mesh, [0.; 3], RedstoneWire, |p| match p {
            [0, 0, 1] | [0, 0, -1] => RedstoneWire,
            [1, 0, 0] => block,
            _ => Air,
        });
        assert_eq!(mesh.iter().any(|v| v.pos[0] == 1.), linked, "{block:?}");
        assert!(mesh.iter().all(|v| v.pos[0] > 0.));
    }
}

#[test]
fn upper_and_lower_dust_share_only_the_two_lip_corners() {
    for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        let mut world = World::new(19);
        let (x, z) = (if dx < 0 { 0 } else { 15 }, if dz < 0 { 0 } else { 15 });
        let y = 115;
        let axis = if dx == 0 { 2 } else { 0 };
        let seam = if dx + dz > 0 { 16. } else { 0. };
        for (base, riser, level, cap, joined) in [
            (Stone, Stone, 1, Air, true),
            (Stone, Glass, 1, Air, true),
            (Stone, Glowstone, 1, Glass, true),
            (Stone, SoulSand, 1, Air, true),
            (Stone, Slab, 1, Air, false),
            (Stone, Stone, 1, Stone, false),
            (SoulSand, Stone, 0, Air, true),
            (SoulSand, SoulSand, 0, Air, true),
        ] {
            world.set(x, y - 1, z, base);
            world.set(x, y, z, RedstoneWire);
            world.set(x, y + 1, z, cap);
            world.set(x + dx, y + 1, z + dz, Air);
            world.set(x + dx, y + level - 1, z + dz, riser);
            world.set(x + dx, y + level, z + dz, LitWire);
            for pos in [ChunkPos::at(x, z), ChunkPos::at(x + dx, z + dz)] {
                let (mesh, _) = mesh_column(
                    pos,
                    world.loaded(pos).unwrap(),
                    neighbors(pos).map(|n| world.loaded(n)),
                );
                let edge: std::collections::BTreeSet<_> = mesh
                    .iter()
                    .filter(|v| v.material & 511 == 509)
                    .map(|v| v.position())
                    .filter(|v| v[axis] == seam)
                    .map(|v| {
                        (
                            ((v[1] - y as f32) * 256.) as i32,
                            ((v[2 - axis] - 15.) * 16.) as i32,
                        )
                    })
                    .collect();
                if joined {
                    let h = level * 256 + 2 - if riser == SoulSand { 32 } else { 0 };
                    assert_eq!(
                        edge,
                        [(h, 7), (h, 9)].into(),
                        "[{dx},{dz}] {base:?}/{riser:?} at {pos:?}"
                    );
                } else {
                    assert!(edge.is_empty(), "{cap:?}, {riser:?}, {edge:?}");
                }
            }
        }
    }
}

#[test]
fn dust_toggles_change_the_palette_without_changing_the_surface() {
    let mut w = World::new(19);
    let mut circuit = rustcraft_voxel::machines::Machines::default();
    for x in 14..=16 {
        w.set(x, 114, 8, Stone);
        w.set(x, 115, 8, if x == 14 { Lever } else { RedstoneWire });
        circuit.edit(&mut w, [x, 115, 8], [1., 0., 0.], [0, -1, 0]);
    }
    let mut off = Vec::new();
    for tick in 0..3 {
        if tick > 0 {
            assert!(circuit.interact(&mut w, [14, 115, 8], tick));
        }
        circuit.tick(&mut w, tick);
        let b = w.get(16, 115, 8);
        assert_eq!(circuit.signal([16, 115, 8]), if tick == 1 { 14 } else { 0 });
        let mut mesh = Vec::new();
        crate::machine_art::device(&mut mesh, [16., 115., 8.], b, |[x, y, z]| {
            w.get(16 + x, 115 + y, 8 + z)
        });
        if tick == 0 {
            off = mesh;
            continue;
        }
        assert_eq!(mesh.len(), off.len());
        // The darkest live grain still reads hotter than an idle crystal.
        let brightest_idle = off.iter().map(|v| v.color[0]).fold(0.0_f32, f32::max);
        for (now, prior) in mesh.iter().zip(&off) {
            assert_eq!(now.pos, prior.pos);
            if tick == 1 {
                assert!(now.color[0] > brightest_idle);
            } else {
                assert_eq!(now.color, prior.color);
            }
        }
    }
}

#[test]
fn activator_tracks_transmit_skylight_and_still_allow_bouncing() {
    let mut world = World::new(19);
    world.set(8, 111, 8, SlimeBlock);
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 211) {
        let expected = if b.is_waterlogged() { Water } else { Rail };
        assert_eq!(
            rustcraft_voxel::lighting::opacity(b),
            rustcraft_voxel::lighting::opacity(expected),
            "{b:?}"
        );
        assert!(
            rustcraft_voxel::player::slime_surface(&mut world, [8.5, 112.05, 8.5], Some(b)),
            "{b:?}"
        );
    }
}

#[test]
fn waterlogged_activators_retain_geometry_and_visible_power() {
    let mut world = World::new(19);
    let pos = ChunkPos::at(8, 8);
    world.set(8, 111, 8, Stone);
    let mut sample = |b: Block| {
        world.set(8, 112, 8, b);
        let (mesh, _) = mesh_column(
            pos,
            world.loaded(pos).unwrap(),
            neighbors(pos).map(|p| world.loaded(p)),
        );
        assert_eq!(
            mesh.iter()
                .any(|v| v.translucent() && v.position()[1] >= 112.),
            b.is_waterlogged(),
            "{b:?}"
        );
        let fixtures = mesh
            .iter()
            .filter(|v| v.material & 511 == 509 && v.position()[1] >= 112.)
            .map(|v| {
                (
                    v.position(),
                    [v.color_light[0], v.color_light[1], v.color_light[2]],
                )
            })
            .collect::<Vec<_>>();
        assert!(!fixtures.is_empty(), "{b:?}");
        fixtures
    };
    for &b in Block::ALL
        .iter()
        .filter(|b| b.launch_id() == 211 && !b.is_waterlogged() && !b.activator_powered())
    {
        let on = Block::activator(b.activator_along_x(), b.activator_rise(), true, false);
        let dry = sample(b);
        let powered = sample(on);
        assert_ne!(dry, powered, "{b:?}");
        assert_eq!(dry, sample(b.with_waterlogged(true)), "{b:?}");
        assert_eq!(powered, sample(on.with_waterlogged(true)), "{on:?}");
    }
}

#[test]
fn stored_rail_mesh_needs_no_neighbor_chunk() {
    for &block in &rustcraft_voxel::Block::ALL
        [RailNorthSouth as usize..=WetActiveDetectorRailUpNorth as usize]
    {
        let mut vertices = Vec::new();
        crate::machine_art::device(&mut vertices, [0.; 3], block, |p| {
            panic!("{block:?} queried {p:?}")
        });
        assert!(!vertices.is_empty());
        let path = rustcraft_voxel::vehicles::RailPath::model([0; 3], block, |_| unreachable!());
        for v in vertices {
            let [x, y, z] = v.pos;
            assert!(
                (0.0..0.13).contains(&(y - path.height(x, z))),
                "{block:?} at {:?}",
                v.pos
            );
        }
    }
}
