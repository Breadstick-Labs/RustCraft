//! Opt-in live scenes. A saved power is not evidence of a working pyramid,
//! and the inventory model must stay asleep even after a full frame.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::channel;

#[derive(Clone, Copy, Debug)]
enum Rig {
    Unsupported,
    White,
    Dyed,
    Covered,
    Wet(u8),
    MissingWater,
    Dry,
}

const CASES: [Rig; 10] = [
    Rig::Unsupported,
    Rig::White,
    Rig::Dyed,
    Rig::Covered,
    Rig::Wet(15),
    Rig::Wet(16),
    Rig::Wet(41),
    Rig::Wet(42),
    Rig::MissingWater,
    Rig::Dry,
];

impl Rig {
    fn install(self, world: &mut World) -> [i32; 3] {
        use Rig::*;
        match self {
            Unsupported | White | Dyed | Covered => {
                let y = Y + 1;
                world.set(8, y, 8, Block::BeaconHaste);
                if !matches!(self, Unsupported) {
                    for x in 7..=9 {
                        for z in 7..=9 {
                            world.set(x, y - 1, z, Block::IronBlock);
                        }
                    }
                }
                if matches!(self, Dyed | Covered) {
                    world.set(8, y + 2, 8, Block::RedStainedGlass);
                    world.set(8, y + 4, 8, Block::BlueStainedGlassPane);
                }
                if matches!(self, Covered) {
                    world.set(8, y + 6, 8, Block::Stone);
                }
                [8, y, 8]
            }
            Wet(_) | MissingWater | Dry => {
                let y = Y + 2;
                for x in 7..=9 {
                    for h in y - 1..=y + 1 {
                        for z in 7..=9 {
                            world.set(x, h, z, Block::Water);
                        }
                    }
                }
                if matches!(self, MissingWater) {
                    world.set(8, y, 7, Block::Air);
                }
                world.set(
                    8,
                    y,
                    8,
                    if matches!(self, Dry) {
                        Block::Conduit
                    } else {
                        Block::WetConduit
                    },
                );
                // Complete one upright square first, counting each joint once.
                let mut rim = Vec::new();
                for axis in 0..3 {
                    for a in -2i32..=2 {
                        for b in -2i32..=2 {
                            let mut p = [a, b, 0];
                            p.rotate_left(axis);
                            if a.abs().max(b.abs()) == 2 && !rim.contains(&p) {
                                rim.push(p);
                            }
                        }
                    }
                }
                assert_eq!(rim.len(), 42);
                let n = if let Wet(n) = self { n } else { 42 };
                for [dx, dy, dz] in rim.into_iter().take(usize::from(n)) {
                    world.set(8 + dx, y + dy, 8 + dz, Block::Prismarine);
                }
                [8, y, 8]
            }
        }
    }
}

#[test]
fn channel_rigs_reach_the_live_thresholds() {
    for rig in CASES {
        let mut world = World::new(73);
        for y in Y..world.max_y() {
            world.set(8, y, 8, Block::Air);
        }
        let p = rig.install(&mut world);
        let beam = channel::beam(&world, p);
        let white = (p[1], [255; 3]);
        match rig {
            Rig::White => assert_eq!(beam, [white]),
            Rig::Dyed => assert_eq!(
                beam,
                [white, (p[1] + 2, [176, 46, 38]), (p[1] + 4, [118, 57, 104])]
            ),
            Rig::Unsupported | Rig::Covered => {
                assert_eq!(channel::beacon(&world, p).primary, 2);
                assert!(beam.is_empty());
            }
            Rig::Wet(n) => assert_eq!(channel::conduit(&world, p), n),
            Rig::MissingWater | Rig::Dry => assert_eq!(channel::conduit(&world, p), 0),
        }
    }
}

fn save(look: Look, name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_CHANNEL_SCREENSHOTS") {
        image.save(Path::new(&dir).join(format!("{look:?}-{name}.png")))?;
    }
    Ok(())
}

fn live(stage: &mut Stage, look: Look, rig: Rig) -> Result<RgbaImage> {
    let p @ [x, y, z] = rig.install(&mut stage.world);
    let block = stage.world.loaded_block(p).unwrap();
    let beacon = block.launch_id() == 4380;
    let (focus, offset) = if beacon {
        (FEET + Vec3::Y * 4., Vec3::new(5., 1.5, 11.5))
    } else {
        // Look between the three intersecting squares, through the water.
        (FEET + Vec3::Y * 2.5, Vec3::splat(6.))
    };
    let active = matches!(rig, Rig::White | Rig::Dyed | Rig::Wet(16..));
    mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
    let mut life = Life::default();
    let mut first = None;
    let mut silhouette = Vec::new();
    for tick in [0, 10, 40, 160] {
        life.time = tick;
        let draw =
            |stage: &mut Stage| elixirs::actors_from(stage, &life, None, focus, focus + offset);
        let frame = draw(stage)?;
        save(look, &format!("{rig:?}-{tick:03}"), &frame)?;
        if tick == 0 && matches!(rig, Rig::Dyed) {
            // Samples on the projected axis between, not through, the filters.
            let white = frame[(160, 160)];
            let red = frame[(160, 106)];
            let mixed = frame[(160, 50)];
            assert!(
                white.0[..3].iter().all(|&value| value > 210),
                "{look:?} {white:?}"
            );
            assert!(
                red[0] > red[2] && mixed[2] > mixed[1] && mixed[2] > red[2],
                "{look:?} {red:?} {mixed:?}"
            );
        }
        // Keep the GPU terrain, lighting, water and time identical. Remove
        // only the live source from the actor pass, then restore it.
        stage.world.set(x, y, z, Block::Air);
        let inert = draw(stage)?;
        stage.world.set(x, y, z, block);
        let mask: Vec<_> = frame
            .enumerate_pixels()
            .filter_map(|(u, v, p)| (*p != inert[(u, v)]).then_some((u, v)))
            .collect();
        assert_eq!(!mask.is_empty(), active, "{look:?} {rig:?} {tick}");
        if active {
            assert!(
                mask.iter()
                    .any(|&(u, v)| u.abs_diff(160) < 6 && v.abs_diff(120) < 6),
                "{look:?} {rig:?} off axis"
            );
            if !beacon && tick == 10 {
                assert_ne!(mask, silhouette, "{look:?} {rig:?} stationary clasps");
            }
        }
        if tick == 0 {
            silhouette = mask;
            first = Some(frame);
        }
    }
    if matches!(rig, Rig::Wet(41 | 42)) {
        life.time = 0;
        let close = elixirs::actors_from(stage, &life, None, focus, focus + Vec3::splat(2.5))?;
        save(look, &format!("{rig:?}-Close"), &close)?;
        let behind = |stage: &mut Stage| {
            elixirs::actors_from(stage, &life, None, focus, focus + Vec3::Z * 4.5)
        };
        let hidden = behind(stage)?;
        save(look, &format!("{rig:?}-Behind"), &hidden)?;
        stage.world.set(x, y, z, Block::Air);
        assert!(
            behind(stage)? == hidden,
            "{look:?} {rig:?} visible through solid rim"
        );
        stage.world.set(x, y, z, block);
    }
    Ok(first.unwrap())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn live_channel_gallery_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    for look in Look::ALL {
        let mut stage = Stage::new(&ctx, state.clone(), &Art::builtin(look));
        let icons = export::Readback::new(&stage.state, [96, 96]);
        let inventory = |stage: &Stage| {
            icons.paint(&ctx, &stage.state, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                for (i, id) in [4380, 4381].into_iter().enumerate() {
                    let rect = egui::Rect::from_min_size(
                        egui::pos2(i as f32 * 48., 24.),
                        egui::Vec2::splat(48.),
                    );
                    slot(&painter, rect, Stack::one(id));
                }
            })
        };
        let output = export::Readback::new(&stage.state, [320, 240]);
        let model = |stage: &mut Stage, block| {
            output.scene(&stage.state.clone(), |target| {
                stage.render(
                    target,
                    None,
                    View::Model,
                    Controls {
                        state: Some(block),
                        ..Default::default()
                    },
                )
            })
        };
        let beacon = model(&mut stage, Block::BeaconHaste)?;
        let conduit = model(&mut stage, Block::WetConduit)?;
        save(look, "Beacon-Model", &beacon)?;
        save(look, "Conduit-Model", &conduit)?;
        let before = inventory(&stage)?;
        save(look, "Inventory", &before)?;
        // Each assembly gets a fresh copy of the stage, including edits.
        // Keep the original world and its loaded indexes intact.
        let mut floor = Vec::new();
        stage.world.snapshot().write_to(&mut floor)?;
        let mut closed = None;
        for rig in CASES {
            let original = std::mem::replace(&mut stage.world, World::from_bytes(&floor)?);
            let frame = live(&mut stage, look, rig);
            stage.world = original;
            let frame = frame?;
            match rig {
                Rig::Wet(41) => closed = Some(frame),
                Rig::Wet(42) => {
                    let iris = |image: &RgbaImage| {
                        image::imageops::crop_imm(image, 155, 115, 10, 10).to_image()
                    };
                    assert_ne!(
                        iris(&frame),
                        iris(closed.as_ref().unwrap()),
                        "{look:?} eye never opens"
                    );
                }
                _ => {}
            }
        }
        mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
        assert!(stage.world.loaded_channels().next().is_none());
        assert!(model(&mut stage, Block::BeaconHaste)? == beacon);
        assert!(model(&mut stage, Block::WetConduit)? == conduit);
        assert!(inventory(&stage)? == before, "{look:?} changed inventory");
    }
    Ok(())
}
