//! Exercise the live render passes, including the two visibility controls
//! that ordinary Studio portraits cannot show on their own.
use super::*;
use anyhow::Result;
use image::RgbaImage;
use rustcraft_survival::{
    alchemy::{Delivery, Formula, ICE_BALL, SPECTRAL, projectile_body},
    life::{Creature, ElixirView, Status},
};

fn capture(name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
        image.save(Path::new(&dir).join(format!("{name}.png")))?;
    }
    Ok(())
}

pub(super) fn actors(
    stage: &mut Stage,
    life: &crate::avatars::Cast,
    view: Option<&ElixirView>,
    distance: f32,
) -> Result<RgbaImage> {
    let focus = FEET + Vec3::Y;
    actors_with_mounts(
        stage,
        life,
        view,
        focus,
        focus + Vec3::Z * distance,
        None,
        None,
    )
}

pub(super) const ACTOR_FOV: f32 = 0.68;

pub(super) fn actors_from(
    stage: &mut Stage,
    life: &Life,
    view: Option<&ElixirView>,
    focus: Vec3,
    eye: Vec3,
) -> Result<RgbaImage> {
    let cast = crate::avatars::Cast {
        entities: life.visible(focus.to_array()),
        time: life.time,
    };
    actors_with_mounts(stage, &cast, view, focus, eye, None, Some(life))
}

fn actors_with_mounts(
    stage: &mut Stage,
    life: &crate::avatars::Cast,
    view: Option<&ElixirView>,
    focus: Vec3,
    eye: Vec3,
    horses: Option<&rustcraft_survival::life::horses::HorseView>,
    scene: Option<&Life>,
) -> Result<RgbaImage> {
    let state = stage.state.clone();
    if let Some(view) = view {
        assert!(view.valid(&life.entities, 0, life.time));
    }
    let gpu = &mut stage.gpu;
    let empty = Default::default();
    let campfires = scene
        .map(|l| l.campfire_view(eye.into()))
        .unwrap_or_default();
    let daylight = scene.map_or_else(
        || rustcraft_survival::environment::Weather::Clear.daylight(life.time),
        Life::daylight,
    );

    gpu.update_actors(
        &state.device,
        &state.queue,
        ActorFrame {
            cages: Default::default(),
            local_craft: false,
            #[cfg(feature = "item-studio")]
            shot_seats: None,
            campfires: &campfires,
            peers: &[],
            entities: &life.entities,
            courting: &[],
            leads: &[],
            village: None,
            horses,
            fish: None,
            elixirs: view,
            notes: &[],
            devices: Default::default(),
            listener: (eye - Vec3::Y * 1.62).to_array(),
            view_yaw: 0.,
            encounter: &Default::default(),
            furnishings: scene.map_or(&empty, |l| &l.furnishings),
            daylight,
            tick: life.time,
            world: &stage.world,
        },
    );
    export::Readback::new(&state, [320, 240]).scene(&state, |image| {
        let projection = Mat4::perspective_rh(ACTOR_FOV, image.aspect, 0.025, 260.);
        let scene = Landscape {
            player_offset: Some(Vec3::ZERO),
            hand: None,
            view: projection * Mat4::look_at_rh(eye, focus, Vec3::Y),
            eye,
            clock: life.time,
            daylight,
            dimension: Default::default(),
            medium: Block::Air,
            vision: Default::default(),
            clouds: false,
            radius: 8,
            damage: 0.,
            target: None,
            light: None,
            resolution: 100,
            benchmark_drawn: None,
        };
        let height = gpu.actors.has_contours().then_some(240);
        scene.upload_sized_view(gpu, &state.device, &state.queue, 1., height);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        scene.draw(gpu, &mut image.begin(&mut encoder));
        state.queue.submit([encoder.finish()]);
    })
}

fn changed(a: &RgbaImage, b: &RgbaImage) -> usize {
    a.pixels().zip(b.pixels()).filter(|(p, q)| p != q).count()
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn storm_archer_keeps_both_arms_inside_the_frame() -> Result<()> {
    use rustcraft_survival::life::{
        Weapon,
        horses::{Appearance, HorseView, JOCKEY_SEAT},
    };

    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut life = crate::avatars::Cast {
        time: 6000,
        ..Default::default()
    };
    life.entity(FEET.into(), Body::Creature(Creature::SkeletonHorse), 15);
    life.entity(
        (FEET + Vec3::Y * JOCKEY_SEAT).into(),
        Body::Creature(Creature::Skeleton),
        20,
    );
    let archer = &mut life.entities[1];
    archer.kit = archer.kit.with_weapon(Weapon::Bow);
    let horses = HorseView {
        animals: vec![Appearance {
            id: life.entities[0].id,
            tame: true,
            tack: Default::default(),
            cargo_slots: 0,
            max_health: 15,
            charge: 0,
            grazing: false,
            airborne: false,
            rider: None,
            jockey: Some(life.entities[1].id),
        }],
        ..Default::default()
    };
    assert!(horses.valid(&life.entities, &Default::default(), 0));
    let empty = crate::avatars::Cast {
        time: life.time,
        ..Default::default()
    };
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        // Seen from the side, an outstretched arm would cross the side borders.
        // A front view also catches a bow displaced along the depth axis.
        for (name, axis) in [("Side", Vec3::X), ("Front", Vec3::Z)] {
            let focus = FEET + Vec3::Y * 1.35;
            let eye = focus + axis * 6.;
            stage.gpu.actors.clear();
            let background = actors_with_mounts(&mut stage, &empty, None, focus, eye, None, None)?;
            let frame =
                actors_with_mounts(&mut stage, &life, None, focus, eye, Some(&horses), None)?;
            capture(&format!("Storm-{look:?}-{name}"), &frame)?;
            // The upper third contains the skull, the lower third the hooves.
            // An empty scene or a horse without its rider must not pass.
            let mut upper = 0;
            let mut lower = 0;
            for (x, y, pixel) in frame.enumerate_pixels() {
                if pixel != background.get_pixel(x, y) {
                    upper += i32::from(y < frame.height() / 3);
                    lower += i32::from(y >= 2 * frame.height() / 3);
                    assert!(
                        x > 8 && x + 9 < frame.width() && y > 0 && y + 1 < frame.height(),
                        "rider escaped frame {look:?} {name} at {x},{y}"
                    );
                }
            }
            assert!(upper > 250, "missing archer {look:?} {name}");
            assert!(lower > 80, "missing horse {look:?} {name}");
        }
    }
    Ok(())
}

fn outline(stage: &mut Stage, look: Look) -> Result<()> {
    let mut life = crate::avatars::Cast {
        time: 6000,
        ..Default::default()
    };
    life.entity(FEET.to_array(), Body::Creature(Creature::Zombie), 20);
    let mark = ElixirView {
        creatures: vec![(
            life.entities[0].id,
            Status {
                glowing: true,
                ..Status::default()
            },
        )],
        ..ElixirView::default()
    };
    let empty = crate::avatars::Cast {
        time: 6000,
        ..Default::default()
    };
    for (wall, block) in [("Hidden", Block::Stone), ("Open", Block::Air)] {
        for x in 5..=11 {
            for y in Y..=Y + 3 {
                stage.world.set(x, y, 10, block);
            }
        }
        mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
        let background = actors(stage, &empty, None, 4.)?;
        let ordinary = actors(stage, &life, None, 4.)?;
        let glow = actors(stage, &life, Some(&mark), 4.)?;
        let cleared = actors(stage, &life, Some(&ElixirView::default()), 4.)?;
        for (label, frame) in [
            ("Empty", &background),
            ("Normal", &ordinary),
            ("Spectral", &glow),
            ("Cleared", &cleared),
        ] {
            capture(&format!("{look:?}-Glow-{wall}-{label}"), frame)?;
        }
        assert_eq!(changed(&ordinary, &cleared), 0, "ordinary {wall}");
        let area = changed(&background, &ordinary);
        let line = changed(&ordinary, &glow);
        eprintln!("{look:?} {wall} subject={area} contour={line}");
        if block == Block::Stone {
            assert_eq!(area, 0);
        } else {
            assert!(area > 900);
        }
        assert!((300..4000).contains(&line), "missing or filled contour");
        let rows: Vec<_> = ordinary
            .rows()
            .zip(glow.rows())
            .map(|(a, b)| a.zip(b).any(|(left, right)| left != right))
            .collect();
        let top = rows.iter().position(|&v| v).unwrap();
        let bottom = rows.iter().rposition(|&v| v).unwrap();
        assert!(
            bottom - top > 100 && rows[top..=bottom].iter().all(|&v| v),
            "broken contour"
        );
    }
    Ok(())
}

fn airborne(stage: &mut Stage, look: Look) -> Result<()> {
    let mut flight = crate::avatars::Cast {
        time: 6000,
        ..Default::default()
    };
    let distance = 2.25;
    let background = actors(stage, &flight, None, distance)?;
    let mut count = 0;
    for stack in Formula::all()
        .flat_map(|f| [Delivery::Tipped, Delivery::Splash, Delivery::Lingering].map(|d| f.stack(d)))
        .chain([Stack::one(SPECTRAL), Stack::one(262), Stack::one(ICE_BALL)])
    {
        flight.entities.clear();
        flight.entity(
            (FEET + Vec3::Y).to_array(),
            Body::Thrown {
                item: if stack.id == 262 {
                    262
                } else {
                    projectile_body(stack).unwrap()
                },
                velocity: [0.8, 0.25, -0.25],
            },
            1,
        );
        let mut view = ElixirView::default();
        if stack.id != 262 {
            view.shots.push((flight.entities[0].id, stack));
        }
        assert!(view.valid(&flight.entities, 0, flight.time));
        let frame = actors(stage, &flight, Some(&view), distance)?;
        let key = format!("{look:?}-{}-{}-Flight", stack.id, stack.meta);
        capture(&key, &frame)?;
        assert!(changed(&frame, &background) > 80, "missing {key}");
        for (x, y, px) in frame.enumerate_pixels() {
            if px != background.get_pixel(x, y) {
                assert!(
                    x > 0 && x + 1 < frame.width() && y > 0 && y + 1 < frame.height(),
                    "clipped {key}"
                );
            }
        }
        count += 1;
    }
    assert_eq!(count, 150);
    Ok(())
}
fn inventory(stage: &mut Stage, name: &str, full: bool) -> Result<()> {
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [320, 240]);
    let entries = catalog::items();
    let mut count = 0;
    for entry in entries
        .iter()
        .filter(|e| matches!(e.stack.id, 181 | 262 | 373 | 580..=591))
    {
        let stack = entry.stack;
        let key = format!("{name}-{}-{}", stack.id, stack.meta);
        if full && item_art::sprite_item(stack.id) {
            let [x, y] = item_art::sprite_origin(stack);
            let icon = image::imageops::crop_imm(item_art::sprite_sheet(), x, y, 16, 16).to_image();
            assert!(icon.pixels().filter(|p| p[3] > 0).count() >= 16, "{key}");
            capture(&format!("{key}-Icon"), &icon)?;
        }
        for view in VIEWS {
            if !full && view != View::Model {
                continue;
            }
            let mut draw = |entry, meal| {
                output.scene(&state, |t| {
                    stage.render(
                        t,
                        entry,
                        view,
                        Controls {
                            meal,
                            ..Default::default()
                        },
                    )
                })
            };
            let frame = draw(Some(entry), None)?;
            capture(&format!("{key}-{view:?}"), &frame)?;
            assert!(
                changed(&frame, &draw(None, None)?) > 20,
                "missing {key} {view:?}"
            );
            if view == View::Hand && consumable_stack(stack) {
                let use_pose = draw(Some(entry), Some(0.5))?;
                capture(&format!("{key}-Meal"), &use_pose)?;
                assert!(changed(&frame, &use_pose) > 20, "missing serving {key}");
            }
        }
        count += 1;
    }
    assert_eq!(count, 228);
    let carrots = entries.iter().find(|e| e.stack.id == 585).unwrap();
    let mut states = 0;
    for &block in Block::ALL.iter().filter(|b| b.launch_id() == 180) {
        let frame = output.scene(&state, |target| {
            stage.render(
                target,
                Some(carrots),
                View::Model,
                Controls {
                    state: Some(block),
                    ..Default::default()
                },
            )
        })?;
        capture(&format!("{name}-Crop-{states}"), &frame)?;
        states += 1;
    }
    assert_eq!(states, 8);
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn live_alchemy_inventory_shots_and_occluded_glow() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        outline(&mut stage, look)?;
        airborne(&mut stage, look)?;
        inventory(&mut stage, look.name(), true)?;
    }
    for (name, value) in [("Bright", 245), ("Dark", 16)] {
        let mut art = Art::default();
        for pixel in art.terrain.pixels_mut() {
            for c in &mut pixel.0[..3] {
                *c = value;
            }
        }
        stage.gpu.apply_art(&stage.state.queue, &art);
        inventory(&mut stage, name, false)?;
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn glow_squid_invisibility_hides_the_body_but_leaves_crystals_and_ink() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        let mut life = crate::avatars::Cast {
            time: 18000,
            ..Default::default()
        };
        let empty = actors(&mut stage, &life, None, 4.)?;
        let at = (FEET + Vec3::Y * 0.8).to_array();
        life.entity(at, Body::Creature(Creature::GlowSquid), 10);
        let invisible = ElixirView {
            creatures: vec![(
                life.entities[0].id,
                Status {
                    invisible: true,
                    ..Default::default()
                },
            )],
            ..Default::default()
        };
        let light = stage.world.light_at([8, Y + 1, 8], 0);
        let visible = actors(&mut stage, &life, None, 4.)?;
        let hidden = actors(&mut stage, &life, Some(&invisible), 4.)?;
        life.entities[0].form = rustcraft_survival::life::Form::GlowSquid {
            dark_ticks: 94,
            ink: true,
        };
        let ink = actors(&mut stage, &life, Some(&invisible), 4.)?;
        let dim = actors(&mut stage, &life, None, 4.)?;
        life.entities[0].body = Body::Creature(Creature::Squid);
        life.entities[0].form = rustcraft_survival::life::Form::Natural;
        let ordinary = actors(&mut stage, &life, Some(&invisible), 4.)?;
        assert_eq!(stage.world.light_at([8, Y + 1, 8], 0), light);
        for (name, frame) in [
            ("Empty", &empty),
            ("Visible", &visible),
            ("Crystals", &hidden),
            ("Ink", &ink),
            ("Dim", &dim),
            ("Ordinary", &ordinary),
        ] {
            capture(&format!("GlowSquid-{look:?}-{name}"), frame)?;
        }
        assert_eq!(changed(&empty, &ordinary), 0);
        assert!(changed(&empty, &hidden) > 1);
        assert!(changed(&hidden, &ink) > 10);
        assert!(changed(&visible, &empty) > 5 * changed(&ink, &empty));
        assert!(changed(&visible, &dim) > 100);
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn mob_combat_frames() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut world = rustcraft_voxel::World::new(151);
    for x in 4..13 {
        for z in 4..15 {
            world.set(x, Y - 1, z, Block::Stone);
            for y in Y..=Y + 3 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    let feet = FEET.to_array();
    let mut live = Life::default();
    live.entity(feet, Body::Creature(Creature::Creeper), 20);
    let close = [(FEET + Vec3::Z * 2.).to_array()];
    // The target acquisition tick arms the fuse at zero, then the
    // following 26 ticks bring the warning close to detonation.
    live.tick(&mut world, &close);
    assert_eq!(
        live.visible(feet)[0].mob_signal(),
        rustcraft_survival::life::MobSignal::Fuse(0)
    );
    for _ in 0..26 {
        live.tick(&mut world, &close);
    }
    let primed = live.visible(feet).remove(0);
    assert_eq!(
        primed.mob_signal(),
        rustcraft_survival::life::MobSignal::Fuse(26)
    );
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for (i, kind) in [
            Creature::Creeper,
            Creature::Creeper,
            Creature::Spider,
            Creature::Zombie,
            Creature::Skeleton,
        ]
        .into_iter()
        .enumerate()
        {
            let mut l = crate::avatars::Cast::default();
            l.entity(feet, Body::Creature(kind), 20);
            if i == 1 {
                l.entities[0].set_powered(true);
            }
            stage.gpu.actors.clear();
            l.time = 100 + i as u64 * 40;
            let _ = actors(&mut stage, &l, None, 4.)?;
            let neutral = l.entities[0].clone();
            let normal = actors(&mut stage, &l, None, 4.)?;
            let name = format!("{}-{i}-{kind:?}", look.name());
            capture(&name, &normal)?;
            if kind == Creature::Creeper {
                // Keep the charged skin while replaying the live fuse.
                // Both forms share a body and have independent pose cues.
                let mut warning_pose = primed.clone();
                warning_pose.set_powered(neutral.powered());
                assert_eq!(warning_pose.powered(), i == 1);
                assert_eq!(
                    warning_pose.mob_signal(),
                    rustcraft_survival::life::MobSignal::Fuse(26)
                );
                l.entities[0] = warning_pose;
                l.time += 1;
                let warning = actors(&mut stage, &l, None, 4.)?;
                assert!(changed(&normal, &warning) > 100);
                capture(&format!("{name}-fuse"), &warning)?;
            } else {
                use rustcraft_survival::life::{Explorer, MobSignal};
                let mut scene = Life::default();
                scene.set_world_time(15_000);
                scene.rules.spawn_animals = false;
                scene.rules.spawn_monsters = false;
                scene.entity(feet, Body::Creature(kind), 20);
                let mut actor = Explorer::default();
                let target =
                    (FEET + Vec3::Z * if kind == Creature::Skeleton { 5. } else { 1. }).to_array();
                let mut struck = false;
                let mut drawn_frame = None;
                for _ in 0..60 {
                    scene.tick(&mut world, &[target]);
                    scene.tick_actor(&mut world, &mut actor, target, false);
                    let mut pose = scene.visible(feet).remove(0);
                    let label = match pose.mob_signal() {
                        MobSignal::Strike(2) => {
                            struck = true;
                            "strike"
                        }
                        MobSignal::Draw(12) => "draw",
                        _ => continue,
                    };
                    // Center the subject so movement alone cannot pass the comparison.
                    pose.at = feet;
                    l.entities[0] = pose;
                    l.time += 1;
                    let attack = actors(&mut stage, &l, None, 4.)?;
                    assert!(changed(&normal, &attack) > 50);
                    capture(&format!("{name}-{label}"), &attack)?;
                    if label == "draw" {
                        drawn_frame = Some(attack);
                    } else if kind != Creature::Skeleton {
                        break;
                    } else if let Some(draw) = drawn_frame.as_ref() {
                        assert!(changed(draw, &attack) > 50);
                        break;
                    } else {
                        struck = false;
                    }
                }
                assert!(struck, "{kind:?}");
            }
            // Compare identical poses so a moving limb or a flashing fuse
            // cannot make a missing hurt overlay pass.
            l.entities[0] = neutral;
            l.entities[0].health = 14;
            l.time += 1;
            let hit = actors(&mut stage, &l, None, 4.)?;
            capture(&format!("{name}-hit"), &hit)?;
            assert!(changed(&normal, &hit) > 100);
            l.time += 10;
            let recovered = actors(&mut stage, &l, None, 4.)?;
            let redder = recovered
                .pixels()
                .zip(hit.pixels())
                .filter(|(p, q)| q[0] > p[0] && q[1] < p[1] && q[2] < p[2])
                .count();
            assert!(redder > 100, "{name}: {redder} redder pixels");
        }

        use rustcraft_survival::life::{Aim, Command, Explorer};
        stage.gpu.actors.clear();
        let mut pigs = Life::default();
        pigs.time = 6000;
        pigs.rules.spawn_animals = false;
        pigs.rules.spawn_monsters = false;
        pigs.entity(feet, Body::Creature(Creature::Pig), 2);
        let mut aim = Aim {
            feet: (FEET - Vec3::Z * 2.).to_array(),
            direction: [0., -0.48, 0.877],
            slot: 0,
            hit: None,
            can_place: false,
        };
        let initial = crate::avatars::Cast {
            entities: pigs.visible(feet),
            time: pigs.time,
        };
        let normal = actors(&mut stage, &initial, None, -4.)?;
        capture(&format!("{}-pig", look.name()), &normal)?;
        let mut actor = Explorer::default();
        let mut smoke = None;
        // Follow a real hit, landing, second hit, death roll and smoke.
        for tick in 0..=46 {
            if tick == 0 || tick == 12 {
                aim.feet = (Vec3::from(pigs.entities[0].at) - Vec3::Z * 2.).to_array();
                pigs.act(&mut world, &mut actor, aim, false, Some(Command::Attack));
            }
            let scene = crate::avatars::Cast {
                time: pigs.time,
                entities: pigs
                    .visible(feet)
                    .into_iter()
                    .filter(|e| matches!(e.body, Body::Creature(Creature::Pig)))
                    .collect(),
            };
            assert_eq!(scene.entities.len(), usize::from(tick < 32));
            if tick < 32 {
                assert_eq!(scene.entities[0].health, u16::from(tick < 12));
            }
            let frame = actors(&mut stage, &scene, None, -4.)?;
            capture(&format!("{}-pig-{tick}", look.name()), &frame)?;
            if tick == 32 {
                smoke = Some(frame);
            } else if tick == 46 {
                assert!(changed(smoke.as_ref().unwrap(), &frame) > 100);
            }
            pigs.tick(&mut world, &[aim.feet]);
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn meadow_cutouts_leave_daylight_between_the_stems() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let life = crate::avatars::Cast {
        time: 6000,
        ..Default::default()
    };
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        let mut draw = |block| {
            stage.world.set(8, Y, 8, block);
            mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
            actors(&mut stage, &life, None, 8.)
        };
        let ground = draw(Block::Air)?;
        for block in [
            Block::FireflyBush,
            Block::CactusFlower,
            Block::ShortDryGrass,
        ] {
            let plant = draw(block)?;
            // At eight blocks each diagonal projects to a roughly 44 px
            // square. A filled quad hides more than 1,800 ground pixels.
            let painted = changed(&ground, &plant);
            assert!(
                (80..1650).contains(&painted),
                "{look:?} {block:?}: {painted}"
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn fireflies_move_only_in_the_dark() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    stage.world.set(8, Y, 8, Block::FireflyBush);
    mesh(&stage.state, &stage.world, &mut stage.gpu.columns);
    let mut life = crate::avatars::Cast::default();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for start in [6000, 18000] {
            // Hold terrain, light and camera fixed. The control omits only
            // the source from the live world, keeping the GPU bush intact.
            stage.gpu.actors.clear();
            stage.world.set(8, Y, 8, Block::Air);
            let mut controls = Vec::new();
            for t in [start + 72, start + 80] {
                life.time = t;
                controls.push(actors(&mut stage, &life, None, 8.)?);
            }
            stage.world.set(8, Y, 8, Block::FireflyBush);
            stage.gpu.actors.clear();
            for t in (start..start + 72).step_by(8) {
                life.time = t;
                actors(&mut stage, &life, None, 8.)?;
            }
            let mut masks = Vec::new();
            for (time, control) in [start + 72, start + 80].into_iter().zip(controls) {
                life.time = time;
                let active = actors(&mut stage, &life, None, 8.)?;
                let mask: Vec<_> = active
                    .pixels()
                    .zip(control.pixels())
                    .enumerate()
                    .filter_map(|(i, (a, b))| (a != b && a[0] > 180 && a[1] > a[2]).then_some(i))
                    .collect();
                eprintln!("{look:?} {time} firefly pixels {}", mask.len());
                if start == 6000 {
                    assert_eq!(changed(&active, &control), 0);
                } else {
                    assert!(mask.len() >= 8);
                }
                masks.push(mask);
                for (name, frame) in [("control", &control), ("active", &active)] {
                    capture(&format!("Fireflies-{look:?}-{time}-{name}"), frame)?;
                }
            }
            if start == 18000 {
                assert_ne!(masks[0], masks[1]);
            }
        }
    }
    Ok(())
}
