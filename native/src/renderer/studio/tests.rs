pub(super) mod apiary;
mod channel;
mod chests;
mod elixirs;
mod forge;
mod hearth;
mod hoppers;
mod lush;
mod meals;
mod pottery;
mod reef;
mod stills;
mod weaving;
use super::*;

#[test]
fn explorer_straps_wings_on_in_both_gear_modes() {
    for armor_set in [false, true] {
        let peer = explorer(
            Stack::one(842),
            Controls {
                armor_set,
                ..Controls::default()
            },
        );
        assert_eq!(peer.armor, [0, 842, 0, 0]);
        assert_eq!(peer.held, None);
    }
}

#[test]
fn window_icons_are_distinct_transparent_marks() {
    let game = crate::preview::app_icon();
    let studio = studio_icon();
    assert_ne!(game.rgba, studio.rgba);
    for icon in [game, studio] {
        assert_eq!((icon.width, icon.height), (192, 192));
        let side = icon.width as usize;
        for i in [0, side - 1, side * (side - 1), side * side - 1] {
            assert_eq!(icon.rgba[i * 4 + 3], 0);
        }
        let alpha = icon.rgba.as_chunks::<4>().0.iter().map(|p| p[3]);
        // The resized editor glyph has antialiased edges and near-opaque fills.
        assert!(alpha.clone().filter(|&a| a == 0).count() > side * side / 3);
        assert!(alpha.filter(|&a| a >= 250).count() > side * side / 2);
    }
}

#[test]
fn orchard_portraits_and_pumpkin_follow_the_real_equipment_slots() {
    use crate::textures::orchard;
    for id in 657..=661 {
        let [u, v] = item_art::sprite_origin(Stack::one(id));
        assert_eq!((v / 16) * 16 + u / 16, 968 + u32::from(id - 657));
        let tile = orchard::icon(id).unwrap();
        for x in 0..16 {
            for y in 0..16 {
                assert_eq!(
                    item_art::sprite_sheet()[(u + x, v + y)],
                    orchard::portrait(tile, x, y)
                );
            }
        }
    }
    let mut peer = explorer(Stack::one(4256), Controls::default());
    assert_eq!(peer.armor, [4256, 0, 0, 0]);
    for (yaw, pitch, sneak) in [(0., 0., false), (1.24, 0.35, true)] {
        peer.yaw = yaw;
        peer.pitch = pitch;
        peer.sneak = sneak;
        let mut mesh = vec![];
        crate::avatars::append_peer(&mut mesh, &peer, 0, 0.5);
        let face = mesh
            .iter()
            .filter(|v| terrain::tile_index(v.tile) == orchard::FIRST + 15)
            .collect::<Vec<_>>();
        assert_eq!(face.len(), 6);
        let neck = Vec3::from(peer.feet) + Vec3::Y * (if sneak { 22. } else { 24. }) * (1.8 / 32.);
        let rotation = Quat::from_rotation_y(-yaw) * Quat::from_rotation_x(pitch);
        for v in face {
            let local = rotation.inverse() * (Vec3::from(v.pos) - neck);
            assert!((local.z + 5. * 1.8 / 32.).abs() < 0.0001);
        }
    }
}

#[test]
fn every_equipped_piece_keeps_its_material_as_the_explorer_moves() {
    for id in (298..=317).chain([588]).chain(668..=671).chain(725..=728) {
        let mut peer = explorer(Stack::one(id), Controls::default());
        if id >= 725 {
            assert_eq!(peer.armor[usize::from(id - 725)], id);
        } else if id >= 668 {
            assert_eq!(peer.armor[usize::from(id - 668)], id);
        } else if id == 588 {
            assert_eq!(peer.armor, [588, 0, 0, 0]);
        } else {
            assert_eq!(peer.armor[usize::from((id - 298) % 4)], id);
        }
        let draw = |peer: &Peer, stride| {
            let mut mesh = vec![];
            crate::avatars::append_peer(&mut mesh, peer, 0, stride);
            mesh.into_iter()
                .filter(|v| v.tile & 511 == 480)
                .map(|v| v.color)
                .collect::<Vec<_>>()
        };
        let uv = draw(&peer, 0.);
        assert!(!uv.is_empty());
        for &[x, y, _] in &uv {
            let tile = (x as u32 / 16) + (y as u32 / 16) * 16;
            assert_eq!(Some(tile), item_art::armor_tile(id));
            assert_eq!(item_art::sprite_sheet()[(x as u32, y as u32)][3], 255);
        }
        peer.yaw = 2.1;
        peer.pitch = 0.42;
        peer.sneak = true;
        assert_eq!(draw(&peer, 0.5), uv);
    }
}

#[test]
fn meal_preview_uses_both_live_poses_and_returns_to_rest() {
    let rest = Controls::default();
    let active = Controls {
        meal: Some(0.5),
        ..rest
    };
    let mut seen = Vec::new();
    let mut strengths = Vec::new();
    let mut original_drinks = 0;
    let mut thrown = [0; 2];
    for entry in catalog::items() {
        let stack = entry.stack;
        let tick = explorer(stack, active).gesture.meal_tick;
        if stack.id == 373 {
            assert_eq!(tick.is_some(), stack.meta & 0x4000 == 0);
            if tick.is_some() && !stack.elixir_item() {
                original_drinks += 1;
            }
        }
        if rustcraft_survival::alchemy::throwable(stack) {
            assert!(tick.is_none(), "{}", entry.key);
            thrown[usize::from(stack.id == rustcraft_survival::alchemy::LINGERING)] += 1;
        }
        if !consumable_stack(stack) {
            assert!(tick.is_none());
            continue;
        }
        assert_eq!(tick, Some((MEAL_TICKS / 2) as u8));
        if stack.id == 677 {
            strengths.push(stack.meta);
        }
        seen.push(stack.id);
        let draw = |controls: Controls| {
            let mut vertices = Vec::new();
            controls.hand(stack, 9. / 16.).vertices(&mut vertices);
            vertices.into_iter().map(|v| v.pos).collect::<Vec<_>>()
        };
        let resting = draw(rest);
        assert_ne!(resting, draw(active), "{}", entry.key);
        for t in [0., 1.] {
            let endpoints = draw(Controls {
                meal: Some(t),
                ..rest
            });
            assert_eq!(resting.len(), endpoints.len());
            assert!(
                resting
                    .iter()
                    .zip(endpoints)
                    .all(|(&a, b)| Vec3::from(a).distance(Vec3::from(b)) < 0.001)
            );
        }
    }
    assert!(seen.contains(&260) && seen.contains(&335));
    assert_eq!(original_drinks, 34);
    assert_eq!(thrown, [63, 49]);
    assert_eq!(seen.iter().filter(|&&id| id == 373).count(), 55);
    assert!(seen.contains(&584) && seen.contains(&585));
    assert!(seen.contains(&199));
    assert!(seen.contains(&620));
    assert!(seen.contains(&656));
    for id in [
        411, 412, 413, 423, 424, 650, 657, 659, 660, 661, 677, 682, 685, 686, 701, 720,
    ] {
        assert!(seen.contains(&id));
    }
    // The plain stew and the ten distinct flower effects appear once each.
    assert_eq!(seen.iter().filter(|&&id| id == 682).count(), 11);
    strengths.sort_unstable();
    assert_eq!(strengths, [0, 1, 2, 3, 4]);
    assert_eq!(seen.len(), 111);
}

#[test]
fn preview_options_reject_unsupported_cameras_and_actions() {
    let key = OsString::from("260:0");
    let parse = |camera: &str, action: &str| Preview::parse(&key, &[camera.into(), action.into()]);
    assert_eq!(parse("9:16", "meal").unwrap().ratio, 2);
    assert_eq!(parse("explorer", "meal").unwrap().view, View::Explorer);
    assert!(parse("explorer", "set").unwrap().armor_set);
    assert!(parse("16:9", "set").is_err());
    assert!(parse("portrait", "meal").is_err());
    assert!(parse("9:16", "unknown").is_err());
    assert!(parse("underside", "meal").is_err());
    assert!(parse("corner", "meal").is_err());
    let at =
        |args: &[&str]| Preview::parse(&key, &args.iter().map(OsString::from).collect::<Vec<_>>());
    let sip = at(&["9:16", "meal", "at", "#312"]).unwrap();
    assert_eq!(sip.pin, Some(Block::CauldronOne));
    assert!(sip.meal && sip.ratio == 2);
    for args in [
        ["explorer", "at", "#1"],
        ["16:9", "at", "#0"],
        ["16:9", "at", "1:0"],
        ["16:9", "at", "#65535"],
    ] {
        assert!(at(&args).is_err());
    }
    for pattern in Neighbors::patterns() {
        let options = [pattern.name().into()];
        assert_eq!(Preview::parse(&key, &options).unwrap().neighbors, pattern);
    }
    assert!(
        Preview::parse(&key, &["underside".into()])
            .unwrap()
            .underside
    );
}

#[test]
fn matching_armor_sets_fill_all_slots_without_altering_the_selected_stack() {
    let controls = Controls {
        armor_set: true,
        ..Default::default()
    };
    for first in (298..=314).step_by(4).chain([668, 725]) {
        for id in first..first + 4 {
            let peer = explorer(Stack::one(id), controls);
            assert_eq!(peer.armor, [first, first + 1, first + 2, first + 3]);
            assert_eq!(peer.held, None);
        }
    }
    let ordinary = explorer(Stack::one(1), controls);
    assert_eq!(ordinary.armor, [0; 4]);
    assert_eq!(ordinary.held, Some(Stack::one(1)));
}

#[test]
fn repeated_surfaces_use_nine_cells_and_leave_the_grip_centered() {
    for pattern in [Neighbors::Wall, Neighbors::Floor] {
        assert!(pattern.supports(Block::Bricks));
        for block in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4327 | 4328))
        {
            assert!(pattern.supports(*block));
        }
        assert!(pattern.supports(Block::Glass));
        for non_cube in [
            Block::Air,
            Block::Water,
            Block::Fence,
            Block::Rose,
            Block::Bed,
            Block::Slab,
            Block::DragonEgg,
        ] {
            assert!(!pattern.supports(non_cube));
        }
        let mut cells = std::collections::BTreeSet::from([[0, 0, 0]]);
        cells.extend(pattern.offsets().iter().copied());
        assert_eq!(cells.len(), 9);
        for x in -1..=1 {
            for t in -1..=1 {
                let at = if pattern == Neighbors::Wall {
                    [x, t + 1, 0]
                } else {
                    [x, 0, t]
                };
                assert!(cells.contains(&at));
            }
        }
        let grip = Controls {
            grip: true,
            neighbors: pattern,
            ..Default::default()
        };
        assert_eq!(
            camera(View::Model, Some(Block::Bricks), 1., grip),
            camera(View::Model, None, 1., Controls::default())
        );
    }
}

#[test]
fn connection_previews_fit_the_default_camera_and_keep_other_views_unchanged() {
    for &b in Block::ALL {
        for pattern in Neighbors::patterns() {
            if !pattern.supports(b) {
                continue;
            }
            let controls = Controls {
                neighbors: pattern,
                ..Default::default()
            };
            for aspect in [4. / 3., 9. / 16.] {
                for view in [View::Drop, View::Hand, View::Explorer] {
                    assert_eq!(
                        camera(view, Some(b), aspect, controls),
                        camera(view, Some(b), aspect, Controls::default())
                    );
                }
                let (_, view) = camera(View::Model, Some(b), aspect, controls);
                let companion = pattern.companion(b).map(|(p, _)| p);
                for &[x, y, z] in pattern.offsets().iter().chain(&companion) {
                    for dx in [-0.5, 0.5] {
                        for dz in [-0.5, 0.5] {
                            let corner = FEET + Vec3::new(x as f32 + dx, y as f32, z as f32 + dz);
                            for h in [
                                0.,
                                if matches!(b.launch_id(), 27 | 28 | 66) {
                                    0.15
                                } else {
                                    1.
                                },
                            ] {
                                let p = view.project_point3(corner + Vec3::Y * h);
                                assert!(
                                    p.truncate().abs().max_element() < 1.,
                                    "{pattern:?} {b:?} {aspect} {p:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn underside_camera_clears_the_grass_and_only_moves_the_placed_model() {
    let normal = Controls::default();
    let under = Controls {
        underside: true,
        ..normal
    };
    for &block in Block::ALL {
        for aspect in [9. / 16., 1., 16. / 9.] {
            let (eye, matrix) = camera(View::Model, Some(block), aspect, under);
            assert!(matrix.inverse().is_finite());
            assert!(
                eye.y > Y as f32 && eye.y < under.stage_y() as f32,
                "{block:?}"
            );
            for view in [View::Drop, View::Hand, View::Explorer] {
                assert_eq!(
                    camera(view, Some(block), aspect, under),
                    camera(view, Some(block), aspect, normal)
                );
            }
        }
    }
}

#[test]
fn lookup_reaches_every_state_through_one_stack() {
    let entries = catalog::items();
    for &block in &Block::ALL[1..] {
        let query = format!("#{}", block.state_id());
        let mut matches = entries.iter().filter(|entry| entry.matches(&query));
        if block.is_air() || block == Block::EndGateway {
            assert!(matches.next().is_none());
            assert_eq!(catalog::state_query(&query), Some(block));
            continue;
        }
        if block.is_legacy_millwater() {
            assert!(matches.next().is_none());
            assert!(catalog::state_query(&query).is_none());
            continue;
        }
        let found = matches
            .next()
            .unwrap_or_else(|| panic!("No entry for {block:?}"));
        if block.is_inscription_addition()
            && let Some(sign) = block.sign()
        {
            // An installed wall board returns to its portable sign.
            let base = found.block.unwrap().sign().unwrap();
            assert_eq!(
                (found.stack.id, found.stack.meta),
                (sign.item(), u64::from(sign.kind))
            );
            assert_eq!((base.item(), base.kind), (sign.item(), sign.kind));
            assert!(!base.mount.side());
        } else if block.frosted_age().is_some() {
            assert_eq!(found.block, Some(Block::Ice));
        } else if matches!(block.launch_id(), 4229 | 4233) {
            let parent = if block.is_fire() {
                Block::Fire
            } else {
                Block::Water
            };
            assert_eq!(found.block, Some(parent), "{block:?}");
        } else if matches!(block.launch_id(), 4273 | 4274) {
            let (seed, straight) = if block.launch_id() == 4273 {
                (362, Block::MelonStem)
            } else {
                (361, Block::PumpkinStem)
            };
            assert_eq!(found.stack, Stack::one(seed));
            assert_eq!(found.block, Some(straight));
        } else if block.launch_id() == 75 && block.support().is_some() {
            assert_eq!(found.stack, Stack::one(76));
            assert_eq!(found.block, Some(Block::RedstoneTorch));
        } else if matches!(block.launch_id(), 4280 | 4283) {
            assert_eq!(found.stack.id, block.launch_id() - 1);
            assert_eq!(found.block, Block::from_launch_id(found.stack.id));
        } else {
            assert_eq!(
                found
                    .block
                    .unwrap_or_else(|| panic!("No model for {block:?} at {}", found.key))
                    .launch_id(),
                block.launch_id(),
                "{block:?}"
            );
        }
        assert!(matches.next().is_none());
        assert_eq!(catalog::state_query(&query), Some(block));
    }
    assert!(entries.iter().all(|e| !e.matches("#65535")));
}

#[test]
fn every_grip_has_geometry_and_fits_through_a_turn() {
    let mut model = Vec::new();
    for entry in catalog::items() {
        for (yaw, pitch) in [
            (0., 0.),
            (std::f32::consts::FRAC_PI_2, 0.7),
            (std::f32::consts::PI, -0.45),
        ] {
            model.clear();
            let controls = Controls {
                yaw,
                pitch,
                ..Default::default()
            };
            let aspect = 4. / 3.;
            centered_model(&mut model, entry.stack, aspect, controls);
            assert!(
                !model.is_empty() && model.len().is_multiple_of(3),
                "{}",
                entry.key
            );
            for v in &model {
                let p = Vec3::from(v.pos);
                assert!(p.is_finite() && -p.z > 3., "{} {:?}", entry.key, p);
                let uv = p.truncate() * Vec2::new(1.6 / aspect, 1.6) / -p.z;
                assert!(uv.abs().max_element() < 0.99, "{} {:?}", entry.key, uv);
            }
        }
    }
}

#[test]
fn both_basin_views_see_the_lowest_water_through_the_opening() {
    let basin = Block::CauldronOne;
    let bounds = rustcraft_voxel::shape::cauldron_water(basin).unwrap();
    let center = FEET + Vec3::Y * (f32::from(bounds.max[1]) / 16.);
    for yaw in [0., std::f32::consts::PI] {
        let controls = Controls {
            yaw,
            ..Default::default()
        };
        let (eye, _) = camera(View::Model, Some(basin), 144. / 128., controls);
        let rim = center.lerp(eye, (FEET.y + 1. - center.y) / (eye.y - center.y)) - FEET;
        for axis in [0, 2] {
            let pos = 8. + rim[axis] * 16.;
            assert!(pos > f32::from(bounds.min[axis]) && pos < f32::from(bounds.max[axis]));
        }
        for level in 0..=3 {
            assert_eq!(
                eye,
                camera(
                    View::Model,
                    Some(Block::powder_cauldron(level)),
                    144. / 128.,
                    controls
                )
                .0
            );
            assert_eq!(
                eye,
                camera(
                    View::Model,
                    Some(Block::cauldron(level)),
                    144. / 128.,
                    controls
                )
                .0
            );
        }
    }
}

#[test]
fn camera_and_projection_remain_invertible_at_orbit_limits() {
    for &b in Block::ALL {
        for view in VIEWS {
            for (pitch, zoom) in [(-0.45, -0.65), (1.2, 0.85)] {
                let (eye, projection) = camera(
                    view,
                    Some(b),
                    16. / 9.,
                    Controls {
                        pitch,
                        zoom,
                        ..Default::default()
                    },
                );
                assert!(
                    eye.is_finite() && projection.inverse().is_finite(),
                    "{view:?} {b:?}"
                );
            }
        }
    }
}

#[test]
fn stair_views_show_the_expected_join_without_rotating_the_subject() {
    let mut count = 0;
    for &b in Block::ALL {
        let Some(stair) = b.stair() else {
            continue;
        };
        assert!(!Neighbors::RowX.supports(b));
        for (i, turn) in Neighbors::TURNS.into_iter().enumerate() {
            let (offset, other) = turn.companion(b).unwrap();
            let layout = rustcraft_voxel::shape::horizontal([0; 3], |p| {
                if p == offset { other } else { Block::Air }
            });
            assert_eq!(
                stair.quadrants(layout).count_ones(),
                if i < 2 { 3 } else { 1 }
            );
            let step = other.stair().unwrap();
            assert_eq!(step.upper, stair.upper);
            assert_eq!(step.wet, stair.wet);
            assert_eq!(
                step.facing,
                (stair.facing + if i % 2 == 0 { 3 } else { 1 }) % 4
            );
            assert!(turn.supports(b));
            assert!(!turn.supports(Block::Stone));
            count += 1;
        }
    }
    assert_eq!(count, 103 * 16 * 4);
}

#[test]
fn hanging_specimens_have_their_natural_ceiling() {
    for wet in [false, true] {
        for age in 0..=4 {
            assert_eq!(
                hanging_anchor(Block::sprout(age, wet)),
                Some(Block::MangroveLeaves)
            );
        }
    }
    for age in (0..=25).map(Some).chain([None]) {
        assert_eq!(
            hanging_anchor(Block::vine_segment(-1, age)),
            Some(Block::NetherWartBlock)
        );
        assert_eq!(hanging_anchor(Block::vine_segment(1, age)), None);
    }
    assert_eq!(hanging_anchor(Block::MangrovePropagule), None);
    assert_eq!(hanging_anchor(Block::WetMangrovePropagule), None);
    for &b in Block::ALL.iter().filter(|b| b.is_sign()) {
        use rustcraft_voxel::signs::Mount;
        let board = b.sign().unwrap();
        assert_eq!(
            hanging_anchor(b),
            match board.mount {
                Mount::Parallel => Some(rustcraft_voxel::wood::ALL[usize::from(board.kind)].planks),
                Mount::Converging => Some(Block::IronChain),
                _ => None,
            }
        );
    }
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn a_hanging_sign_takes_light_from_the_board_instead_of_the_beam() -> anyhow::Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let p = [8, Y, 8];
    let sign = Block::from_item(600, 0).unwrap();
    stage.world.set(8, Y, 8, sign);
    stage.world.set(8, Y + 1, 8, hanging_anchor(sign).unwrap());
    mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
    let columns = &stage.gpu.columns;
    let center = FEET + Vec3::Y * 0.5;
    let beam = (center + Vec3::Y).to_array();
    let light = columns.sample(center.to_array()).unwrap();
    assert!(light > 0);
    assert_eq!(columns.sample(beam), Some(0));

    let mut life = Life::default();
    life.furnishings
        .signs
        .insert(p, ["Dock", "", "", ""].map(String::from));
    let mut vertices = Vec::new();
    crate::field_art::mesh(
        &mut vertices,
        &life.furnishings,
        &stage.world,
        (center + Vec3::Z * 2.).to_array(),
        6000,
        |v, at| {
            columns.illuminate(v, at);
            assert_eq!(columns.light_at(at), Some(light));
        },
    );
    assert!(!vertices.is_empty());
    for v in vertices {
        assert_eq!((v.tile >> 9) & 255, u32::from(light));
    }
    Ok(())
}

#[test]
fn every_shelf_opens_toward_the_preview_camera() {
    let mut covered = 0;
    for &block in Block::ALL.iter().filter(|b| b.is_wood_shelf()) {
        let front = [-Vec3::Z, Vec3::X, Vec3::Z, -Vec3::X][usize::from(block.storage_turn())];
        let controls = Controls {
            pin: Some(block),
            ..Controls::default()
        };
        for view in [View::Model, View::Hand] {
            let (eye, _) = camera(view, Some(block), 4. / 3., controls);
            assert!((eye - FEET).dot(front) > 0.75, "{block:?} {view:?}");
        }
        covered += 1;
    }
    assert_eq!(covered, 13 * 4 * 5 * 2);
}

#[test]
fn ancient_catalog_distinguishes_crop_age_pair_and_portable_input() {
    let rows = catalog::items();
    let states = catalog::states(&rows);
    let mut count = 0;
    for state in states
        .iter()
        .filter(|s| matches!(s.block.launch_id(), 4367..=4371))
    {
        let b = state.block;
        count += 1;
        let input = match b.launch_id() {
            4367 => 684,
            4368 => 687,
            4371 => 688,
            id => id,
        };
        assert_eq!(rows[state.item.unwrap()].stack, Stack::one(input));
        assert_eq!(state.tiles.procedural, Some("textures::ancient"));
        assert_eq!(
            state.tiles.terrain,
            Some([textures::ancient::source(b.launch_id()); 3])
        );
        if let Some(age) = b.crop_age() {
            assert!(state.caption.contains(&format!("Age {age}")));
        }
        if let Some(upper) = b.meadow_half() {
            assert!(
                state
                    .caption
                    .contains(if upper { "Upper" } else { "Lower" })
            );
        }
    }
    assert_eq!(count, 16);
}

#[test]
fn power_camera_views_stay_on_the_free_side_of_wall_torches() {
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 75 | 76) && b.support().is_some())
    {
        let wall = Vec3::from(b.support().unwrap().map(|v| v as f32));
        let controls = Controls {
            pin: Some(b),
            ..Default::default()
        };
        for view in [View::Hand, View::Model] {
            let (eye, _) = camera(view, Some(b), 4. / 3., controls);
            assert!((eye - FEET).dot(wall) < 0.);
        }
    }
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn passage_gateway_and_charged_lids_animate_and_loop() -> anyhow::Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let scene = export::Readback::new(&state, [320, 240]);
    for look in Look::ALL {
        stage.gpu.apply_art(&state.queue, &Art::builtin(look));
        for (block, step, period) in [
            (Block::EndGateway, 8, 128),
            (Block::RespawnAnchor, 4, 20),
            (Block::RespawnAnchor1, 4, 20),
            (Block::RespawnAnchor2, 4, 20),
            (Block::RespawnAnchor3, 4, 20),
            (Block::RespawnAnchor4, 4, 20),
        ] {
            let controls = Controls {
                state: Some(block),
                ..Default::default()
            };
            let mut render = |tick| {
                scene.scene(&state, |target| {
                    stage.render(target, None, View::Model, Controls { tick, ..controls })
                })
            };
            let first = render(0)?;
            // Allow rounding in the interpolated frame clock across GPU backends.
            let changed = |frame: &image::RgbaImage| {
                first
                    .as_raw()
                    .iter()
                    .zip(frame.as_raw())
                    .filter(|(a, b)| a.abs_diff(**b) > 2)
                    .count()
            };
            let next = changed(&render(step)?);
            if block == Block::RespawnAnchor {
                assert_eq!(next, 0, "{look:?} empty lid moved");
            } else {
                assert!(next > 100, "{look:?} {block:?} stayed still");
            }
            assert_eq!(changed(&render(period)?), 0, "{look:?} {block:?} loop");
            if block == Block::EndGateway {
                // Identical preview lighting. After one reset the field has
                // moved seven frames. After sixteen both cycles line up.
                assert!(changed(&render(3000)?) > 100, "{look:?} preview reset");
                assert_eq!(changed(&render(48000)?), 0, "{look:?} shared loop");
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn village_fittings_in_world_and_in_hand() -> anyhow::Result<()> {
    use rustcraft_survival::Slot;
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state, &Art::default());
    let state = stage.state.clone();
    let scene = export::Readback::new(&state, [320, 320]);
    let icons = export::Readback::new(&state, [128, 128]);
    let entries = catalog::items();
    for look in Look::ALL {
        let art = Art::builtin(look);
        stage.gpu.apply_art(&state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let save = |name: String, frame: &image::RgbaImage| -> anyhow::Result<()> {
            if let Some(dir) = std::env::var_os("RUSTCRAFT_VILLAGE_SCREENSHOTS") {
                frame.save(Path::new(&dir).join(format!("{look:?}-{name}.png")))?;
            }
            Ok(())
        };
        let mut levels = Vec::new();
        for &block in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4288..=4290))
        {
            let controls = Controls {
                state: Some(block),
                ..Default::default()
            };
            let mut render = |tick| {
                scene.scene(&state, |target| {
                    stage.render(target, None, View::Model, Controls { tick, ..controls })
                })
            };
            let frame = render(0)?;
            save(format!("{block:?}"), &frame)?;
            if block.compost_level().is_some() {
                assert!(!levels.contains(&frame), "{block:?}");
                levels.push(frame);
            } else if block == Block::PoweredBell {
                for tick in [2, 5, 10] {
                    let next = render(tick)?;
                    save(format!("{block:?}-{tick}"), &next)?;
                    assert_ne!(frame, next);
                }
            }
        }
        assert_eq!(levels.len(), 9);
        for block in [
            Block::Bell,
            Block::CeilingBell,
            Block::WallBell,
            Block::DoubleWallBell,
            Block::ComposterReady,
            Block::ReadingLecternSouth,
            Block::LecternSouth,
        ] {
            let base = Controls {
                state: Some(block),
                ..Default::default()
            };
            for (name, controls) in [
                (
                    "below",
                    Controls {
                        underside: true,
                        ..base
                    },
                ),
                (
                    "walk",
                    Controls {
                        zoom: -0.64,
                        yaw: -0.48,
                        ..base
                    },
                ),
                (
                    "night",
                    Controls {
                        night: true,
                        ..base
                    },
                ),
                (
                    "back",
                    Controls {
                        yaw: std::f32::consts::PI,
                        ..base
                    },
                ),
            ] {
                let frame = scene.scene(&state, |target| {
                    stage.render(target, None, View::Model, controls)
                })?;
                save(format!("{block:?}-{name}"), &frame)?;
            }
        }
        for neighbors in [Neighbors::Floor, Neighbors::Wall] {
            let controls = Controls {
                state: Some(Block::ComposterReady),
                neighbors,
                ..Default::default()
            };
            let frame = scene.scene(&state, |target| {
                stage.render(target, None, View::Model, controls)
            })?;
            save(format!("Composter-{neighbors:?}"), &frame)?;
        }
        for id in [4288, 4289, 4290, 386] {
            let stack = Stack::one(id);
            let entry = entries.iter().find(|e| e.stack == stack).unwrap();
            let slot = |item| {
                icons.paint(&ctx, &state, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    item_art::paint_slot(
                        &painter,
                        ctx.screen_rect().shrink(8.),
                        Slot::Belt(0),
                        item,
                    );
                })
            };
            let icon = slot(Some(stack))?;
            assert_ne!(icon, slot(None)?);
            save(format!("{id}-Icon"), &icon)?;
            for step in 0..=3 {
                let controls = Controls {
                    swing: step as f32 / 3.,
                    ..Default::default()
                };
                let frame = scene.scene(&state, |target| {
                    stage.render(target, Some(entry), View::Hand, controls)
                })?;
                save(format!("{id}-swing-{step}"), &frame)?;
            }
            for view in VIEWS {
                let frame = scene.scene(&state, |target| {
                    stage.render(target, Some(entry), view, Controls::default())
                })?;
                save(format!("{id}-{view:?}"), &frame)?;
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn craft_stations_and_every_loom_direction() -> anyhow::Result<()> {
    use rustcraft_survival::Slot;

    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let scene = export::Readback::new(&state, [320, 320]);
    let icons = export::Readback::new(&state, [128, 128]);
    let entries = catalog::items();
    let mut previous_models = Vec::new();
    let repaint = Art::with_terrain(Look::Classic, crate::textures::repainted());
    for (label, art) in [("Classic", Art::default()), ("Repaint", repaint)] {
        stage.gpu.apply_art(&state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let save = |name: String, frame: &image::RgbaImage| -> anyhow::Result<()> {
            if let Some(dir) = std::env::var_os("RUSTCRAFT_CRAFT_SCREENSHOTS") {
                frame.save(Path::new(&dir).join(format!("{label}-{name}.png")))?;
            }
            Ok(())
        };
        let mut models = Vec::new();
        for block in [
            Block::CartographyTable,
            Block::FletchingTable,
            Block::Loom,
            Block::LoomEast,
            Block::LoomSouth,
            Block::LoomWest,
        ] {
            let base = Controls {
                state: Some(block),
                ..Default::default()
            };
            for (name, controls) in [
                ("near", base),
                (
                    "far",
                    Controls {
                        zoom: -0.64,
                        yaw: -0.48,
                        ..base
                    },
                ),
                (
                    "back",
                    Controls {
                        yaw: std::f32::consts::PI,
                        ..base
                    },
                ),
                (
                    "below",
                    Controls {
                        underside: true,
                        ..base
                    },
                ),
                (
                    "night",
                    Controls {
                        night: true,
                        ..base
                    },
                ),
                (
                    "floor",
                    Controls {
                        neighbors: Neighbors::Floor,
                        ..base
                    },
                ),
                (
                    "wall",
                    Controls {
                        neighbors: Neighbors::Wall,
                        ..base
                    },
                ),
            ] {
                let frame = scene.scene(&state, |target| {
                    stage.render(target, None, View::Model, controls)
                })?;
                save(format!("{block:?}-{name}"), &frame)?;
                if name == "near" {
                    assert!(!models.contains(&frame), "{block:?}");
                    assert!(
                        !previous_models.contains(&frame),
                        "{block:?} unchanged on pack switch"
                    );
                    models.push(frame);
                }
            }
        }
        previous_models = models;
        let mut seen = Vec::new();
        for id in [58, 4291, 4292, 4293] {
            let stack = Stack::one(id);
            let entry = entries.iter().find(|e| e.stack == stack).unwrap();
            let slot = |item| {
                icons.paint(&ctx, &state, |ctx| {
                    let painter = ctx.layer_painter(egui::LayerId::background());
                    item_art::paint_slot(
                        &painter,
                        ctx.screen_rect().shrink(8.),
                        Slot::Belt(0),
                        item,
                    );
                })
            };
            let icon = slot(Some(stack))?;
            assert_ne!(icon, slot(None)?);
            assert!(!seen.contains(&icon));
            save(format!("{id}-Icon"), &icon)?;
            seen.push(icon);
            for step in 0..4 {
                let controls = Controls {
                    swing: step as f32 / 3.,
                    ..Default::default()
                };
                let frame = scene.scene(&state, |target| {
                    stage.render(target, Some(entry), View::Hand, controls)
                })?;
                save(format!("{id}-swing-{step}"), &frame)?;
            }
            save(
                format!("{id}-Count"),
                &slot(Some(Stack { count: 64, ..stack }))?,
            )?;
            for view in VIEWS {
                let mut draw = |entry| {
                    scene.scene(&state, |target| {
                        stage.render(target, entry, view, Controls::default())
                    })
                };
                let frame = draw(Some(entry))?;
                assert_ne!(frame, draw(None)?, "{id} {view:?}");
                save(format!("{id}-{view:?}"), &frame)?;
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn indicators_in_world_and_in_hand() -> anyhow::Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut stage = Stage::new(&ctx, state.clone(), &Art::default());
    let scene = export::Readback::new(&state, [320, 320]);
    let icons = export::Readback::new(&state, [64, 64]);
    let entries = catalog::items();
    for look in Look::ALL {
        let art = Art::builtin(look);
        stage.gpu.apply_art(&state.queue, &art);
        item_art::install(&ctx, &art.terrain);
        let save = |name: String, frame: &image::RgbaImage| -> anyhow::Result<()> {
            if let Some(dir) = std::env::var_os("RUSTCRAFT_INDICATORS") {
                frame.save(Path::new(&dir).join(format!("{look:?}-{name}.png")))?;
            }
            Ok(())
        };
        let mut draw = |entry: Option<&Entry>, view, controls| {
            scene.scene(&state, |target| stage.render(target, entry, view, controls))
        };
        let model = |b| Controls {
            state: Some(b),
            ..Default::default()
        };
        let air = draw(None, View::Model, model(Block::Air))?;
        save("Air".into(), &air)?;
        let stone = draw(None, View::Model, model(Block::Stone))?;
        save("Stone".into(), &stone)?;
        assert!(stone != air);
        let mut marks = Vec::new();
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 4389..=4393))
        {
            let frame = draw(None, View::Model, model(b))?;
            save(format!("{b:?}"), &frame)?;
            if b.is_air() {
                assert!(frame == air, "{b:?}");
            } else {
                assert!(
                    frame != air && frame != stone && !marks.contains(&frame),
                    "{b:?}"
                );
                marks.push(frame);
            }
            for (name, c) in [
                (
                    "walk",
                    Controls {
                        zoom: -0.64,
                        yaw: -0.48,
                        ..model(b)
                    },
                ),
                (
                    "night",
                    Controls {
                        night: true,
                        ..model(b)
                    },
                ),
            ] {
                let frame = draw(None, View::Model, c)?;
                save(format!("{b:?}-{name}"), &frame)?;
            }
        }
        assert_eq!(marks.len(), 35);
        for b in [
            Block::Barrier,
            Block::StructureVoid,
            Block::Light,
            Block::WetLight0,
            Block::WetBarrier,
        ] {
            for neighbors in [Neighbors::Wall, Neighbors::Floor] {
                let frame = draw(
                    None,
                    View::Model,
                    Controls {
                        neighbors,
                        ..model(b)
                    },
                )?;
                save(format!("{b:?}-{neighbors:?}"), &frame)?;
            }
        }
        let mut slots = Vec::new();
        for entry in entries.iter().filter(|e| matches!(e.stack.id, 4389..=4391)) {
            let stack = entry.stack;
            let slot = |item| {
                icons.paint(&ctx, &state, |ctx| {
                    let p = ctx.layer_painter(egui::LayerId::background());
                    item_art::paint_slot(
                        &p,
                        ctx.screen_rect().shrink(8.),
                        rustcraft_survival::Slot::Belt(0),
                        item,
                    );
                })
            };
            let icon = slot(Some(stack))?;
            save(format!("{}-{}-Icon", stack.id, stack.meta), &icon)?;
            assert!(icon != slot(None)?);
            if stack.meta == 0 {
                let full = slot(Some(entry.slot_sample()))?;
                save(format!("{}-full", stack.id), &full)?;
                for step in 1..=3 {
                    let frame = draw(
                        Some(entry),
                        View::Hand,
                        Controls {
                            swing: step as f32 / 3.,
                            ..Default::default()
                        },
                    )?;
                    save(format!("{}-swing-{step}", stack.id), &frame)?;
                }
            }
            if stack.id != 4390 || stack.meta != 0 {
                assert!(!slots.contains(&icon));
                slots.push(icon);
            }
            for view in VIEWS {
                let frame = draw(Some(entry), view, Controls::default())?;
                save(format!("{}-{}-{view:?}", stack.id, stack.meta), &frame)?;
            }
        }
        assert_eq!(slots.len(), 18);
        for (b, control) in [
            (Block::CaveAir, Block::Air),
            (Block::VoidAir, Block::Air),
            (Block::Light0, Block::Air),
            (Block::Barrier, Block::Air),
            (Block::StructureVoid, Block::Air),
            (Block::WetBarrier, Block::Water),
            (Block::WetLight0, Block::Water),
        ] {
            for id in [4389, 4390, 4391] {
                let entry = entries.iter().find(|e| e.stack == Stack::one(id)).unwrap();
                let pin = |b| Controls {
                    pin: Some(b),
                    ..Default::default()
                };
                let frame = draw(Some(entry), View::Hand, pin(b))?;
                save(format!("{b:?}-holding-{id}"), &frame)?;
                let reference = draw(Some(entry), View::Hand, pin(control))?;
                assert_eq!(
                    frame != reference,
                    b.operator_indicator(id),
                    "{b:?} held {id}"
                );
            }
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "needs a WGPU adapter"]
fn water_reaches_the_eye_on_both_sides_of_the_near_plane() -> anyhow::Result<()> {
    use rustcraft_voxel::Column;

    let state = export::headless(&WgpuConfiguration::default())?;
    let target = export::Readback::new(&state, [128, 128]);
    let mut gpu = TerrainGpu::new(&state, &Art::default(), None);
    let mut world = World::new(7);
    let pos = ChunkPos { x: 0, z: 0 };
    world.install(pos, Column::empty_for(world.generator()));
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            world.set(x as i32, 110, z as i32, Block::Grass);
            world.set(x as i32, 111, z as i32, Block::Water);
        }
    }
    gpu.columns.set_order(pos, &[pos]);
    let top = world.water_surface([8., 111., 8.]);
    for offset in [-0.005, 0., 0.005, 0.12] {
        let eye = Vec3::new(8., top + offset, 8.);
        let medium = world.medium(eye.to_array());
        assert_eq!(medium.is_water(), offset < 0.);
        let look = Vec3::new(0., if offset < 0. { 1. } else { -1. }, -1.);
        let scene = Landscape {
            view: Mat4::perspective_rh(60f32.to_radians(), 1., 0.05, 260.)
                * Mat4::look_to_rh(eye, look, Vec3::Y),
            eye,
            medium,
            clock: 6000,
            daylight: 1.,
            dimension: Default::default(),
            clouds: false,
            vision: Default::default(),
            radius: 8,
            damage: 0.,
            target: None,
            light: None,
            resolution: 100,
            player_offset: None,
            hand: None,
            benchmark_drawn: None,
        };
        // Keep the identical bed, light field and fog. Only remove the surface.
        let mut render = |surface: bool| {
            let (mut mesh, light) =
                terrain::column_quads(pos, world.loaded(pos).unwrap(), [None; 8]);
            if !surface {
                // The compact rectangles read their origin after the water.
                // Keep that binding aligned in the dry control as well.
                let water = mesh.draws.water_offset() as usize..mesh.draws.origin_offset() as usize;
                mesh.bytes.drain(water);
                mesh.draws.water = 0;
            }
            gpu.columns.upload(&state.device, pos, &mesh, light);
            target.scene(&state, |target| {
                scene.upload_view(&mut gpu, &state.device, &state.queue, 1.);
                let mut encoder = state.device.create_command_encoder(&Default::default());
                scene.draw(&gpu, &mut target.begin(&mut encoder));
                state.queue.submit([encoder.finish()]);
            })
        };
        let wet = render(true)?;
        let dry = render(false)?;
        let covered = wet
            .pixels()
            .zip(dry.pixels())
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            covered > 128 * 128 * 99 / 100,
            "{offset} covered {covered} pixels"
        );
    }
    Ok(())
}
