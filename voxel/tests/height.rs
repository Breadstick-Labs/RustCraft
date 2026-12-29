use rustcraft_voxel::{
    Block, ChunkPos, Column, Generator, WIDTH, World,
    lighting::ColumnLight,
    structures::{Kind, preview, sites_in},
};

#[test]
fn walking_in_deep_rooms_only_resets_below_the_world() {
    use rustcraft_voxel::player::Player;
    for g in [Generator::Tall, Generator::TallWilderness, Generator::Cages] {
        let mut world = World::with_generator(77, g);
        let y = world.min_y() + 14;
        for z in -3..=3 {
            for x in 13..=19 {
                world.set(x, y - 1, z, Block::Stone);
                for h in y..=y + 2 {
                    world.set(x, h, z, Block::Air);
                }
            }
        }
        let mut player = Player::in_world(&world);
        let spawn = player.feet;
        player.relocate([15.9, y as f32, 0.5]);
        for _ in 0..8 {
            player.step(&mut world, glam::Vec2::X, false, 0.05);
        }
        assert_eq!(player.feet[1], y as f32);
        assert!(player.feet[0] > 16.);
        player.relocate([15.9, (world.min_y() - 21) as f32, 0.5]);
        player.step(&mut world, glam::Vec2::ZERO, false, 0.05);
        assert_eq!(player.feet, spawn);
    }
}

#[test]
fn players_can_walk_up_to_a_generated_breeze_below_zero() {
    let cage = Block::TrialBreezeSpawner;
    for (generator, expected) in [
        (Generator::Tall, cage),
        (Generator::CopperVeins, cage.trial_pose(false, 1)),
        (Generator::Trials, cage.trial_pose(false, 1)),
    ] {
        let mut world = World::with_generator(3905553, generator);
        let mut player = rustcraft_voxel::player::Player::in_world(&world);
        player.relocate([104.5, -36., 197.5]);
        player.yaw = std::f32::consts::PI;
        for _ in 0..5 {
            player.step(&mut world, glam::Vec2::Y, false, 0.05);
        }
        assert_eq!(player.feet[1], -36.);
        assert!((198.5..199.).contains(&player.feet[2]));
        assert!(
            world
                .spawners_near(player.feet)
                .any(|p| p == ([104, -36, 200], expected))
        );
    }
}

#[test]
fn old_worlds_and_new_dimensions_retain_their_own_bounds() {
    for id in 1..=55 {
        let g = Generator::from_version(id).unwrap();
        let (bottom, top) = match id {
            37 | 38 | 41 | 42 | 46..=49 | 54 | 55 => (-64, 320),
            39 | 40 | 43..=45 | 50..=53 => (0, 256),
            _ => (0, 128),
        };
        assert_eq!((g.min_y(), g.max_y()), (bottom, top));
        assert_eq!(g as u16, id);
        let mut w = World::with_generator(73, g);
        assert!(!w.set(-1, bottom - 1, 16, Block::Torch));
        assert!(!w.set(-1, top, 16, Block::Torch));
        assert_eq!(w.loaded_count(), 0);
        let pos = ChunkPos::at(-1, 16);
        let mut rows = vec![bottom, top - 1];
        if bottom < 0 {
            rows.extend([-1, 0, 127, 128, 191, 192, 255, 256]);
        }
        for (i, &y) in rows.iter().enumerate() {
            let block = if i % 2 == 0 {
                Block::SpiderSpawner
            } else {
                Block::SporeBlossom
            };
            assert!(w.set(-1, y, 16, block));
            assert_eq!(w.edited_block([-1, y, 16]), Some(block));
        }
        let edits = w.column_edits(pos).collect::<Vec<_>>();
        let mut replica = World::with_generator(73, g);
        assert!(!replica.apply_edits(
            pos,
            &[
                (0, Block::Air),
                ((g.height() * WIDTH * WIDTH) as u32, Block::Torch)
            ]
        ));
        assert_eq!(replica.edited_positions().count(), 0);
        assert!(replica.apply_edits(pos, &edits));
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        assert_eq!(&bytes[8..10], if id < 37 { &[2, 0] } else { &[3, 0] });
        assert_eq!(bytes.len(), 60 + rows.len() * if id < 37 { 12 } else { 14 });
        let mut saved = World::from_bytes(&bytes).unwrap();
        for world in [&mut w, &mut saved, &mut replica] {
            world.unload(pos);
            assert_eq!(world.generator(), g);
            for (i, &y) in rows.iter().enumerate() {
                let p = [-1, y, 16];
                let block = if i % 2 == 0 {
                    Block::SpiderSpawner
                } else {
                    Block::SporeBlossom
                };
                assert_eq!(world.get(-1, y, 16), block, "{g:?} y={y}");
                assert_eq!(world.loaded_block(p), Some(block));
                let feet = p.map(|v| v as f32);
                if i % 2 == 0 {
                    assert!(world.spawners_near(feet).any(|e| e == (p, block)));
                } else {
                    assert!(world.blossoms_near(feet).any(|q| q == p));
                }
            }
        }
    }
}

#[test]
fn undoing_a_sky_build_restores_implicit_light_but_keeps_the_edit() {
    let mut owner = World::with_generator(79, Generator::Fields);
    let mut guest = World::with_generator(79, Generator::Fields);
    let pos = ChunkPos::at(15, -1);
    let top = [15, owner.max_y() - 1, -1];
    let before = owner.column(pos).clone();
    let lights = |c: &Column| ColumnLight::build(c, [None; 8]).center_solved();
    let sky = lights(&before);
    guest.column(pos);
    for block in [Block::Dirt, Block::Air] {
        assert!(owner.set(15, top[1], -1, block));
        assert!(guest.apply_edits(pos, &owner.column_edits(pos).collect::<Vec<_>>()));
        for world in [&owner, &guest] {
            assert_eq!(world.loaded_cell(top), Some(block));
            assert_eq!(world.edited_block(top), Some(block));
            let current = world.loaded(pos).unwrap();
            if block == Block::Dirt {
                assert!(current.occupied_height() > before.occupied_height());
                assert!(lights(current).len() > sky.len());
            } else {
                assert_eq!(current.occupied_height(), before.occupied_height());
                assert!(lights(current) == sky);
            }
        }
    }
    assert!(owner.loaded(pos).unwrap().shares_terrain(&before));
    for world in [&mut owner, &mut guest] {
        world.unload(pos);
        assert!(lights(world.column(pos)) == sky);
        assert_eq!(world.edited_block(top), Some(Block::Air));
    }
}

#[test]
fn light_crosses_signed_seams_and_implicit_sky_has_no_discontinuity() {
    let mut w = World::new(1);
    let p = ChunkPos::at(-1, -1);
    let east = ChunkPos::at(0, -1);
    for pos in [p, east] {
        w.install(pos, Column::empty());
    }
    for y in [-64, -1, 0, 128, 255, 319] {
        assert!(w.set(0, y, -1, Block::Glowstone));
        let mut ring = [None; 8];
        ring[1] = w.loaded(east);
        let field = ColumnLight::build(w.loaded(p).unwrap(), ring);
        let dense = field.center();
        let solved = field.center_solved();
        assert_eq!(dense.len(), 98304);
        if y < 128 {
            assert!(solved.len() < dense.len());
        }
        assert_eq!(field.sample([15, y, 15]) & 15, 14);
        assert_eq!(field.sample([15, -65, 15]), 0);
        assert_eq!(field.sample([15, 320, 15]), 0xf0);
        for row in -64..320 {
            let i = (row + 64) as usize * 256 + 255;
            assert_eq!(dense[i], field.sample([15, row, 15]));
            assert_eq!(dense[i], solved.get(i).copied().unwrap_or(0xf0));
        }
    }
}

#[test]
fn terrain_uses_the_extra_depth_and_high_country() {
    let mut w = World::new(3905553);
    let mut peak = (0, 0, 0);
    for x in (-1024..1024).step_by(16) {
        for z in (-1024..1024).step_by(16) {
            peak = peak.max((w.surface(x, z).height, x, z));
        }
    }
    let (h, x, z) = peak;
    println!("highest sampled surface {peak:?}");
    assert!(h > 127 && h < 320);
    assert_ne!(w.get(x, h, z), Block::Air);
    let mut deep_room = false;
    let mut caves = 0;
    for cx in -18..=18 {
        for cz in -18..=18 {
            let pos = ChunkPos { x: cx, z: cz };
            if !deep_room {
                for s in sites_in(w.generator(), w.seed(), pos) {
                    let [x, y, z] = s.origin;
                    let y = y + 1;
                    if s.kind == Kind::MonsterRoom && y < 0 {
                        assert!((-58..0).contains(&y));
                        assert!(w.get(x, y, z).configured_spawner());
                        // A placement may end with no chests. Find one
                        // that did place loot and check every container.
                        let mut chests = 0;
                        for u in x - 3..=x + 3 {
                            for v in z - 3..=z + 3 {
                                if w.get(u, y, v).is_chest() {
                                    chests += 1;
                                    assert_eq!(
                                        w.chest_source([u, y, v]),
                                        Some(rustcraft_voxel::ChestSource::Dungeon)
                                    );
                                    assert_eq!(w.get(u, y + 1, v), Block::Air);
                                }
                            }
                        }
                        assert!(chests <= 2);
                        deep_room |= chests > 0;
                    }
                }
            }
            if cx.abs() <= 1 && cz.abs() <= 1 {
                let column = w.column(pos);
                for x in 0..16 {
                    for z in 0..16 {
                        assert_eq!(column.get_signed(x, -64, z), Block::Bedrock);
                        assert_ne!(column.get_signed(x, 0, z), Block::Bedrock);
                        for y in -55..-4 {
                            caves += usize::from(column.get_signed(x, y, z) == Block::Air);
                        }
                    }
                }
            }
        }
    }
    assert!(deep_room && caves > 0);
    assert!((-40..=-20).contains(&preview(Kind::TrialChambers).origin[1]));
    assert_eq!(preview(Kind::AncientCity).origin[1], -27);
}
