use super::*;
use image::RgbaImage;
use std::hash::{DefaultHasher, Hash, Hasher};

#[test]
fn glow_squid_and_juvenile_share_static_cache_keys_across_lighting_and_ink() -> Result<()> {
    let catalog = listing();
    let row = catalog["mobs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["name"] == "GlowSquid")
        .unwrap();
    assert_eq!(row["swim"], true);
    assert_eq!(row["young"], true);
    assert_eq!(row["walk"], false);
    let mut models = HashSet::new();
    for young in [false, true] {
        for (state, dark, ink) in [("", 0, None), ("dim", 50, None), ("ink", 94, Some(6))] {
            let form = if young { "young" } else { "" };
            let show = preview("mob:GlowSquid", &format!("{form} {state} swim frame 19"))?;
            let (life, _) = show.actor.at_origin(73, show.frame);
            let e = &life.entities[0];
            assert!(e.glow_squid());
            assert_eq!(e.dark_ticks(), dark);
            assert_eq!(e.ink_age(), ink);
            assert_eq!(matches!(e.body, Body::Young(_)), young);
            models.insert(CreatureModel::of(e).unwrap());
            let snippet = show.actor.snippet();
            let spec = snippet
                .lines()
                .next()
                .unwrap()
                .split_once(" fern ")
                .unwrap()
                .1;
            assert_eq!(Actor::Mob(Mob::parse(spec, young)?), show.actor);
        }
    }
    assert_eq!(models.len(), 2);
    for option in [
        "dim ink",
        "ink ink",
        "shorn",
        "dye 2",
        "walk",
        "puff Full",
        "swim swim",
    ] {
        assert!(preview("mob:GlowSquid", option).is_err(), "{option}");
    }
    for key in ["mob:Squid", "mob:Salmon", "mob:Horse"] {
        assert!(preview(key, "ink").is_err());
        assert!(preview(key, "dim").is_err());
    }
    Ok(())
}

fn capture(name: &str, image: &RgbaImage) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_ACTOR_SCREENSHOTS") {
        image.save(Path::new(&dir).join(format!("{name}.png")))?;
    }
    Ok(())
}

fn extent(frame: &RgbaImage) -> usize {
    let background = frame[(0, 0)];
    let (w, h) = frame.dimensions();
    let mut area = 0;
    for (x, y, &pixel) in frame.enumerate_pixels() {
        if pixel != background {
            assert!(
                x > 0 && y > 0 && x + 1 < w && y + 1 < h,
                "clipped silhouette at {x} {y}"
            );
            area += 1;
        }
    }
    area
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn ordinary_squid_swim_moves_arms_in_both_styles() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    for look in Look::ALL {
        stage.gpu.apply_art(&stage.state.queue, &Art::builtin(look));
        for form in ["", "young"] {
            let mut show = preview("mob:Squid", &format!("{form} side swim"))?;
            let mut poses = HashSet::new();
            for n in [1, 7, 15] {
                show.frame = n;
                let frame = show.image(&mut stage)?;
                assert!(extent(&frame) > 500);
                let mut hash = DefaultHasher::new();
                frame.as_raw().hash(&mut hash);
                assert!(
                    poses.insert(hash.finish()),
                    "rigid arms on {look:?} {form} at {n}"
                );
                show.frame += 40;
                assert!(frame == show.image(&mut stage)?, "stroke loop {n}");
                capture(&format!("Squid-{look:?}-{form}-{n:02}"), &frame)?;
            }
        }
    }
    Ok(())
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn glow_squid_turns_keep_body_tentacles_and_ink_with_item_views_in_both_styles() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state, &Art::default());
    capture("Atlas-Sprites", crate::item_art::sprite_sheet())?;
    let mut styles = HashSet::new();
    for look in Look::ALL {
        let art = Art::builtin(look);
        capture(&format!("Atlas-{look:?}"), &art.terrain)?;
        stage.gpu.apply_art(&stage.state.queue, &art);
        inventory(&mut stage, &format!("{look:?}"))?;
        let mut area = [0; 2];
        for (index, form) in ["", "young"].into_iter().enumerate() {
            let name = if index == 0 { "Adult" } else { "Young" };
            let mut poses = HashSet::new();
            let mut show = preview("mob:GlowSquid", &format!("{form} front swim"))?;
            for n in 0..40 {
                show.frame = n;
                let frame = show.image(&mut stage)?;
                let pixels = extent(&frame);
                assert!(pixels > 500);
                let mut hash = DefaultHasher::new();
                frame.as_raw().hash(&mut hash);
                poses.insert(hash.finish());
                if n % 5 == 0 {
                    show.frame += 40;
                    assert!(frame == show.image(&mut stage)?, "stroke loop {n}");
                    capture(&format!("Swim-{look:?}-{name}-{n:02}"), &frame)?;
                    if n == 0 {
                        assert!(styles.insert(hash.finish()));
                        area[index] = pixels;
                    }
                }
            }
            assert!(poses.len() >= 36);
            for view in ["", "side", "back", "iso"] {
                let frame =
                    preview("mob:GlowSquid", &format!("{form} {view}"))?.image(&mut stage)?;
                assert!(extent(&frame) > 500);
                let label = if view.is_empty() { "angle" } else { view };
                capture(&format!("Mob-{look:?}-{name}-{label}"), &frame)?;
            }
            let mut images = vec![];
            for state in ["", "dim", "ink"] {
                let frame = preview("mob:GlowSquid", &format!("{form} {state} night swim"))?
                    .image(&mut stage)?;
                let label = if state.is_empty() { "lit" } else { state };
                capture(&format!("Night-{look:?}-{name}-{label}"), &frame)?;
                images.push(frame);
            }
            let changed = |a: usize, b: usize| {
                images[a]
                    .pixels()
                    .zip(images[b].pixels())
                    .filter(|(x, y)| x != y)
                    .count()
            };
            assert!(changed(0, 1) > 500, "missing darkness response");
            // Avoid counting an almost completely occluded spray as
            // visible. Check the entire burst and the water around it.
            let body = extent(&images[0]);
            let outside = images[1]
                .pixels()
                .zip(images[2].pixels())
                .filter(|(dim, ink)| dim != ink && **dim == images[1][(0, 0)])
                .count();
            assert!(
                changed(1, 2) * 100 > body * 3,
                "{name} ink covers too little of the view"
            );
            assert!(
                outside * 100 > body,
                "{name} ink remains inside the silhouette"
            );
        }
        assert!(
            area[0] > 2 * area[1],
            "adult and juvenile projected areas {area:?}"
        );
    }
    for (look, value) in [("Bright", 245), ("Dark", 16)] {
        let mut art = Art::default();
        for pixel in art.terrain.pixels_mut() {
            pixel.0[..3].fill(value);
        }
        capture(&format!("Atlas-{look}"), &art.terrain)?;
        stage.gpu.apply_art(&stage.state.queue, &art);
        inventory(&mut stage, look)?;
        for (form, name) in [("", "Adult"), ("young", "Young")] {
            let frame =
                preview("mob:GlowSquid", &format!("{form} front swim"))?.image(&mut stage)?;
            assert!(extent(&frame) > 500);
            capture(&format!("Pack-{look}-{name}"), &frame)?;
        }
    }
    Ok(())
}

fn inventory(stage: &mut Stage, look: &str) -> Result<()> {
    let state = stage.state.clone();
    let output = export::Readback::new(&state, [512, 320]);
    let mut covered = HashSet::new();
    for entry in catalog::items()
        .iter()
        .filter(|row| row.stack.glow_squid_item())
    {
        let s = entry.stack;
        assert!(s.valid() && entry.tiles.sprite.is_some());
        assert!(covered.insert((s.id, s.meta)));
        let [x, y] = crate::item_art::sprite_origin(s);
        let name = format!("Item-{look}-{}-{}", s.id, s.meta);
        let icon =
            image::imageops::crop_imm(crate::item_art::sprite_sheet(), x, y, 16, 16).to_image();
        assert!(icon.pixels().filter(|p| p[3] > 0).count() > 70);
        capture(&format!("{name}-Icon"), &icon)?;
        for view in VIEWS {
            let mut draw = |entry| {
                output.scene(&state, |t| {
                    stage.render(t, entry, view, Controls::default())
                })
            };
            let blank = draw(None)?;
            if covered.len() == 1 {
                capture(&format!("Blank-{look}-{view:?}"), &blank)?;
            }
            let frame = draw(Some(entry))?;
            assert!(frame != blank, "missing {name} {view:?}");
            capture(&format!("{name}-{view:?}"), &frame)?;
        }
    }
    assert_eq!(covered, HashSet::from([(383, 125), (602, 0)]));
    Ok(())
}
