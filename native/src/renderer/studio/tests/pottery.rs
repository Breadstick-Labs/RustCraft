use super::*;
use crate::textures::earthen::sherd_motif;

#[test]
#[ignore = "needs a WGPU adapter"]
fn sherds_follow_each_pot_face_in_the_world_pass() -> anyhow::Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut life = Life::default();
    life.time = 6000;
    let focus = FEET + Vec3::Y * 0.5;
    // At turn zero the grid's back, right, front and left face N, E, S, W.
    // Keep the expected item IDs independent of the runtime face lookup.
    let designs = [
        (4096 | 1 | 2 << 3 | 3 << 6 | 5 << 9, [680, 693, 695, 681]),
        (4096 | 4 << 9, [336, 336, 694, 336]),
        (
            1 << 20 | 6 | 7 << 5 | 8 << 10 | 9 << 15,
            [696, 698, 699, 697],
        ),
    ];
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for turn in 0..4 {
            stage
                .world
                .set(8, Y, 8, Block::decorated_pot(turn, false, false));
            mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
            for (side, normal) in [-Vec3::Z, Vec3::X, Vec3::Z, -Vec3::X]
                .into_iter()
                .enumerate()
            {
                let distance = if turn < 2 { 2.5 } else { 5.5 };
                let eye = focus + normal * distance;
                let mut render = |pots| {
                    life.furnishings.receive_pots(pots).unwrap();
                    elixirs::actors_from(&mut stage, &life, None, focus, eye)
                };
                let clay = render(vec![])?;
                // Look squarely at the 14/16 wide body. Sample the center of
                // every design texel to catch flipped UVs and opaque cutouts.
                let pitch = clay.height() as f32
                    / (2. * (elixirs::ACTOR_FOV * 0.5).tan() * (distance - 7. / 16.) * 16.);
                for (meta, faces) in designs {
                    let pot = Stack {
                        meta,
                        ..Stack::one(4328)
                    };
                    let image = render(vec![([8, Y, 8], pot)])?;
                    let item = faces[(side + 4 - usize::from(turn)) % 4];
                    if item == 336 {
                        assert!(image == clay, "{look:?} turn {turn} side {side} brick");
                        continue;
                    }
                    for (y, row) in sherd_motif(item).into_iter().enumerate() {
                        for (x, &ink) in row.iter().enumerate() {
                            let u = (clay.width() as f32 * 0.5 + (x as f32 - 4.5) * pitch) as u32;
                            let v = (clay.height() as f32 * 0.5 + (y as f32 - 4.5) * pitch) as u32;
                            let pixel = image.get_pixel(u, v);
                            assert_eq!(
                                pixel != clay.get_pixel(u, v),
                                ink != b'.',
                                "{look:?} turn {turn} side {side} item {item} at {x},{y}"
                            );
                            if ink == b'5' {
                                // Warm gold in Classic, turquoise in Storybook.
                                assert_eq!(
                                    pixel[0] > pixel[2],
                                    look == Look::Classic,
                                    "{look:?} item {item} highlight {pixel:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
