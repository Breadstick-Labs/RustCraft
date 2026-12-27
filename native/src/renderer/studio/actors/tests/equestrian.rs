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
                assert_eq!(horse::names(e.form.horse().unwrap()), [color, marking]);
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
        assert_eq!(shown.gear.armor, Some(horse::plate(material, false)?));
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

#[test]
fn nautilus_mounts_use_only_shell_armor_and_keep_their_coat() -> Result<()> {
    use rustcraft_survival::{Stack, life::horses::Appearance};
    for kind in [Creature::Nautilus, Creature::ZombieNautilus] {
        let key = format!("mob:{}", kind.symbol());
        for invalid in [
            "armor Leather",
            "armor Iron tint 888888",
            "armor Iron armor Golden",
            "carpet 7",
            "young saddle",
            "young armor Iron",
        ] {
            assert!(preview(&key, invalid).is_err(), "{key} {invalid}");
        }
        let variant = if kind == Creature::ZombieNautilus {
            "variant Coral"
        } else {
            ""
        };
        let bare = preview(&key, &format!("{variant} bonded"))?;
        assert_eq!(bare.gear, Default::default());
        for (id, name) in (526..=530).zip(horse::plates(true)) {
            let d = preview(&key, &format!("{variant} saddle armor {name}"))?;
            assert_eq!(d.gear.armor, Some(Stack::one(id)));
            assert_eq!(d.gear.saddle, Some(Stack::one(329)));
            let (mut life, _) = d.actor.at_origin(42, 0);
            let e = &mut life.entities[0];
            d.companion(e);
            assert!(e.bonded());
            assert_eq!(e.form.coat(), u8::from(kind == Creature::ZombieNautilus));
            let mut look = Appearance {
                id: e.id,
                tame: true,
                tack: d.gear,
                cargo_slots: 0,
                max_health: 15,
                charge: 0,
                grazing: false,
                airborne: false,
                rider: None,
                jockey: None,
            };
            for ridden in [false, true] {
                look.rider = ridden.then_some(0);
                let layers = CreatureModel::tack(kind, &look).collect::<Vec<_>>();
                assert_eq!(layers.len(), 2);
                assert_eq!(layers[0].attachment_layer(), Some(0));
                assert_eq!(layers[1].attachment_layer(), Some(1 + u8::from(ridden)));
                for ornate in [false, true] {
                    for &layer in &layers {
                        let mut v = Vec::new();
                        layer.append_with_style(&mut v, [0.; 3], ornate);
                        assert!(!v.is_empty() && v.iter().all(|p| (0.2..1.25).contains(&p.pos[1])));
                    }
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn nautilus_taming_saddles_and_plates_remain_distinct_in_both_looks() -> Result<()> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut frames = HashSet::new();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for (key, variant) in [
            ("mob:Nautilus", ""),
            ("mob:ZombieNautilus", ""),
            ("mob:ZombieNautilus", "variant Coral"),
        ] {
            for options in [
                "",
                "bonded",
                "saddle",
                "armor Copper",
                "armor Iron",
                "armor Golden",
                "armor Diamond",
                "armor Netherite",
                "saddle armor Diamond",
            ] {
                let d = preview(key, &format!("{variant} {options} side"))?;
                let frame = d.image(&mut stage)?;
                let mut hash = DefaultHasher::new();
                frame.as_raw().hash(&mut hash);
                assert!(
                    frames.insert(hash.finish()),
                    "duplicate {look:?} {key} {variant} {options}"
                );
                let bg = frame[(0, 0)];
                let (w, h) = frame.dimensions();
                let mut area = 0;
                for (x, y, &px) in frame.enumerate_pixels() {
                    if px != bg {
                        assert!(
                            x > 0 && x + 1 < w && y > 0 && y + 1 < h,
                            "clipped {look:?} {key} {variant} {options}"
                        );
                        area += 1;
                    }
                }
                assert!(area > 500);
                if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
                    let species = key.trim_start_matches("mob:");
                    frame.save(
                        Path::new(&dir).join(format!("{species}-{look:?}-{variant}-{options}.png")),
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn donkey_and_mule_chests_layer_with_the_saddle_only_on_adults() -> Result<()> {
    use rustcraft_survival::{Stack, life::horses::Appearance};
    assert!(preview("mob:Horse", "chest").is_err());
    for kind in [Creature::Donkey, Creature::Mule] {
        let key = format!("mob:{}", kind.symbol());
        for invalid in [
            "young chest",
            "chest young",
            "chest chest",
            "armor Iron chest",
        ] {
            assert!(preview(&key, invalid).is_err(), "{key} {invalid}");
        }
        let d = preview(&key, "chest saddle")?;
        assert!(d.chest);
        assert_eq!(d.gear.saddle, Some(Stack::one(329)));
        let mut look = Appearance {
            id: 1,
            tame: true,
            tack: d.gear,
            cargo_slots: kind.pack_slots(),
            max_health: 30,
            charge: 0,
            grazing: false,
            airborne: false,
            rider: None,
            jockey: None,
        };
        for ridden in [false, true] {
            look.rider = ridden.then_some(0);
            let layers = CreatureModel::tack(kind, &look).collect::<Vec<_>>();
            assert_eq!(layers.len(), 2);
            assert_eq!(layers[0].attachment_layer(), Some(0));
            assert_eq!(layers[1].attachment_layer(), Some(1 + u8::from(ridden)));
            for ornate in [false, true] {
                let mut v = Vec::new();
                layers[0].append_with_style(&mut v, [0.; 3], ornate);
                assert!(v.iter().all(|p| (0.0..1.6).contains(&p.pos[1])));
                for sign in [-1., 1.] {
                    assert!(v.iter().any(|p| sign * p.pos[0] > 0.4));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn llama_chests_fit_every_strength_alongside_carpet() -> Result<()> {
    use rustcraft_survival::life::horses::Appearance;
    for kind in [Creature::Llama, Creature::TraderLlama] {
        let key = format!("mob:{}", kind.symbol());
        for invalid in ["young chest", "chest young", "chest saddle", "chest chest"] {
            assert!(preview(&key, invalid).is_err(), "{key} {invalid}");
        }
        let d = preview(&key, "carpet 7 chest")?;
        assert!(d.chest);
        assert_eq!(d.gear.carpet(), Some(7));
        for cargo_slots in 0..=16 {
            let h = Appearance {
                id: 1,
                tame: true,
                tack: d.gear,
                cargo_slots,
                max_health: 30,
                charge: 0,
                grazing: false,
                airborne: false,
                jockey: None,
                rider: None,
            };
            let layers = CreatureModel::tack(kind, &h).collect::<Vec<_>>();
            if !matches!(cargo_slots, 3 | 6 | 9 | 12 | 15) {
                assert_eq!(layers.len(), 1);
                continue;
            }
            assert_eq!(layers.len(), 2);
            for ornate in [false, true] {
                let mut v = Vec::new();
                layers[1].append_with_style(&mut v, [0.; 3], ornate);
                assert!(v.iter().all(|p| (0.0..1.6).contains(&p.pos[1])));
                for sign in [-1., 1.] {
                    assert!(v.iter().any(|p| sign * p.pos[0] > 0.60));
                }
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn donkey_and_mule_chests_are_visible_in_both_looks() -> Result<()> {
    render_packs(["Donkey", "Mule"], "saddle")
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn llama_chests_are_visible_in_both_looks() -> Result<()> {
    render_packs(["Llama", "TraderLlama"], "carpet 7")
}

fn render_packs(kinds: [&str; 2], gear: &str) -> Result<()> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    let mut frames = HashSet::new();
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for species in kinds {
            let key = format!("mob:{species}");
            for options in [
                "side".to_owned(),
                "chest side".to_owned(),
                format!("{gear} side"),
                format!("{gear} chest side"),
            ] {
                let frame = preview(&key, &options)?.image(&mut stage)?;
                let mut hash = DefaultHasher::new();
                frame.as_raw().hash(&mut hash);
                assert!(
                    frames.insert(hash.finish()),
                    "duplicate {look:?} {species} {options}"
                );
                let bg = frame[(0, 0)];
                let (w, h) = frame.dimensions();
                let mut area = 0;
                for (x, y, &px) in frame.enumerate_pixels() {
                    if px != bg {
                        assert!(
                            x > 0 && x + 1 < w && y > 0 && y + 1 < h,
                            "clipped {look:?} {species} {options}"
                        );
                        area += 1;
                    }
                }
                assert!(area > 500);
                if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
                    frame
                        .save(Path::new(&dir).join(format!("{species}-{look:?}-{options}.png")))?;
                }
            }
        }
    }
    Ok(())
}
