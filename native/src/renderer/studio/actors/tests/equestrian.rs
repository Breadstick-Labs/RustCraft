use super::*;

#[test]
fn horse_coat_markings_and_barding_survive_scrubbing_and_appearance_parsing() -> Result<()> {
    let mut bodies = HashSet::new();
    for color in horse::COATS {
        for marking in horse::MARKINGS {
            for age in ["", "young"] {
                let options = format!("{age} coat {color} marking {marking} side walk frame 12");
                let shown = preview("mob:Horse", &options)?;
                let (life, _) = shown.actor.at_origin(34, shown.frame);
                let e = &life.entities[0];
                assert_eq!(horse::names(e.fleece), [color, marking]);
                assert!(bodies.insert(CreatureModel::of(e).unwrap()));
                assert!(
                    shown
                        .actor
                        .snippet()
                        .contains(&format!("coat {color} marking {marking}"))
                );
            }
        }
    }
    assert_eq!(bodies.len(), 70);
    for material in horse::PLATES {
        let shown = preview(
            "mob:Horse",
            &format!("armor {material} saddle walk frame 5"),
        )?;
        assert_eq!(shown.gear.armor, Some(horse::plate(material)?));
        assert_eq!(shown.gear.saddle, Some(rustcraft_survival::Stack::one(329)));
    }
    assert_eq!(
        preview("mob:Horse", "tint ffffff armor Leather")?
            .gear
            .armor
            .unwrap()
            .meta,
        0x1000000
    );
    for invalid in [
        "young saddle",
        "coat Gel",
        "armor Glass",
        "armor Golden tint 123456",
        "saddle saddle",
        "marking",
        "marking Spots marking Plain",
        "young armor Leather",
        "coat Gray coat Gray",
        "tint A",
        "armor Leather tint FF000Z",
        "dye 5",
        "shorn",
    ] {
        assert!(preview("mob:Horse", invalid).is_err(), "{invalid}");
    }
    assert!(preview("mob:Cow", "saddle").is_err());
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn horse_coats_and_equipment_are_distinct_and_repeatable_on_a_warm_stage() -> Result<()> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let directory = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS");
    let mut frames = HashSet::new();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        inspect_inventory(&mut stage, look)?;
        let mut inspect = |name: String, options: &str| -> Result<()> {
            let frame = preview("mob:Horse", options)?.image(&mut stage)?;
            let mut hash = DefaultHasher::new();
            frame.as_raw().hash(&mut hash);
            assert!(frames.insert(hash.finish()), "duplicate {look:?} {name}");
            let bg = frame[(0, 0)];
            let (w, h) = frame.dimensions();
            let mut area = 0;
            for (x, y, &px) in frame.enumerate_pixels() {
                if px != bg {
                    assert!(
                        x > 0 && x + 1 < w && y > 0 && y + 1 < h,
                        "clipped {look:?} {name}"
                    );
                    area += 1;
                }
            }
            assert!(area > 500, "empty {look:?} {name}");
            if let Some(dir) = &directory {
                frame.save(Path::new(dir).join(format!("Horse-{look:?}-{name}.png")))?;
            }
            Ok(())
        };
        for (age, cmd) in [("Adult", ""), ("Young", "young")] {
            for coat in horse::COATS {
                for marks in horse::MARKINGS {
                    inspect(
                        format!("{age}-{coat}-{marks}"),
                        &format!("{cmd} coat {coat} marking {marks}"),
                    )?;
                }
            }
        }
        inspect("Saddle".into(), "coat Creamy saddle")?;
        for armor in horse::PLATES {
            inspect(
                format!("Armor-{armor}"),
                &format!("coat Creamy armor {armor}"),
            )?;
            inspect(
                format!("Saddled-{armor}"),
                &format!("coat Creamy saddle armor {armor}"),
            )?;
        }
        for tint in ["000000", "f9fffe", "246fd6"] {
            inspect(
                format!("Tint-{tint}"),
                &format!("coat Creamy armor Leather tint {tint}"),
            )?;
        }
        let case = preview(
            "mob:Horse",
            "saddle armor Leather tint 246FD6 walk side frame 7",
        )?;
        let saved = case.image(&mut stage)?;
        let mut walk = case;
        for n in 0..20 {
            walk.frame = n;
            let image = walk.image(&mut stage)?;
            walk.frame += 20;
            assert!(
                image == walk.image(&mut stage)?,
                "different stride on repeat"
            );
            if let Some(dir) = &directory {
                image.save(Path::new(dir).join(format!("Horse-{look:?}-Walk-{n:02}.png")))?;
            }
        }
        assert!(saved == case.image(&mut stage)?);
        // Seed a fresh cache with the saddle and armor reversed. Neither
        // the shared knee nor the bridle may pick up different edge pixels.
        let mut other = Stage::new(
            &egui::Context::default(),
            stage.state.clone(),
            &Art::builtin(look),
        );
        preview("mob:Horse", "coat Brown saddle")?.image(&mut other)?;
        let other_frame = case.image(&mut other)?;
        assert!(saved == other_frame, "different cold gear order {look:?}");
        let mut night = case;
        night.night = true;
        assert!(saved != night.image(&mut stage)?);
    }
    assert_eq!(frames.len(), 2 * (70 + 1 + 12 + 3));
    Ok(())
}

fn inspect_inventory(stage: &mut Stage, look: Look) -> Result<()> {
    let export_to = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS");
    let state = stage.state.clone();
    let entries = catalog::items();
    let output = export::Readback::new(&state, [512, 320]);
    for (id, meta) in [
        (383, 100),
        (512, 0),
        (513, 0),
        (417, 0),
        (418, 0),
        (419, 0),
        (514, 0),
    ] {
        let entry = entries
            .iter()
            .find(|e| (e.stack.id, e.stack.meta) == (id, meta))
            .unwrap();
        assert!(entry.creative);
        assert!(entry.tiles.sprite.is_some());
        if let Some(dir) = &export_to {
            let [x, y] = crate::item_art::sprite_origin(entry.stack);
            let icon = image::imageops::crop_imm(crate::item_art::sprite_sheet(), x, y, 16, 16);
            icon.to_image()
                .save(Path::new(dir).join(format!("Horse-{look:?}-{id}-Item.png")))?;
            let path = Path::new(dir).join("hands");
            std::fs::create_dir_all(&path)?;
            for [w, h] in [[288, 512], [384, 288], [512, 288], [672, 288]] {
                let read = export::Readback::new(&state, [w, h]);
                let frame = read.scene(&state, |t| {
                    stage.render(t, Some(entry), View::Hand, Controls::default())
                })?;
                frame.save(path.join(format!("Horse-{look:?}-{id}-{w}x{h}.png")))?;
            }
        }
        for view in VIEWS {
            let mut draw = |entry| {
                output.scene(&state, |t| {
                    stage.render(t, entry, view, Controls::default())
                })
            };
            let bare = draw(None)?;
            let item = draw(Some(entry))?;
            assert!(bare != item, "missing {look:?} {id} {view:?}");
            if let Some(dir) = &export_to {
                item.save(Path::new(dir).join(format!("Horse-{look:?}-{id}-{view:?}.png")))?;
            }
        }
    }
    Ok(())
}
