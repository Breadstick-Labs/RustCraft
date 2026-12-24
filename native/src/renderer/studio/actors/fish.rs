//! The bench and film scripts use the same sizes, colors and stable
//! presets as buckets and natural fish.
use super::*;
use rustcraft_survival::fish::{COLORS, Fish, PRESETS, Pattern, Puff, Size, Tropical};
use serde_json::json;

pub(super) fn standard(kind: Creature) -> Option<Fish> {
    Some(match kind {
        Creature::Cod => Fish::Cod,
        Creature::Salmon => Fish::Salmon(Size::Medium),
        Creature::Pufferfish => Fish::Pufferfish(Puff::Calm),
        Creature::TropicalFish => Fish::Tropical(PRESETS[0].1),
        _ => return None,
    })
}

fn preset(name: &str) -> String {
    name.replace(' ', "_")
}

pub(super) fn properties(fish: Fish, row: &mut serde_json::Value) {
    row["swim"] = json!(true);
    match fish {
        Fish::Cod => (),
        Fish::Salmon(_) => row["sizes"] = json!(Size::ALL.map(|x| format!("{x:?}"))),
        Fish::Pufferfish(_) => row["puffs"] = json!(Puff::ALL.map(|x| format!("{x:?}"))),
        Fish::Tropical(_) => {
            row["patterns"] = json!(Pattern::ALL.map(|x| format!("{x:?}")));
            row["colors"] = json!(COLORS);
            row["presets"] = json!(PRESETS.map(|(name, _)| preset(name)));
        }
    }
}

fn named<T: Copy + std::fmt::Debug>(choices: &[T], name: &str) -> Result<T> {
    choices
        .iter()
        .copied()
        .find(|x| format!("{x:?}") == name)
        .with_context(|| format!("Unknown fish option '{name}'. See actors list"))
}

pub(super) fn parse<'a>(fish: Fish, mut opts: impl Iterator<Item = &'a str>) -> Result<Fish> {
    let Some(key) = opts.next() else {
        return Ok(fish);
    };
    let value = opts.next().context("Expected a fish appearance value")?;
    let result = match (fish, key) {
        (Fish::Salmon(_), "size") => Fish::Salmon(named(&Size::ALL, value)?),
        (Fish::Pufferfish(_), "puff") => Fish::Pufferfish(named(&Puff::ALL, value)?),
        (Fish::Tropical(_), "preset") => Fish::Tropical(
            PRESETS
                .iter()
                .find(|(name, _)| preset(name) == value)
                .with_context(|| format!("Unknown tropical fish '{value}'. See actors list"))?
                .1,
        ),
        (Fish::Tropical(_), "pattern") => {
            let pattern = named(&Pattern::ALL, value)?;
            let mut colors = [0, 7];
            let mut seen = [false; 2];
            while let Some(opt) = opts.next() {
                let i = match opt {
                    "base" => 0,
                    "accent" => 1,
                    _ => bail!("Expected base or accent after a pattern"),
                };
                ensure!(!seen[i], "Duplicate fish color '{opt}'");
                seen[i] = true;
                colors[i] = opts
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|&c| c < 16)
                    .context("Fish colors run from 0 to 15")?;
            }
            Fish::Tropical(Tropical::new(pattern, colors[0], colors[1]).unwrap())
        }
        _ => bail!("Unsupported fish option '{key}'"),
    };
    ensure!(opts.next().is_none(), "Choose a single fish appearance");
    Ok(result)
}

pub(super) fn snippet(fish: Fish) -> String {
    match fish {
        Fish::Cod => String::new(),
        Fish::Salmon(size) => format!(" size {size:?}"),
        Fish::Pufferfish(puff) => format!(" puff {puff:?}"),
        Fish::Tropical(t) => match t.name() {
            Some(name) => format!(" preset {}", preset(name)),
            None => format!(
                " pattern {:?} base {} accent {}",
                t.pattern,
                t.base(),
                t.detail()
            ),
        },
    }
}

fn choice<T: Copy + PartialEq + std::fmt::Debug>(
    ui: &mut egui::Ui,
    key: &str,
    selected: &mut T,
    options: &[T],
) {
    egui::ComboBox::from_label(key)
        .selected_text(format!("{selected:?}"))
        .show_ui(ui, |ui| {
            for &v in options {
                ui.selectable_value(selected, v, format!("{v:?}"));
            }
        });
}

fn color(ui: &mut egui::Ui, key: &str, mut current: u8) -> u8 {
    egui::ComboBox::from_label(key)
        .selected_text(COLORS[usize::from(current)])
        .show_ui(ui, |ui| {
            for (n, name) in COLORS.iter().enumerate() {
                ui.selectable_value(&mut current, n as u8, *name);
            }
        });
    current
}

pub(super) fn controls(ui: &mut egui::Ui, fish: &mut Fish) {
    match fish {
        Fish::Cod => {
            ui.label("Cod");
        }
        Fish::Salmon(size) => choice(ui, "Size", size, &Size::ALL),
        Fish::Pufferfish(puff) => choice(ui, "Inflation", puff, &Puff::ALL),
        Fish::Tropical(t) => {
            egui::ComboBox::from_id_salt("tropical-presets")
                .selected_text(t.name().unwrap_or("Custom pattern"))
                .show_ui(ui, |ui| {
                    for (name, v) in PRESETS {
                        ui.selectable_value(t, v, name);
                    }
                });
            choice(ui, "Pattern", &mut t.pattern, &Pattern::ALL);
            let base = color(ui, "Base", t.base());
            let detail = color(ui, "Accent", t.detail());
            *t = Tropical::new(t.pattern, base, detail).unwrap();
        }
    }
    ui.label("Play to see the swimming stroke.");
}
