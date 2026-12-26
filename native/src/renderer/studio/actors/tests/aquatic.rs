use super::*;
use rustcraft_survival::fish::{Fish, PRESETS, Pattern, Puff, Size, Tropical};
use std::hash::{DefaultHasher, Hash, Hasher};

fn cases() -> impl Iterator<Item = (Fish, String, String)> {
    std::iter::once((Fish::Cod, "Cod".to_owned(), String::new()))
        .chain(Size::ALL.map(|size| {
            (
                Fish::Salmon(size),
                format!("Salmon-{size:?}"),
                format!("size {size:?}"),
            )
        }))
        .chain(Puff::ALL.map(|puff| {
            (
                Fish::Pufferfish(puff),
                format!("Pufferfish-{puff:?}"),
                format!("puff {puff:?}"),
            )
        }))
        .chain(PRESETS.map(|(name, t)| {
            let name = name.replace(' ', "_");
            (
                Fish::Tropical(t),
                format!("Preset-{name}"),
                format!("preset {name}"),
            )
        }))
        .chain(Pattern::ALL.map(|p| {
            (
                Fish::Tropical(Tropical::new(p, 0, 7).unwrap()),
                format!("Pattern-{p:?}"),
                format!("pattern {p:?} base 0 accent 7"),
            )
        }))
}

#[test]
fn aquatic_subjects_round_trip_through_bench_and_film_selectors() -> Result<()> {
    for (expected, name, opts) in cases() {
        let key = format!("mob:{:?}", expected.kind());
        let show = preview(&key, &format!("{opts} side frame 11"))?;
        assert_eq!(show.actor, Actor::Mob(Mob::Fish(expected)), "{name}");
        let saved = show.actor.snippet();
        assert_eq!(
            Mob::parse(
                saved
                    .lines()
                    .next()
                    .unwrap()
                    .strip_prefix("mob fern ")
                    .unwrap(),
                false
            )?,
            Mob::Fish(expected)
        );
        let (life, _) = show.actor.at_origin(34, show.frame);
        let e = &life.entities[0];
        assert_eq!(e.fleece, expected.appearance());
        assert!(matches!(e.body,Body::Creature(k) if k == expected.kind()));
        assert!(preview(&key, "young").is_err());
        assert!(preview(&key, "swim")?.fixed_angle());
        assert!(preview(&key, "swim swim").is_err());
        assert!(!show.fixed_angle());
    }
    for pattern in Pattern::ALL {
        for colors in 0..=255 {
            let fish = Fish::Tropical(Tropical { pattern, colors });
            let options = fish::snippet(fish);
            assert_eq!(
                preview("mob:TropicalFish", &options)?.actor,
                Actor::Mob(Mob::Fish(fish))
            );
        }
    }
    for invalid in [
        "size Large",
        "puff Calm",
        "preset None",
        "pattern",
        "pattern Huge",
        "pattern Kob accent -1",
        "pattern Spotty base 16",
        "pattern Betty base 1 base 1",
        "pattern Kob preset Clownfish",
        "pattern Clayfish accent",
        "accent 1",
        "preset Clownfish base 3",
        "young",
        "dye 2",
        "saddle",
    ] {
        assert!(preview("mob:TropicalFish", invalid).is_err(), "{invalid}");
    }
    assert!(preview("mob:Salmon", "size VeryLarge").is_err());
    assert!(preview("mob:Pufferfish", "puff Popped").is_err());
    assert!(preview("mob:Cod", "size Small").is_err());
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn aquatic_studio_turns_markings_and_live_inventory_are_visible() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let destination = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS");
    let mut classic = std::collections::HashMap::new();
    for look in Look::ALL {
        let art = Art::builtin(look);
        if destination.is_some() {
            use sha2::{Digest, Sha256};
            eprintln!(
                "{look:?} terrain={} sprites={}",
                hex::encode(Sha256::digest(art.terrain.as_raw())),
                hex::encode(Sha256::digest(crate::item_art::sprite_sheet().as_raw()))
            );
        }
        stage.gpu.apply_art(&stage.state.queue, &art);
        inventory(&mut stage, look)?;
        let mut frames = std::collections::HashMap::new();
        let mut sizes = [0; 3];
        for (fish, name, opts) in cases() {
            let key = format!("mob:{:?}", fish.kind());
            let show = preview(&key, &opts)?;
            for (angle, view) in [
                ("Angle", show),
                ("Side", preview(&key, &format!("{opts} side"))?),
            ] {
                let frame = view.image(&mut stage)?;
                if let Some(dir) = &destination {
                    frame.save(Path::new(dir).join(format!("Fish-{look:?}-{name}-{angle}.png")))?;
                }
                let bg = frame[(0, 0)];
                let (w, h) = frame.dimensions();
                let mut area = 0;
                for (x, y, &px) in frame.enumerate_pixels() {
                    if px != bg {
                        assert!(
                            x > 0 && y > 0 && x + 1 < w && y + 1 < h,
                            "clipped {look:?} {name} {angle}"
                        );
                        area += 1;
                    }
                }
                assert!(area > 500, "missing {look:?} {name} {angle} ({area})");
                if angle == "Angle" {
                    let mut hash = DefaultHasher::new();
                    frame.as_raw().hash(&mut hash);
                    if look == Look::Classic {
                        classic.insert(fish, hash.finish());
                    } else {
                        assert_ne!(classic[&fish], hash.finish(), "unchanged actor {name}");
                    }
                    if let Some(previous) = frames.insert(hash.finish(), fish) {
                        // White/gray Glitter and Clayfish have canonical
                        // names in the preset menu, too.
                        assert_eq!(previous, fish, "duplicate {look:?} {name}");
                    }
                    if let Fish::Salmon(s) = fish {
                        sizes[s as usize] = area;
                    }
                }
                assert!(frame == view.image(&mut stage)?, "unstable {name} {angle}");
            }
        }
        assert_eq!(frames.len(), 39);
        let [medium, small, large] = sizes;
        assert!(
            small < medium && medium < large,
            "salmon projection {sizes:?}"
        );
        for (key, spec) in [
            ("Cod", ""),
            ("Salmon", "size Large"),
            ("Pufferfish", "puff Full"),
            ("TropicalFish", "preset Blue_Tang"),
        ] {
            let mut show = preview(&format!("mob:{key}"), &format!("{spec} side swim"))?;
            let mut poses = HashSet::new();
            for n in 0..20 {
                show.frame = n;
                let frame = show.image(&mut stage)?;
                show.frame += 20;
                assert!(
                    frame == show.image(&mut stage)?,
                    "swim cycle {look:?} {key} {n}"
                );
                let mut hash = DefaultHasher::new();
                frame.as_raw().hash(&mut hash);
                poses.insert(hash.finish());
                if let Some(dir) = &destination {
                    frame.save(Path::new(dir).join(format!("Swim-{look:?}-{key}-{n:02}.png")))?;
                }
            }
            assert!(
                poses.len() >= 8,
                "fixed swim {look:?} {key}: {}",
                poses.len()
            );
        }
    }
    Ok(())
}

fn inventory(stage: &mut Stage, look: Look) -> Result<()> {
    let directory = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS");
    let mut covered = HashSet::new();
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [512, 320]);
    for entry in catalog::items()
        .iter()
        .filter(|e| e.stack.fish_item() || matches!(e.stack.id, 349 | 350))
    {
        let s = entry.stack;
        assert!(s.valid());
        assert!(entry.tiles.sprite.is_some());
        let [x, y] = crate::item_art::sprite_origin(s);
        let key = format!("Item-{look:?}-{}-{}", s.id, s.meta);
        let icon =
            image::imageops::crop_imm(crate::item_art::sprite_sheet(), x, y, 16, 16).to_image();
        assert!(icon.pixels().filter(|px| px[3] > 0).count() >= 20, "{key}");
        if let Some(dir) = &directory {
            icon.save(Path::new(dir).join(format!("{key}-Icon.png")))?;
        }
        // Buckets share one motif per species. Their stored varieties
        // are inspected separately on the release model above.
        if !covered.insert([x, y]) {
            continue;
        }
        for view in VIEWS {
            let mut draw = |entry| {
                output.scene(&state, |t| {
                    stage.render(t, entry, view, Controls::default())
                })
            };
            let empty = draw(None)?;
            let frame = draw(Some(entry))?;
            assert!(frame != empty, "missing {key} {view:?}");
            if let Some(dir) = &directory {
                frame.save(Path::new(dir).join(format!("{key}-{view:?}.png")))?;
            }
        }
    }
    assert_eq!(covered.len(), 18);
    Ok(())
}

#[test]
fn axolotl_defensive_roll_holds_for_ten_seconds_and_releases_the_same_coat() -> Result<()> {
    for (young, age) in [(false, ""), (true, "young")] {
        for coat in Creature::Axolotl.coats_at(young) {
            let d = preview(
                "mob:Axolotl",
                &format!("feign variant {coat} {age} frame 219"),
            )?;
            assert_eq!(d.frames(), 220);
            let mut actor = d.actor.at_origin(73, 0).0.entities.remove(0);
            let start = actor.fleece;
            for frame in (0..220).chain((0..220).rev()) {
                d.exercise.unwrap().pose(frame, &mut actor);
                assert_eq!(actor.playing_dead(), (10..210).contains(&frame));
                assert_eq!(actor.fleece & !16, start);
                assert_eq!(d.approach(frame, young), 0.);
                assert!(actor.health > 0);
            }
        }
    }
    assert!(preview("mob:Axolotl", "feign frame 220").is_err());
    assert!(preview("mob:Dolphin", "feign").is_err());
    assert!(preview("mob:Axolotl", "watch feign").is_err());
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn swimming_dolphins_pitch_in_opposite_directions_and_repeat_after_scrubbing() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for age in ["", "young"] {
            let mut show = preview("mob:Dolphin", &format!("side swim {age}"))?;
            // Same fin position on each half of the stroke. Only a moving
            // dolphin pitches its body and fluke in opposite directions.
            for (rise, fall) in [(3, 13), (1, 15)] {
                show.frame = rise;
                let before = show.image(&mut stage)?;
                show.frame = fall;
                assert!(before != show.image(&mut stage)?, "{look:?} {age} {rise}");
                show.frame = rise + 20;
                assert!(before == show.image(&mut stage)?, "loop {look:?} {age}");
                show.frame = rise;
                assert!(before == show.image(&mut stage)?, "scrub {look:?} {age}");
            }
        }
    }
    Ok(())
}

#[test]
fn adults_and_calves_break_the_surface_but_only_adults_ram() -> Result<()> {
    use rustcraft_survival::life::MobSignal;
    for age in ["", "young"] {
        let d = preview("mob:Dolphin", &format!("breach side {age}"))?;
        let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
        let mut crest = 0_f32;
        let mut dry = 0;
        for f in 0..d.frames() {
            d.exercise.unwrap().pose(f, &mut e);
            crest = crest.max(e.stage_breach(f.saturating_sub(12)));
            dry += u32::from(e.fleece & 2 != 0);
            assert!(!matches!(e.mob_signal(), MobSignal::Strike(_)));
        }
        assert_eq!(dry, 14);
        assert!((crest - 2.424).abs() < 0.001);
    }
    let d = preview("mob:Dolphin", "ram")?;
    let mut e = d.actor.at_origin(73, 0).0.entities.remove(0);
    for t in (0..d.frames()).rev() {
        d.exercise.unwrap().pose(t, &mut e);
        assert_eq!(
            matches!(e.mob_signal(), MobSignal::Strike(_)),
            (30..38).contains(&t)
        );
    }
    assert!(preview("mob:Dolphin", "ram young").is_err());
    assert!(preview("mob:Axolotl", "breach").is_err());
    Ok(())
}
