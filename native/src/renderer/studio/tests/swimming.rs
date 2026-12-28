//! Isolate the confirmed pose from camera motion and animated water. The
//! local and remote actor paths receive the same skin on different layers.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::life::combat::spear::OffhandSpear;

fn draw(
    stage: &mut Stage,
    target: &export::Readback,
    peers: &[Peer],
    tick: u64,
    front: bool,
) -> Result<RgbaImage> {
    let state = &stage.state;
    let focus = FEET + Vec3::Y * 3.8;
    let eye = focus
        + if front {
            Vec3::new(1.8, 1.25, -3.2)
        } else {
            Vec3::new(3.7, 0.16, -1.)
        };
    let gpu = &mut stage.gpu;
    gpu.update_actors(
        &state.device,
        &state.queue,
        ActorFrame {
            local_craft: false,
            shot_seats: None,
            campfires: &[],
            peers,
            entities: &[],
            courting: &[],
            leads: &[],
            village: None,
            horses: None,
            fish: None,
            elixirs: None,
            notes: &[],
            listener: eye.into(),
            view_yaw: 0.,
            encounter: &Default::default(),
            furnishings: &Default::default(),
            daylight: 1.,
            tick,
            world: &stage.world,
        },
    );
    target.scene(state, |image| {
        let scene = Landscape {
            player_offset: Some(Vec3::ZERO),
            hand: None,
            view: Mat4::perspective_rh(0.68, image.aspect, 0.025, 128.)
                * Mat4::look_at_rh(eye, focus, Vec3::Y),
            eye,
            clock: 6000,
            daylight: 1.,
            dimension: Default::default(),
            medium: stage.world.loaded_medium(eye.into()),
            vision: Default::default(),
            clouds: false,
            radius: 8,
            damage: 0.,
            target: None,
            light: None,
            resolution: 100,
            benchmark_drawn: None,
        };
        scene.upload_view(gpu, &state.device, &state.queue, 1.);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        scene.draw(gpu, &mut image.begin(&mut encoder));
        state.queue.submit([encoder.finish()]);
    })
}

fn silhouette(frame: &RgbaImage, empty: &RgbaImage) -> [u32; 3] {
    let (mut left, mut top) = frame.dimensions();
    let (mut right, mut bottom, mut pixels) = (0, 0, 0);
    for (x, y, p) in frame.enumerate_pixels() {
        if (0..3).any(|c| p[c].abs_diff(empty[(x, y)][c]) > 8) {
            left = left.min(x);
            right = right.max(x);
            top = top.min(y);
            bottom = bottom.max(y);
            pixels += 1;
        }
    }
    if pixels == 0 {
        return [0; 3];
    }
    [right + 1 - left, bottom + 1 - top, pixels]
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn local_and_guest_swim_and_resume_their_upright_stance() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let target = export::Readback::new(&state, [640, 360]);
    println!("Adapter {:?}", state.adapter.get_info());
    for look in Look::ALL {
        let mut stage = Stage::new(
            &egui::Context::default(),
            state.clone(),
            &Art::builtin(look),
        );
        for x in 0..16 {
            for z in 0..16 {
                let bed = if x == 9 {
                    Block::Glowstone
                } else {
                    Block::Stone
                };
                stage.world.set(x, Y - 1, z, bed);
                for y in Y..Y + 8 {
                    let wall = x == 0 || x == 15 || z == 0 || z == 15;
                    stage
                        .world
                        .set(x, y, z, if wall { Block::Stone } else { Block::Water });
                }
            }
        }
        mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
        let empty = draw(&mut stage, &target, &[], 6000, false)?;
        let mut reference = vec![];
        for actor in ["local", "guest"] {
            let mut peer = explorer(Stack::one(278), Controls::default());
            peer.feet[1] += 3.;
            peer.held = None;
            if actor == "guest" {
                peer.name = "Guest".to_owned();
            }
            let mut pose = |peer: &Peer, tick, label: &str, front| -> Result<RgbaImage> {
                let frame = draw(&mut stage, &target, std::slice::from_ref(peer), tick, front)?;
                if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
                    let name = format!("swim-{look:?}-{actor}-{label}.png");
                    frame.save(Path::new(&dir).join(name))?;
                }
                Ok(frame)
            };
            let upright = pose(&peer, 6000, "upright", false)?;
            let standing = silhouette(&upright, &empty);
            peer.gesture.swimming = true;
            let mut cycle = vec![];
            for step in 0..=24 {
                cycle.push(pose(&peer, 6000 + step, &format!("{step:02}"), false)?);
            }
            peer.gesture.swimming = false;
            let returned = pose(&peer, 6025, "returned", false)?;
            assert!(returned == upright);
            assert!(cycle[0] == cycle[24]);
            let prone = silhouette(&cycle[0], &empty);
            let moved = silhouette(&cycle[0], &cycle[12]);
            println!(
                "{look:?} {actor} upright {standing:?}, swimming {prone:?}, half-stroke changes {moved:?}"
            );
            assert!(standing[1] > standing[0] && prone[0] > 2 * prone[1]);
            assert!(prone[1] * 2 < standing[1] && moved[2] > 500);

            peer.gesture.swimming = true;
            let front = cycle.len();
            for step in 0..24 {
                cycle.push(pose(&peer, 6048 + step, &format!("front-{step:02}"), true)?);
            }
            let stroke = silhouette(&cycle[front], &cycle[front + 12]);
            peer.armor = [310, 311, 312, 313];
            peer.held = Some(Stack::one(278));
            peer.offhand_spear = Some(OffhandSpear {
                item: 536,
                pose: Some(12),
            });
            let equipped = pose(&peer, 6074, "equipped", true)?;
            let gear = silhouette(&equipped, &cycle[front + 2]);
            println!(
                "{look:?} {actor} front half-stroke changes {stroke:?}, gear changes {gear:?}"
            );
            assert!(stroke[2] > 500 && gear[2] > 500);
            cycle.push(equipped);
            if actor == "local" {
                reference = cycle;
            } else {
                assert!(cycle == reference, "local and guest disagree in {look:?}");
            }
        }
    }
    Ok(())
}
