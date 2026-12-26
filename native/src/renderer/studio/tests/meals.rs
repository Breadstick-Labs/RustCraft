use super::*;
use anyhow::Result;
use image::RgbaImage;

fn capture(name: &str, frame: &RgbaImage) -> Result<()> {
    if let Some(dir) = std::env::var_os("RUSTCRAFT_MEAL_SCREENSHOTS") {
        frame.save(Path::new(&dir).join(format!("{name}.png")))?;
    }
    Ok(())
}

fn visibly_different(a: &RgbaImage, b: &RgbaImage) -> bool {
    a.pixels()
        .zip(b.pixels())
        .filter(|(p, q)| p != q)
        .take(21)
        .count()
        > 20
}

#[test]
#[ignore = "needs a WGPU adapter"]
fn crop_stages_and_servings_in_both_looks() -> Result<()> {
    let state = export::headless(&WgpuConfiguration::default())?;
    let mut stage = Stage::new(&egui::Context::default(), state.clone(), &Art::default());
    let output = export::Readback::new(&state, [320, 240]);
    let entries = catalog::items();
    for look in Look::ALL {
        let name = look.name();
        stage.gpu.apply_art(&state.queue, &Art::builtin(look));
        let mut render = |entry, view, meal| {
            output.scene(&state, |target| {
                stage.render(
                    target,
                    entry,
                    view,
                    Controls {
                        meal,
                        ..Default::default()
                    },
                )
            })
        };
        let bare = render(None, View::Hand, None)?;
        let ground = render(None, View::Drop, None)?;
        let mut servings = 0;
        for entry in entries.iter().filter(|e| consumable_stack(e.stack)) {
            let key = format!("{name}-{}-{}", entry.stack.id, entry.stack.meta);
            let hand = render(Some(entry), View::Hand, None)?;
            let bite = render(Some(entry), View::Hand, Some(0.5))?;
            let drop = render(Some(entry), View::Drop, None)?;
            let standing = render(Some(entry), View::Explorer, None)?;
            let eating = render(Some(entry), View::Explorer, Some(0.5))?;
            assert!(visibly_different(&bare, &hand), "empty hand {key}");
            assert!(visibly_different(&hand, &bite), "static serving {key}");
            assert!(visibly_different(&drop, &ground), "missing drop {key}");
            assert!(visibly_different(&standing, &eating), "static peer {key}");
            capture(&key, &bite)?;
            capture(&format!("{key}-hand"), &hand)?;
            capture(&format!("{key}-drop"), &drop)?;
            capture(&format!("{key}-peer"), &eating)?;
            servings += 1;
        }
        assert!(servings >= 107, "missing servings in {name}: {servings}");

        let mut model = |block| {
            output.scene(&state, |target| {
                stage.render(
                    target,
                    None,
                    View::Model,
                    Controls {
                        state: block,
                        ..Default::default()
                    },
                )
            })
        };
        let empty = model(None)?;
        for stem in [Block::PumpkinStem, Block::MelonStem] {
            let mut seen = Vec::new();
            for block in (0..=7)
                .map(|age| stem.stem_at(age))
                .chain((0..4).map(|turn| stem.attached_stem(turn)))
            {
                let frame = model(Some(block))?;
                let key = format!("{name}-{block:?}");
                capture(&key, &frame)?;
                assert!(visibly_different(&frame, &empty), "empty {key}");
                for other in &seen {
                    assert!(visibly_different(&frame, other), "duplicate {key}");
                }
                seen.push(frame);
            }
        }
        for (sprout, ripe) in [
            (Block::carrots(0), Block::carrots(7)),
            (Block::potatoes(0), Block::potatoes(7)),
            (Block::beetroots(0), Block::beetroots(3)),
            (Block::wheat(0), Block::wheat(7)),
        ] {
            let first = model(Some(sprout))?;
            let last = model(Some(ripe))?;
            capture(&format!("{name}-{sprout:?}"), &first)?;
            capture(&format!("{name}-{ripe:?}"), &last)?;
            assert!(visibly_different(&first, &empty));
            assert!(visibly_different(&last, &empty));
            assert!(visibly_different(&first, &last), "{name}-{ripe:?}");
        }
    }
    Ok(())
}
