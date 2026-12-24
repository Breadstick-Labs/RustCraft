//! Parse, list and write the same appearance used for a live creature.
#[cfg(not(target_arch = "wasm32"))]
use super::egui;
use super::{Context, Creature, Result, bail};
use serde_json::{Value, json};

pub(super) fn young_form(kind: Creature) -> bool {
    use Creature::*;
    kind.species().young.is_some()
        || matches!(
            kind,
            Spider
                | SnowGolem
                | Skeleton
                | Silverfish
                | Ghast
                | Enderman
                | Creeper
                | CaveSpider
                | Blaze
                | Stray
                | Bogged
                | Breeze
        )
}

pub(super) fn applies(k: Creature) -> bool {
    k.bondable() || !k.coats().is_empty() || !k.voices().is_empty() || !carrying(k).is_empty()
}

// The poppy is independent of copper oxidation. Sulfur's material is
// projected by the simulation without exposing the stored inventory item.
pub(super) fn carrying(kind: Creature) -> &'static [&'static str] {
    match kind {
        Creature::CopperGolem => &["Poppy"],
        Creature::SulfurCube => &[
            "Stone",
            "Wood",
            "Earth",
            "Metal",
            "Coral",
            "Wool",
            "PackedIce",
            "Mushroom",
            "Honeycomb",
            "SoulSand",
            "Tnt",
            "Magma",
            "BlueIce",
        ],
        _ => &[],
    }
}

fn carried_index(kind: Creature, code: u8) -> Option<u8> {
    if code & 16 == 0 {
        return None;
    }
    match kind {
        Creature::CopperGolem => Some(0),
        Creature::SulfurCube => kind.swallowed(code).map(|s| s as u8),
        _ => None,
    }
}

pub(super) fn parse<'a>(
    k: Creature,
    young: bool,
    mut words: impl Iterator<Item = &'a str>,
) -> Result<u8> {
    let mut skin = None;
    let mut voice = None;
    let mut held = None;
    let mut bonded = false;
    while let Some(word) = words.next() {
        let (list, to) = match word {
            "variant" if skin.is_none() => (k.coats_at(young), &mut skin),
            "voice" if voice.is_none() => (k.voices(), &mut voice),
            "carrying" if held.is_none() && !young => (carrying(k), &mut held),
            "bonded" if !bonded && k.bondable_at(young) => {
                bonded = true;
                continue;
            }
            _ => bail!("invalid or duplicate {word} for {}", k.symbol()),
        };
        let value = words.next().context("expected an actor option")?;
        *to = Some(
            list.iter()
                .position(|&name| name == value)
                .with_context(|| {
                    format!(
                        "invalid {word} {value} for {}. Choose from {list:?}",
                        k.symbol()
                    )
                })? as u8,
        );
    }
    Ok(skin.unwrap_or(0)
        | (u8::from(bonded) << 4)
        | (voice.unwrap_or(0) << 5)
        | held.map_or(0, |i| 16 | i))
}

pub(super) fn write(line: &mut String, kind: Creature, young: bool, code: u8) {
    if let Some(name) = kind.coats_at(young).get(usize::from(code & 15))
        && code & 15 != 0
    {
        line.push_str(&format!(" variant {name}"));
    }
    if kind.bondable_at(young) && code & 16 != 0 {
        line.push_str(" bonded");
    }
    if !young && let Some(index) = carried_index(kind, code) {
        line.push_str(&format!(" carrying {}", carrying(kind)[usize::from(index)]));
    }
    if kind.voice(code) != 0 {
        line.push_str(&format!(
            " voice {}",
            kind.voices()[usize::from(kind.voice(code))]
        ));
    }
}

pub(super) fn describe(row: &mut Value, kind: Creature) {
    if !kind.coats().is_empty() {
        row["variants"] = json!(kind.coats());
        if kind.coats() != kind.coats_at(true) {
            row["adult_variants"] = json!(true);
        }
    }
    if !kind.voices().is_empty() {
        row["voices"] = json!(kind.voices());
    }
    if !carrying(kind).is_empty() {
        row["carrying"] = json!(carrying(kind));
    }
    if kind.bondable() {
        row["bonded"] = json!(true);
        if kind.bondable_at(true) {
            row["young_bond"] = json!(true);
        }
        if matches!(kind, Creature::Wolf | Creature::Cat) {
            if kind == Creature::Wolf {
                row["scutes"] = json!(super::scutes::CONDITION);
            }
            row["collars"] = json!(rustcraft_survival::fish::COLORS.map(|v| v.replace(' ', "")));
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn controls(ui: &mut egui::Ui, kind: Creature, young: bool, code: &mut u8) {
    let mut value = kind.appearance(*code, young) | kind.voice(*code) << 5;
    for (title, list, shift, mask) in [
        ("Variant", kind.coats_at(young), 0, 15),
        ("Voice", kind.voices(), 5, 7),
    ] {
        if list.is_empty() {
            continue;
        }
        let mut current = (value >> shift) & mask;
        egui::ComboBox::from_label(title)
            .selected_text(list[usize::from(current)])
            .show_ui(ui, |ui| {
                for (i, &name) in list.iter().enumerate() {
                    ui.selectable_value(&mut current, i as u8, name);
                }
            });
        value = (value & !(mask << shift)) | current << shift;
    }
    if kind.bondable_at(young) {
        let mut bonded = value & 16 != 0;
        ui.checkbox(&mut bonded, "Bonded");
        value = (value & !16) | u8::from(bonded) << 4;
    }
    if !young && !carrying(kind).is_empty() {
        let items = carrying(kind);
        let mut choice = carried_index(kind, value);
        egui::ComboBox::from_label("Carrying")
            .selected_text(choice.map_or("None", |i| items[usize::from(i)]))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut choice, None, "None");
                for (i, &name) in items.iter().enumerate() {
                    ui.selectable_value(&mut choice, Some(i as u8), name);
                }
            });
        let coat = if kind == Creature::CopperGolem {
            value & 15
        } else {
            0
        };
        value = coat | choice.map_or(0, |i| 16 | i);
    }
    *code = value;
}

#[test]
fn options_are_species_bound_and_round_trip() -> Result<()> {
    for &k in Creature::ALL {
        if !applies(k) {
            continue;
        }
        for young in [false, true] {
            if young && !young_form(k) {
                continue;
            }
            for byte in 0..=255 {
                let code = k.appearance(byte, young) | k.voice(byte) << 5;
                let mut line = String::new();
                write(&mut line, k, young, code);
                assert_eq!(
                    parse(k, young, line.split_whitespace())?,
                    code,
                    "{k:?} {line}"
                );
            }
        }
    }
    for (k, young, spec) in [
        (Creature::Donkey, true, "bonded"),
        (Creature::Cat, false, "carrying Poppy"),
        (Creature::CopperGolem, false, "bonded"),
        (Creature::CopperGolem, false, "carrying Tnt"),
        (Creature::SulfurCube, true, "carrying BlueIce"),
        (Creature::SulfurCube, false, "carrying Tnt carrying Tnt"),
        (Creature::Pig, false, "variant Snow"),
        (Creature::Frog, true, "variant Warm"),
        (Creature::Pig, false, "voice Big voice Classic"),
        (Creature::Wolf, false, "voice Moody"),
    ] {
        anyhow::ensure!(
            parse(k, young, spec.split_whitespace()).is_err(),
            "{k:?}: {spec}"
        );
    }
    Ok(())
}
