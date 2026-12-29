use super::*;
mod bees;
mod companions;
mod cubes;
mod gallery;
mod glow;
mod guards;
mod hatchlings;
mod spells;
use crate::avatars::CreatureModel;
use std::collections::HashSet;

use super::coverage::variants;

fn preview(key: &str, options: &str) -> Result<Display> {
    Display::parse(
        key,
        &options
            .split_whitespace()
            .map(OsString::from)
            .collect::<Vec<_>>(),
    )
}

#[test]
fn actor_keys_cover_the_live_mesh_variants_and_projectile_paths() -> Result<()> {
    let list = listing();
    let mobs = Creature::ALL.len() + 4; // Special skins and the encounter dragon.
    let shots = Projectile::ALL.len() + 1; // The moving Eye is an encounter actor.
    assert_eq!(list["mobs"].as_array().unwrap().len(), mobs);
    assert_eq!(list["projectiles"].as_array().unwrap().len(), shots);
    let mut keys = HashSet::new();
    for actor in Actor::all() {
        assert!(keys.insert(actor.key()));
        assert_eq!(Actor::parse(&actor.key())?, actor);
        if let Actor::Mob(Mob::Creature { kind, look, .. }) = actor {
            if look.preset == Preset::Powered {
                assert_eq!(actor.name(), "ChargedCreeper");
            } else if look.preset == Preset::Saddled {
                assert_eq!(actor.name(), "SaddledPig");
            } else if actor.infected() {
                assert_eq!(actor.name(), "ZombieVillager");
            } else {
                assert_eq!(serde_json::to_value(kind)?, actor.name());
            }
        }
    }
    assert_eq!(keys.len(), mobs + shots);
    let cases = variants();
    let samples = cases.len();
    assert!(samples >= 950, "lost coverage in the mixed fixture");
    let mut models = HashSet::new();
    let mut projectiles = HashSet::new();
    for actor in cases {
        let (life, view) = actor.at_origin(73, 0);
        let mut mesh = Vec::new();
        match actor {
            Actor::Mob(_) => {
                let entity = &life.entities[0];
                assert!(
                    models.insert(CreatureModel::of(entity).unwrap()),
                    "{actor:?}"
                );
                crate::avatars::append_entity(&mut mesh, entity, false);
            }
            Actor::Projectile(p) => {
                let entity = &life.entities[0];
                assert_eq!(Projectile::parse(p.name()), Some(p));
                assert!(projectiles.insert(serde_json::to_string(&entity.body)?));
                assert!(CreatureModel::of(entity).is_none());
                crate::avatars::append_entity(&mut mesh, entity, false);
            }
            Actor::Dragon | Actor::Eye => {
                assert!(life.entities.is_empty());
                assert_eq!(view.dragon.is_some(), actor == Actor::Dragon);
                assert_eq!(view.eyes.len(), usize::from(actor == Actor::Eye));
                if let Some(dragon) = &view.dragon {
                    assert_eq!(dragon.crystals, 0);
                    assert!(dragon.beam(73).is_none());
                }
                crate::ending::mesh_with_style(&mut mesh, &view, 73, false);
            }
        }
        assert!(
            !mesh.is_empty() && mesh.iter().all(|v| Vec3::from(v.pos).is_finite()),
            "{actor:?}"
        );
    }
    for kind in [Creature::Pillager, Creature::Vindicator] {
        for rank in [0, 1] {
            assert!(models.contains(&CreatureModel::Adult(kind, rank)));
        }
    }
    assert_eq!(projectiles.len(), Projectile::ALL.len());
    // No conventional mesh for the Dragon or Eye.
    assert_eq!(models.len() + projectiles.len() + 2, samples);
    Ok(())
}

#[test]
fn rainbow_wool_scrubs_the_whole_cycle_and_exports_the_physical_dye() -> Result<()> {
    let catalog = listing();
    let row = catalog["mobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Sheep")
        .unwrap();
    assert_eq!(row["rainbow_frames"], 400);
    for age in ["", "young"] {
        for frame in [399, 0, 125, 399] {
            let display = preview(
                "mob:Sheep",
                &format!("{age} dye 14 shorn jeb_ frame {frame}"),
            )?;
            assert_eq!(display.frames(), 400);
            let life = display.actor.at_origin(3, frame).0;
            assert_eq!(
                life.entities[0].form,
                Form::Wool {
                    dye: 14,
                    shorn: true
                }
            );
            assert_eq!(life.entities[0].rainbow_wool_tick(), Some(frame));
            assert!(display.actor.snippet().contains("Sheep dye 14 shorn jeb_"));
        }
    }
    for bad in ["frame 399", "jeb_ frame 400", "jeb_ jeb_", "Jeb_"] {
        assert!(preview("mob:Sheep", bad).is_err());
    }
    assert!(preview("mob:Cow", "jeb_").is_err());
    Ok(())
}

#[test]
fn shulker_previews_round_trip_the_attachment_and_opening() -> Result<()> {
    let catalog = listing();
    let row = catalog["mobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "Shulker")
        .unwrap();
    assert_eq!(row["young"], false);
    assert_eq!(row["appearances"].as_array().unwrap().len(), 12);
    assert_eq!(row["shell_dyes"].as_array().unwrap().len(), 16);
    for (face, support) in SUPPORTS.iter().enumerate() {
        for option in ["", " open"] {
            for dye in 0..16 {
                let spec = format!("{support}{option} dye {dye}");
                let display = preview("mob:Shulker", &spec)?;
                let life = display.actor.at_origin(3, 0).0;
                assert_eq!(
                    life.entities[0].form.shell(),
                    ShulkerShell {
                        face: face as u8,
                        open: !option.is_empty(),
                        dye: Some(dye)
                    }
                );
                assert!(
                    display
                        .actor
                        .snippet()
                        .starts_with(&format!("mob fern Shulker {spec}\n"))
                );
            }
            let display = preview("mob:Shulker", &format!("{support}{option}"))?;
            let life = display.actor.at_origin(3, 0).0;
            assert_eq!(
                life.entities[0].form.shell(),
                ShulkerShell {
                    face: face as u8,
                    open: !option.is_empty(),
                    dye: None
                }
            );
            assert!(
                display
                    .actor
                    .snippet()
                    .starts_with(&format!("mob fern Shulker {support}{option}\n"))
            );
        }
    }
    for bad in [
        "young",
        "open open",
        "west north",
        "top",
        "walk",
        "dye 16",
        "dye -1",
        "dye 0 dye 2",
        "dye",
    ] {
        assert!(preview("mob:Shulker", bad).is_err());
    }
    let shot = preview("projectile:ShulkerBullet", "frame 7")?;
    assert_eq!(shot.pose_tick(6000), 6007);
    assert!(matches!(
        shot.actor.at_origin(3, 0).0.entities[0].body,
        Body::ShulkerBullet { .. }
    ));
    Ok(())
}

#[test]
fn actor_options_preserve_valid_forms_and_reject_unknown_combinations() -> Result<()> {
    let view = preview(
        "mob:Sheep",
        "side dye 14 field young night shorn frame 79 walk",
    )?;
    assert_eq!(
        view.actor,
        Actor::Mob(Mob::parse("Sheep shorn dye 14", true)?)
    );
    assert_eq!(view.frame, 79);
    let iso = preview("mob:Wolf", "frame 5 iso")?;
    assert_eq!(iso, preview("mob:Wolf", "iso frame 5")?);
    assert!(iso.parallel && iso.frame == 5);
    assert!(!view.parallel);
    assert!(view.walk && view.field && view.night);
    let body = |actor: Actor| actor.at_origin(73, 0).0.entities.swap_remove(0).body;
    assert!(matches!(body(view.actor), Body::Young(Creature::Sheep)));
    let pig = preview("mob:SaddledPig", "walk")?
        .actor
        .at_origin(73, 0)
        .0
        .entities
        .remove(0);
    assert!(matches!(pig.body, Body::Creature(Creature::Pig)) && pig.saddled());
    let creeper = preview("mob:ChargedCreeper", "front")?
        .actor
        .at_origin(73, 0)
        .0
        .entities
        .remove(0);
    assert!(matches!(creeper.body, Body::Creature(Creature::Creeper)) && creeper.powered());
    assert!(matches!(
        body(preview("projectile:Arrow", "")?.actor),
        Body::Thrown { item: 262, .. }
    ));
    assert!(matches!(
        body(preview("projectile:SkeletonArrow", "")?.actor),
        Body::Missile { arrow: true, .. }
    ));
    assert!(matches!(
        body(preview("projectile:GolemSnowball", "")?.actor),
        Body::Missile { arrow: false, .. }
    ));
    assert_eq!(preview("mob:Dragon", "side frame 32")?.actor, Actor::Dragon);
    assert_eq!(preview("projectile:Eye", "field")?.actor, Actor::Eye);
    for (key, options) in [
        ("mob:Sheep", "dye -1"),
        ("mob:Sheep", "dye 16"),
        ("mob:Sheep", "dye"),
        ("mob:Sheep", "shorn shorn"),
        ("mob:Sheep", "young young"),
        ("mob:Sheep", "dye 0 dye 0"),
        ("mob:Wolf", "shorn"),
        ("mob:Wolf", "iso iso"),
        ("mob:Wolf", "front iso"),
        ("mob:Wolf", "iso back"),
        ("mob:Blaze", "dye 1"),
        ("mob:Slime", "walk"),
        ("mob:MagmaCube", "walk"),
        ("mob:SulfurCube", "walk"),
        ("mob:SulfurCube", "young walk"),
        ("mob:SulfurCube", "carrying Tnt walk"),
        ("mob:SaddledPig", "young"),
        ("mob:ChargedCreeper", "young"),
        ("mob:Dragon", "young"),
        ("mob:Dragon", "walk"),
        ("mob:Dragon", "shorn"),
        ("mob:Eye", ""),
        ("projectile:Dragon", ""),
        ("projectile:Eye", "dye 2"),
        ("mob:Wrong", ""),
        ("projectile:Egg", "young"),
        ("projectile:Splash", "shorn"),
        ("projectile:Egg", "dye 0"),
        ("projectile:Pearl", "front back"),
        ("projectile:Egg", "walk"),
        ("projectile:Egg", "field field"),
        ("projectile:Arrow", "frame 80"),
        ("projectile:Unknown", ""),
        ("mob:Sheep", "frame 1 frame 2"),
    ] {
        assert!(preview(key, options).is_err(), "{key} {options}");
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn drowned_shell_remains_visible_through_a_throw_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let output = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS");
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for age in ["", "young"] {
            for arm in ["", "left"] {
                for pose in ["weapon Bare", "throw frame 12", "throw frame 34"] {
                    let options = format!("{age} {arm} {pose} front");
                    let plain = preview("mob:Drowned", &options)?.image(&mut stage)?;
                    let shell =
                        preview("mob:Drowned", &format!("{options} shell"))?.image(&mut stage)?;
                    let changed = plain
                        .pixels()
                        .zip(shell.pixels())
                        .filter(|(a, b)| a != b)
                        .count();
                    assert!(
                        changed > 30,
                        "missing shell on {look:?} {options}: {changed} pixels"
                    );
                    if let Some(dir) = &output {
                        shell.save(std::path::Path::new(dir).join(format!(
                            "{look:?}-Drowned-{}.png",
                            options.replace(' ', "-")
                        )))?;
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn rainbow_wool_changes_visible_fleece_and_clipped_adult_stubble_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for form in ["shorn", "young shorn"] {
            let neutral = preview("mob:Sheep", &format!("{form} side"))?.image(&mut stage)?;
            let bg = neutral[(0, 0)];
            let visible = neutral.pixels().filter(|&&p| p != bg).count();
            let mut swatches = HashSet::new();
            for dye in 0..16 {
                let dyed =
                    preview("mob:Sheep", &format!("{form} dye {dye} side"))?.image(&mut stage)?;
                let mut flecks = Vec::new();
                for (a, b) in neutral.pixels().zip(dyed.pixels()) {
                    if a != b {
                        assert_eq!(a[3], b[3]);
                        assert_ne!(*a, bg);
                        assert_ne!(*b, bg);
                        flecks.push(*b);
                    }
                }
                if form == "young shorn" || dye == 0 {
                    assert!(flecks.is_empty());
                } else {
                    assert!(flecks.len() > 40 && flecks.len() * 10 < visible);
                    assert!(swatches.insert(flecks), "duplicate dye {dye} in {look:?}");
                }
            }
        }
        for form in ["", "young", "shorn", "young shorn"] {
            let mut display = preview("mob:Sheep", &format!("{form} jeb_ dye 14 side"))?;
            let white = display.image(&mut stage)?;
            display.frame = 375;
            let black = display.image(&mut stage)?;
            let changed = white
                .pixels()
                .zip(black.pixels())
                .filter(|(a, b)| a[0].saturating_sub(b[0]) > 30)
                .count();
            if form == "young shorn" {
                assert_eq!(white, black);
            } else {
                assert!(changed > 40, "{look:?} {form}: {changed} lighter pixels");
            }
            display.frame = 0;
            assert!(display.image(&mut stage)? == white);
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn actor_images_are_visible_uncropped_repeatable_and_safe_to_save() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut classic = Vec::new();
    let zombie = Display::new(Actor::Mob(Mob::new(Creature::Zombie)));
    let reference = zombie.image(&mut stage)?;
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        let mut adult_area = 0;
        for (i, actor) in variants().into_iter().enumerate() {
            let canvas = Display::new(actor).image(&mut stage)?;
            let mut hash = DefaultHasher::new();
            canvas.as_raw().hash(&mut hash);
            if look == Look::Classic {
                classic.push(hash.finish());
            } else {
                assert_ne!(classic[i], hash.finish(), "unchanged {actor:?}");
            }
            let coverage = |canvas: &image::RgbaImage, angle: &str| {
                let bg = canvas[(0, 0)];
                let (w, h) = canvas.dimensions();
                let mut visible = 0;
                for (x, y, pixel) in canvas.enumerate_pixels() {
                    if *pixel != bg {
                        visible += 1;
                        assert!(
                            x > 0 && x < w - 1 && y > 0 && y < h - 1,
                            "cropped {actor:?} in {look:?} at {angle}"
                        );
                    }
                }
                assert!(visible > 500, "empty {actor:?} in {look:?} at {angle}");
                visible
            };
            let visible = coverage(&canvas, "angle");
            if let Actor::Mob(Mob::Creature {
                kind: Creature::Villager | Creature::Zombie,
                young,
                look:
                    Appearance {
                        form: Form::Infected(outfit) | Form::Villager { outfit, .. },
                        ..
                    },
            }) = actor
                && (actor.infected()
                    || matches!(
                        actor,
                        Actor::Mob(Mob::Creature {
                            kind: Creature::Villager,
                            ..
                        })
                    ))
                && let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS")
            {
                let variant = if young {
                    "Baby"
                } else {
                    outfit.profession.name()
                };
                let prefix = if actor.infected() { "Zombie-" } else { "" };
                let filename = format!("{prefix}{look:?}-{variant}-{}.png", outfit.origin.name());
                canvas.save(Path::new(&dir).join(filename))?;
            }
            if Actor::all().any(|a| a == actor) {
                let mut iso = Display::new(actor);
                iso.preset(display::angles(actor)[4].1);
                coverage(&iso.image(&mut stage)?, "iso");
            }
            if display::Exercise::Hop.supports(actor) {
                let mut hop = Display::new(actor);
                hop.exercise = Some(display::Exercise::Hop);
                hop.frame = 5;
                let ascent = hop.image(&mut stage)?;
                coverage(&ascent, "hop");
                assert!(canvas != ascent, "no jump {actor:?} in {look:?}");
                hop.frame = 0;
                let _ = hop.image(&mut stage)?;
                hop.frame = 5;
                assert!(ascent == hop.image(&mut stage)?, "unstable hop {actor:?}");
            }
            if actor.walks() && Actor::all().any(|a| a == actor) {
                let mut display = Display::new(actor);
                display.walk = true;
                display.frame = 5;
                let stride = display.image(&mut stage)?;
                assert!(canvas != stride, "no stride {actor:?} in {look:?}");
                display.frame += 20;
                let next = display.image(&mut stage)?;
                // Rehearsed walks also sample the live gaze and tail. Those
                // tracks can continue across a full 20-frame stride.
                if !display::Exercise::Watch.supports(actor) {
                    assert!(stride == next, "unstable stride {actor:?}");
                }
                display.frame -= 20;
                assert!(
                    stride == display.image(&mut stage)?,
                    "unstable seek {actor:?}"
                );
            }
            if let Actor::Mob(Mob::Creature {
                kind: Creature::Sheep,
                young,
                look:
                    Appearance {
                        form:
                            Form::Wool {
                                dye: 0,
                                shorn: false,
                            },
                        preset: Preset::Plain,
                    },
            }) = actor
            {
                if young {
                    assert!(
                        visible < adult_area / 2,
                        "lamb auto-zoomed to the size of an adult"
                    );
                } else {
                    adult_area = visible;
                }
            }
        }
        let mut dragon = preview("mob:Dragon", "front frame 6")?;
        let up = dragon.image(&mut stage)?;
        let reference = dragon.stage(&mut stage);
        for frame in 0..display::FRAMES {
            dragon.frame = frame;
            let pose = dragon.stage(&mut stage);
            assert_eq!(pose.center, reference.center);
            assert_eq!(pose.radius, reference.radius);
            let (_, view) = dragon.actor.at_origin(73, frame);
            let mut mesh = Vec::new();
            crate::ending::mesh_with_style(&mut mesh, &view, 73, look == Look::Storybook);
            assert!(
                mesh.iter()
                    .all(|v| Vec3::from(v.pos).length() < pose.radius)
            );
        }
        dragon.frame = 19;
        assert!(up != dragon.image(&mut stage)?, "wings did not move");
        preview("projectile:Eye", "")?.image(&mut stage)?;
        dragon.frame = 6;
        dragon.preset(display::angles(Actor::Dragon)[1].1);
        assert_eq!(dragon.frame, 6);
        assert!(up == dragon.image(&mut stage)?, "unstable wing pose");
        let actor = preview("mob:Sheep", "young dye 4 walk frame 13 side field")?;
        let sample = actor.image(&mut stage)?;
        assert_eq!(sample.dimensions(), display::SIZE.into());
        let mut other = actor;
        other.frame = 3;
        assert!(
            sample != other.image(&mut stage)?,
            "walking pose did not change"
        );
        other = actor;
        other.night = true;
        assert!(
            sample != other.image(&mut stage)?,
            "night lighting did not change"
        );
        preview("projectile:Egg", "")?.image(&mut stage)?;
        assert!(sample == actor.image(&mut stage)?, "seek changed the frame");
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("actor 13.png");
        save(&mut stage, actor, &path)?;
        assert!(save(&mut stage, other, &path).is_err());
        assert!(
            sample == image::open(&path)?.to_rgba8(),
            "existing preview changed"
        );
        assert!(save(&mut stage, actor, &temp.path().join("bad.jpg")).is_err());
    }
    // Changing back must restore the previous mesh even on a warm stage.
    stage.gpu.apply_art(&stage.state.queue, &Art::default());
    assert!(reference == zombie.image(&mut stage)?);
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn actor_window_browses_mobs_and_projectiles() -> Result<()> {
    use egui::{Event, Key, Modifiers};
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut studio = ui::Studio::new(&ctx, state.clone(), &Art::default(), None);
    studio.open_actors();
    let mut draw = |size, events: Vec<Event>| {
        export::Readback::new(&state, size).paint(&ctx, &state, |ctx| {
            ctx.input_mut(|i| i.events.extend(events.clone()));
            studio.show(ctx);
        })
    };
    let key = |key, modifiers| {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }]
    };
    let save = |image: &image::RgbaImage, name: &str| -> Result<()> {
        if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
            let mut file = std::fs::File::create_new(PathBuf::from(dir).join(name))?;
            image.write_to(&mut file, image::ImageFormat::Png)?;
        }
        Ok(())
    };
    let full = [1280, 800];
    let small = [896, 630];
    draw(full, vec![])?;
    let sheep = draw(full, vec![])?;
    save(&sheep, "actors.png")?;
    draw(full, key(Key::Num3, Modifiers::NONE))?;
    let side = draw(full, vec![])?;
    let center =
        |img: &image::RgbaImage| image::imageops::crop_imm(img, 390, 100, 490, 390).to_image();
    assert!(center(&sheep) != center(&side), "view did not change");
    draw(full, key(Key::Num5, Modifiers::NONE))?;
    let iso = draw(full, vec![])?;
    save(&iso, "actors-iso.png")?;
    assert!(center(&iso) != center(&side) && center(&iso) != center(&sheep));
    draw(full, key(Key::R, Modifiers::NONE))?;
    assert!(
        center(&sheep) == center(&draw(full, vec![])?),
        "reset did not restore the view"
    );
    draw(small, vec![])?;
    save(&draw(small, vec![])?, "actors-small.png")?;
    draw(full, key(Key::F, Modifiers::COMMAND))?;
    draw(full, vec![Event::Text("projectile:Egg".into())])?;
    let egg = draw(full, vec![])?;
    save(&egg, "projectile.png")?;
    assert!(
        center(&sheep) != center(&egg),
        "search did not change the model"
    );
    for (query, file) in [("mob:Dragon", "dragon.png"), ("projectile:Eye", "eye.png")] {
        draw(full, key(Key::Escape, Modifiers::NONE))?;
        draw(full, key(Key::F, Modifiers::COMMAND))?;
        draw(full, vec![Event::Text(query.into())])?;
        let image = draw(full, vec![])?;
        assert!(center(&image) != center(&egg));
        save(&image, file)?;
    }
    Ok(())
}

#[test]
fn all_copy_shot_examples_use_the_shared_language() -> Result<()> {
    for actor in variants() {
        let shot = actor.shot();
        assert!(shot.contains(&actor.snippet()));
        cinema::parse_example(&shot).with_context(|| format!("{actor:?}"))?;
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn opening_an_actor_in_scripts_respects_unsaved_edits() -> Result<()> {
    use egui::{Event, Modifiers, PointerButton, Pos2, Rect, Shape};
    let state = export::headless(&WgpuConfiguration::default())?;
    let ctx = egui::Context::default();
    let mut studio = ui::Studio::new(&ctx, state, &Art::default(), None);
    ctx.style_mut(|style| style.animation_time = 0.);
    // Find buttons by their rendered text so the test follows layout changes.
    type Labels = Vec<(String, Pos2)>;
    let clock = std::time::Instant::now();
    let mut frame = |events| -> Labels {
        let raw = egui::RawInput {
            time: Some(clock.elapsed().as_secs_f64()),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280., 800.))),
            events,
            ..Default::default()
        };
        ctx.run(raw, |ctx| studio.show(ctx))
            .shapes
            .into_iter()
            .filter_map(|s| {
                if let Shape::Text(t) = s.shape {
                    Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5))
                } else {
                    None
                }
            })
            .collect()
    };
    let click = |frame: &mut dyn FnMut(Vec<Event>) -> Labels, label: &str| -> Result<()> {
        frame(vec![]);
        let labels = frame(vec![]);
        let pos = labels
            .iter()
            .find(|(text, _)| text == label || (label == "film 1" && text.starts_with(label)))
            .map(|(_, pos)| *pos)
            .with_context(|| format!("Cannot find {label}"))?;
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        Ok(())
    };
    for label in ["Actors", "Young", "Shorn", "Open in Scripts", "film 1"] {
        click(&mut frame, label)?;
    }
    assert!(
        frame(vec![])
            .iter()
            .any(|(s, _)| s.contains("young fern Sheep shorn"))
    );
    frame(vec![Event::Text("draft-kept".into())]);
    assert!(frame(vec![]).iter().any(|(s, _)| s.contains("draft-kept")));
    for label in [
        "Items",
        "Actors",
        "Projectiles",
        "Egg",
        "Open in Scripts",
        "Keep editing",
    ] {
        click(&mut frame, label)?;
    }
    assert!(frame(vec![]).iter().any(|(s, _)| s.contains("draft-kept")));
    for label in ["Actors", "Open in Scripts", "Discard and open"] {
        click(&mut frame, label)?;
    }
    let final_text = frame(vec![]);
    assert!(
        final_text
            .iter()
            .any(|(s, _)| s.contains("projectile orb Egg"))
    );
    assert!(!final_text.iter().any(|(s, _)| s.contains("draft-kept")));
    // Switching groups selects the first row. Prev wraps to the encounter
    // model at the end of each list, even when the last selection was offscreen.
    for (group, source) in [
        ("Mobs", "mob D Dragon"),
        ("Projectiles", "projectile E Eye"),
    ] {
        for label in ["Actors", group, "Prev", "Open in Scripts"] {
            click(&mut frame, label)?;
        }
        if frame(vec![]).iter().any(|(s, _)| s == "Discard and open") {
            click(&mut frame, "Discard and open")?;
        }
        assert!(
            frame(vec![]).iter().any(|(s, _)| s.contains(source)),
            "{source}"
        );
        // Optional wall-clock rehearsal. Drive the real editor buttons and
        // wait for each rendered frame label, including on an uncached take.
        if std::env::var_os("RUSTCRAFT_ACTOR_PLAYBACK").is_some() {
            use std::time::{Duration, Instant};
            let wait_for =
                |draw: &mut dyn FnMut(Vec<Event>) -> Labels, needle: &str| -> Result<()> {
                    let until = Instant::now() + Duration::from_secs(30);
                    while Instant::now() < until {
                        if draw(vec![]).iter().any(|(s, _)| s.starts_with(needle)) {
                            return Ok(());
                        }
                        std::thread::sleep(Duration::from_millis(2));
                    }
                    bail!("Preview timed out waiting for {needle}");
                };
            wait_for(&mut frame, "FOV ")?;
            for prepared in [false, true] {
                if prepared {
                    click(&mut frame, "Start")?;
                    wait_for(&mut frame, "FOV ")?;
                    let prepare = Instant::now();
                    click(&mut frame, "Prepare")?;
                    wait_for(&mut frame, "Prepared")?;
                    eprintln!("{source} prepare {:.3}s", prepare.elapsed().as_secs_f64());
                }
                click(&mut frame, "▶  Play")?;
                // Play requests the first frame immediately. Measure the
                // intervals between subsequent frame presentations.
                wait_for(&mut frame, "Study  ·  frame 1 /")?;
                let start = Instant::now();
                for n in 2..60 {
                    wait_for(&mut frame, &format!("Study  ·  frame {n} /"))?;
                }
                let elapsed = start.elapsed().as_secs_f64();
                eprintln!(
                    "{source} prepared={prepared} actual {:.2} fps for 58 presented intervals in {elapsed:.3}s",
                    58. / elapsed
                );
                click(&mut frame, "Pause")?;
            }
        }
    }
    Ok(())
}

#[test]
fn villager_jobs_round_trip_and_sold_out_stock_does_not_duplicate_models() -> Result<()> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let list = listing();
    for (name, infected) in [("Villager", false), ("ZombieVillager", true)] {
        let key = format!("mob:{name}");
        let entry = list["mobs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["name"] == name)
            .unwrap();
        assert_eq!(entry["biomes"], serde_json::to_value(Origin::ALL)?);
        assert_eq!(entry["professions"], serde_json::to_value(Profession::ALL)?);
        let mut unique = HashSet::new();
        for &origin in Origin::ALL {
            for profession in Profession::ALL.iter().copied().map(Some).chain([None]) {
                let mut options = format!("biome {}", origin.name());
                if let Some(job) = profession {
                    options.push_str(&format!(" job {}", job.name()));
                } else {
                    options.push_str(" young");
                }
                let actor = preview(&key, &options)?.actor;
                assert_eq!(
                    preview(&key, &format!("{options} curing")).is_ok(),
                    infected
                );
                let (life, _) = actor.at_origin(73, 0);
                let mut e = life.entities[0].clone();
                let look = Outfit {
                    origin,
                    profession: profession.unwrap_or(Profession::Unemployed),
                };
                assert_eq!(
                    if infected {
                        e.zombie_villager()
                    } else {
                        e.villager()
                    },
                    Some(look)
                );
                assert_eq!(
                    e.form,
                    if infected {
                        Form::Infected(look)
                    } else {
                        Form::Villager {
                            outfit: look,
                            exhausted: false,
                        }
                    }
                );
                assert_eq!(matches!(e.body, Body::Young(_)), profession.is_none());
                let before = CreatureModel::of(&e).unwrap();
                e.form = if infected {
                    Form::Transforming
                } else {
                    Form::Villager {
                        outfit: look,
                        exhausted: true,
                    }
                };
                assert_eq!(CreatureModel::of(&e) == Some(before), !infected);
                for ornate in [false, true] {
                    let mut mesh = Vec::new();
                    before.append_with_style(&mut mesh, [0.; 3], ornate);
                    let mut digest = DefaultHasher::new();
                    bytemuck::cast_slice::<_, u8>(&mesh).hash(&mut digest);
                    assert!(unique.insert(digest.finish()), "{look:?} {ornate}");
                }
                let snippet = actor.snippet();
                let text = snippet.lines().next().unwrap();
                let (prefix, spec) = text.split_once(" fern ").unwrap();
                assert_eq!(Actor::Mob(Mob::parse(spec, prefix == "young")?), actor);
            }
        }
        assert_eq!(unique.len(), 224);
        for malformed in [
            "job",
            "biome",
            "biome Tundra",
            "biome Plains biome Plains",
            "job Scout",
            "job Cleric job Butcher",
            "young job Farmer",
            "shorn",
            "dye 5",
        ] {
            assert!(preview(&key, malformed).is_err(), "{malformed}");
        }
    }
    assert!(preview("mob:ZombieVillager", "curing curing").is_err());
    assert!(preview("mob:Zombie", "curing").is_err());
    assert!(preview("mob:Sheep", "job Farmer").is_err());
    Ok(())
}

#[test]
fn worn_helmets_replace_job_hats_and_child_pompoms_in_both_looks() {
    use rustcraft_survival::life::villagers::{Origin, Outfit, Profession};
    for &origin in Origin::ALL {
        for (young, profession) in std::iter::once((true, Profession::Unemployed))
            .chain(Profession::ALL.iter().map(|&job| (false, job)))
        {
            let outfit = Outfit { origin, profession }.code();
            let body = CreatureModel::Helmeted { outfit, young };
            let scale = if young { 64. } else { 32. };
            for ornate in [false, true] {
                let mut mesh = Vec::new();
                body.append_with_style(&mut mesh, [0.; 3], ornate);
                // Highest point after removing a regional or work hat is
                // the crown at 55 units plus subpixel cloth separation.
                assert!(
                    mesh.iter()
                        .all(|v| (0.0..55.25).contains(&(v.pos[1] * scale))),
                    "{origin:?} {profession:?}"
                );
                mesh.clear();
                CreatureModel::equipment(306, young, None, false)
                    .append_with_style(&mut mesh, [0.; 3], ornate);
                assert!(mesh.iter().any(|v| v.pos[1] * scale > 57.));
            }
        }
    }
}

mod aquatic;
mod equestrian;

#[test]
fn shooting_turntable_scrubs_complete_hard_cycles_for_every_archer() {
    use rustcraft_survival::life::MobSignal::*;
    for key in ["mob:Skeleton", "mob:Bogged", "mob:Stray"] {
        for conflict in ["shoot", "walk", "swim", "young"] {
            assert!(Display::parse(key, &["shoot".into(), conflict.into()]).is_err());
            assert!(Display::parse(key, &[conflict.into(), "shoot".into()]).is_err());
        }
        let mut d = Display::parse(key, &["side".into(), "shoot".into()]).unwrap();
        assert!(d.fixed_angle());
        assert!(d.actor.walks());
        for frame in (0..80).rev() {
            d.frame = frame;
            assert_eq!(d.pose_tick(123), 123 + u64::from(frame));
            let (mut life, _) = d.actor.at_origin(64, frame);
            d.archery(&mut life, Vec3::ZERO);
            let e = &life.entities[0];
            let period = if key == "mob:Bogged" { 70 } else { 40 };
            assert_eq!(d.frames(), if period == 70 { 70 } else { 80 });
            // Looping must produce identical poses and releases after
            // the seam, even when a frame is requested out of order.
            let mut next = d;
            next.frame += d.frames();
            let (mut replay, _) = d.actor.at_origin(64, next.frame);
            next.archery(&mut replay, Vec3::ZERO);
            let copy = &replay.entities[0];
            assert_eq!(
                (copy.mob_signal(), copy.aim_yaw(), copy.aim_pitch()),
                (e.mob_signal(), e.aim_yaw(), e.aim_pitch())
            );
            assert_eq!(
                life.entities.get(1).and_then(|e| e.arrow_sample()),
                replay.entities.get(1).and_then(|e| e.arrow_sample())
            );
            let expected = match (frame % period) as u8 {
                n @ 10..=29 => Draw(n - 10),
                n @ 30..=37 => Strike(n - 30),
                _ => Rest,
            };
            assert_eq!(e.mob_signal(), expected);
            assert!(e.aim_yaw().is_some() && e.aim_pitch().is_some());
            assert_eq!(
                life.entities.len(),
                if matches!(expected, Strike(0..=1)) {
                    2
                } else {
                    1
                }
            );
            if expected == Strike(0) {
                let shot = &life.entities[1];
                assert_eq!(shot.at, [0., 1.64, 0.]);
                let (velocity, age) = shot.arrow_sample().unwrap();
                assert_eq!(age, 0);
                assert!((Vec3::from(velocity).length() - 1.6).abs() < 0.001);
                assert_eq!(velocity[1] > 0., frame == 30);
                assert!(velocity[2] < -1.4);
            } else if expected == Strike(1) {
                let mut release = d;
                release.frame -= 1;
                let (mut fired, _) = d.actor.at_origin(64, release.frame);
                release.archery(&mut fired, Vec3::ZERO);
                let (v, _) = fired.entities[1].arrow_sample().unwrap();
                let shot = &life.entities[1];
                let (next, age) = shot.arrow_sample().unwrap();
                assert_eq!(age, 1);
                assert_eq!(shot.at, [v[0], 1.64 + v[1], v[2]]);
                assert_eq!(next, [v[0] * 0.99, v[1] * 0.99 - 0.05, v[2] * 0.99]);
            }
            for ornate in [false, true] {
                let mut mesh = vec![];
                crate::avatars::append_entity(&mut mesh, e, ornate);
                assert!(mesh.iter().any(|v| v.tile & 255 == 73));
                assert!(mesh.iter().all(|v| Vec3::from(v.pos).is_finite()));
            }
        }
    }
    assert!(Display::parse("mob:Pig", &["shoot".into()]).is_err());
}

#[test]
fn pasture_preview_scrubs_full_cycles_and_rejects_conflicts() -> Result<()> {
    use rustcraft_survival::life::MobSignal::*;
    for (key, pig) in [
        ("mob:Pig", true),
        ("mob:SaddledPig", true),
        ("mob:Creeper", false),
        ("mob:ChargedCreeper", false),
    ] {
        for exercise in display::Exercise::ALL {
            let name = exercise.key();
            let valid = match name {
                "watch" => true,
                "tempt" | "flee" => pig,
                "prime" | "cancel" => !pig,
                _ => false,
            };
            assert_eq!(preview(key, name).is_ok(), valid);
            if !valid {
                continue;
            }
            for conflict in ["walk", "shoot", "swim", name] {
                assert!(preview(key, &format!("{conflict} {name}")).is_err());
                assert!(preview(key, &format!("{name} {conflict}")).is_err());
            }
            let mut d = preview(key, name)?;
            assert!(d.fixed_angle() && d.actor.walks());
            assert_eq!(d.frames(), 80);
            for frame in (0..80).rev() {
                d.frame = frame;
                let (life, _) = d.actor.at_origin(64, frame);
                let mut e = life.entities[0].clone();
                let mut other = e.clone();
                exercise.pose(frame, &mut e);
                exercise.pose(frame + 80, &mut other);
                assert_eq!(d.approach(0, false), 0.);
                let speed = match name {
                    "watch" => 0.,
                    "flee" => 0.128,
                    "prime" | "cancel" if !(1..=10).contains(&frame) => 0.,
                    _ => 0.064,
                };
                assert_eq!(d.approach(1, false), speed);
                if key == "mob:Pig" || key == "mob:Creeper" {
                    assert_eq!(d.approach(1, true), speed * if pig { 0.5 } else { 0.58 });
                }
                let pose = e.mob_signal();
                assert_eq!(
                    (pose, e.aim_yaw(), e.aim_pitch()),
                    (other.mob_signal(), other.aim_yaw(), other.aim_pitch())
                );
                assert_eq!(
                    d.blast_age().is_some(),
                    name == "prime" && (40..49).contains(&frame)
                );
                match name {
                    "watch" => assert_eq!(e.aim_pitch().is_some(), (8..=64).contains(&frame)),
                    "tempt" => assert_eq!(pose, Follow),
                    "flee" => assert_eq!(pose, Flee),
                    "prime" if (10..=39).contains(&frame) => {
                        assert_eq!(pose, Fuse((frame - 10) as u8))
                    }
                    "cancel" if (10..40).contains(&frame) => {
                        assert_eq!(pose, Fuse((15 - frame.abs_diff(25)) as u8))
                    }
                    _ => assert!(!matches!(pose, Fuse(_))),
                }
                for ornate in [false, true] {
                    let mut mesh = vec![];
                    crate::avatars::append_entity(&mut mesh, &e, ornate);
                    assert!(mesh.iter().any(|v| (80..=95).contains(&(v.tile & 255))));
                }
            }
        }
    }
    for action in ["watch", "prime", "cancel", "walk"] {
        let d = preview("mob:Creeper", &format!("young {action}"))?;
        let (life, _) = d.actor.at_origin(64, 20);
        let mut e = life.entities[0].clone();
        assert!(matches!(e.body, Body::Young(Creature::Creeper)));
        if let Some(exercise) = d.exercise {
            exercise.pose(20, &mut e);
            assert_eq!(
                e.mob_signal(),
                if action == "watch" { Rest } else { Fuse(10) }
            );
        }
        for ornate in [false, true] {
            let mut mesh = vec![];
            crate::avatars::append_entity(&mut mesh, &e, ornate);
            assert!(mesh.iter().any(|v| v.tile & 255 == 88));
            assert!(mesh.iter().all(|v| v.pos[1] <= 1.6 * 0.58));
        }
    }
    assert!(preview("mob:ChargedCreeper", "young prime").is_err());
    assert!(preview("mob:ChargedCreeper", "walk").is_ok());
    assert!(preview("mob:Pig", "watch young").is_ok());
    assert!(preview("mob:Cow", "watch").is_err());
    Ok(())
}

mod barrage;

#[test]
fn llama_carpets_have_sixteen_dyes_in_both_packs_and_no_armor() -> Result<()> {
    use rustcraft_survival::life::horses::Appearance;
    for kind in [Creature::Llama, Creature::TraderLlama] {
        let key = format!("mob:{}", kind.symbol());
        for options in [
            "carpet 16",
            "carpet 3 carpet 4",
            "young carpet 2",
            "carpet 6 young",
            "carpet 1 tint ffffff",
            "carpet 5 saddle",
        ] {
            assert!(preview(&key, options).is_err(), "{options}");
        }
        for ornate in [false, true] {
            let mut colors = std::collections::HashSet::new();
            for i in 0..16 {
                let d = preview(&key, &format!("carpet {i}"))?;
                assert_eq!(d.gear.carpet(), Some(i));
                assert_eq!(d.gear.material(), None);
                let h = Appearance {
                    id: 1,
                    tame: true,
                    tack: d.gear,
                    cargo_slots: 0,
                    max_health: kind.species().health,
                    grazing: false,
                    airborne: false,
                    jockey: None,
                    rider: None,
                    charge: 0,
                };
                let layers = CreatureModel::tack(kind, &h).collect::<Vec<_>>();
                assert_eq!(layers.len(), 1);
                assert_eq!(layers[0].attachment_layer(), Some(0));
                assert!(colors.insert(layers[0]));
                let mut v = Vec::new();
                layers[0].append_with_style(&mut v, [0.; 3], ornate);
                assert!(!v.is_empty() && v.iter().all(|p| p.pos[1] > 0. && p.pos[1] < 2.));
            }
        }
    }
    for key in ["mob:Horse", "mob:Mule", "mob:Sheep"] {
        assert!(preview(key, "carpet 4").is_err());
    }
    Ok(())
}

#[test]
fn mount_layers_follow_species_and_cannot_be_applied_to_foals() -> Result<()> {
    use rustcraft_survival::life::horses::Appearance;
    for kind in [
        Creature::Horse,
        Creature::Mule,
        Creature::Donkey,
        Creature::SkeletonHorse,
        Creature::ZombieHorse,
        Creature::Llama,
        Creature::TraderLlama,
    ] {
        let key = format!("mob:{}", kind.symbol());
        for (option, slot) in [
            ("saddle", TackSlot::Saddle),
            ("armor Leather tint 81306d", TackSlot::Armor),
        ] {
            assert!(preview(&key, &format!("{option} young")).is_err());
            let result = preview(&key, option);
            assert_eq!(result.is_ok(), slot.allowed(kind), "{key} {option}");
            if let Ok(d) = result {
                for ornate in [false, true] {
                    let mut v = Vec::new();
                    let h = Appearance {
                        id: 1,
                        tame: true,
                        tack: d.gear,
                        cargo_slots: 0,
                        max_health: kind.species().health,
                        grazing: false,
                        airborne: false,
                        jockey: None,
                        rider: None,
                        charge: 0,
                    };
                    let layers = CreatureModel::tack(kind, &h).collect::<Vec<_>>();
                    assert_eq!(layers.len(), 1);
                    assert_eq!(layers[0].batch(ornate).1 != 0, slot == TackSlot::Armor);
                    layers[0].append_with_style(&mut v, [0.; 3], ornate);
                    assert!(!v.is_empty());
                    assert!(
                        v.iter().all(|p| p.pos[1] > 0. && p.pos[1] < 2.0),
                        "{key} {option}"
                    );
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn shorn_dye_survives_scrubbing_and_png_export_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let output = tempfile::tempdir()?;
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        let shorn = |dye, frame| {
            preview(
                "mob:Sheep",
                &format!("dye {dye} shorn walk side frame {frame}"),
            )
        };
        let red = shorn(14, 7)?.image(&mut stage)?;
        let blue = shorn(11, 7)?.image(&mut stage)?;
        let changed = red
            .pixels()
            .zip(blue.pixels())
            .filter(|(r, b)| r[0] > b[0] && r[2] < b[2])
            .count();
        assert!(changed > 40, "{look:?}: {changed} changed fibers");
        assert!(shorn(14, 16)?.image(&mut stage)? != red);
        assert!(shorn(14, 7)?.image(&mut stage)? == red);
        let file = output.path().join(format!("{look:?}.png"));
        save(&mut stage, shorn(11, 7)?, &file)?;
        assert!(image::open(file)?.to_rgba8() == blue);
        let young = |code| preview("mob:Sheep", &format!("dye {code} young shorn side"));
        assert!(young(14)?.image(&mut stage)? == young(11)?.image(&mut stage)?);
        assert!(preview("mob:Sheep", "dye 11 walk side frame 7")?.image(&mut stage)? != blue);
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn color_changes_and_inspector_cuts_reuse_the_same_live_gpu_meshes() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for (name, first, next) in [
            ("mob:Sheep", "dye 14 shorn", "dye 11 shorn"),
            (
                "mob:Horse",
                "saddle armor Leather tint 11ff80",
                "saddle armor Leather tint d28456",
            ),
            (
                "mob:TropicalFish",
                "pattern Kob base 5 accent 2",
                "pattern Kob base 14 accent 9",
            ),
        ] {
            preview(name, first)?.stage(&mut stage);
            let prior = stage.gpu.actors.active_meshes();
            assert!(!prior.is_empty());
            preview("mob:Cow", "")?.stage(&mut stage);
            preview(name, next)?.stage(&mut stage);
            let current = stage.gpu.actors.active_meshes();
            assert_eq!(prior.len(), current.len());
            assert!(
                current.iter().all(|v| prior.contains(v)),
                "{look:?} {name} rebuilt"
            );
        }
        stage.state.queue.submit([]);
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn old_meshes_are_evicted_and_rebuilt_without_changing_the_pose() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(
        &egui::Context::default(),
        state,
        &Art::builtin(Look::Storybook),
    );
    let focus = preview("mob:Horse", "saddle armor Leather tint 11ff80 walk frame 7")?;
    let original = focus.image(&mut stage)?;
    let first = stage.gpu.actors.active_meshes();
    let mut previous = 0;
    let mut peak = 0;
    for (i, actor) in variants().into_iter().enumerate() {
        if !matches!(actor, Actor::Mob(_)) {
            continue;
        }
        Display::new(actor).stage(&mut stage);
        if i % 50 == 0 {
            stage.state.queue.submit([]);
        }
        let idle = stage.gpu.actors.idle_mesh_bytes();
        peak = peak.max(idle);
        assert!(idle <= 16 << 20);
        if idle == 0 && previous > 15 << 20 {
            break;
        }
        previous = idle;
    }
    assert!(peak > 15 << 20, "only reached {peak} bytes");
    let rebuilt = focus.image(&mut stage)?;
    let current = stage.gpu.actors.active_meshes();
    assert!(!first.is_empty());
    assert_eq!(first.len(), current.len());
    assert!(first.iter().all(|v| !current.contains(v)));
    assert!(original == rebuilt);
    Ok(())
}
