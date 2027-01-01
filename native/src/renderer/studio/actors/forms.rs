//! Parse, list and write the same appearance used for a live creature.
#[cfg(not(target_arch = "wasm32"))]
use super::egui;
use super::{Context, Creature, Result, bail};
use rustcraft_survival::life::{Form, Swallowed};

/// Non-resident choices for Studio. Only the applicable cue is representable.
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub(crate) enum Preset {
    #[default]
    Plain,
    Bonded,
    Rainbow,
    Saddled,
    Powered,
    Cracks(u8),
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq)]
pub(crate) struct Appearance {
    pub form: Form,
    pub preset: Preset,
}

impl Appearance {
    pub fn single(form: Form) -> Self {
        Self {
            form,
            ..Default::default()
        }
    }

    pub fn adult_only(self) -> bool {
        matches!(self.preset, Preset::Saddled | Preset::Powered)
    }

    pub fn bonded(self) -> bool {
        self.preset == Preset::Bonded
    }

    pub fn variant(self, kind: Creature) -> u8 {
        match (self.form, self.preset) {
            (_, Preset::Cracks(level)) => level,
            (Form::Cube { units: 3 }, _) => 1,
            (Form::Cube { units: 2 }, _) => {
                if kind == Creature::Slime {
                    2
                } else {
                    1
                }
            }
            _ => self.form.coat(),
        }
    }

    pub fn choose(
        k: Creature,
        young: bool,
        skin: u8,
        voice: u8,
        held: Option<u8>,
        bonded: bool,
    ) -> Self {
        use Creature::*;
        let form = match k {
            Slime | MagmaCube => Form::Cube {
                units: match (young, k, skin) {
                    (true, _, _) => 1,
                    (_, _, 0) => 4,
                    (_, Slime, 1) => 3,
                    _ => 2,
                },
            },
            IronGolem => Form::Natural,
            // A Studio cast has no nearby player to wake the walker.
            // Show the lit eyes on the turntable and during a stride.
            Creaking => Form::Creaking {
                rooted: false,
                still: false,
                awake: true,
            },
            CopperGolem => Form::Copper {
                stage: skin,
                carrying: held.is_some(),
            },
            SulfurCube => held.map_or(Form::Natural, |slot| {
                Form::Sulfur(Swallowed::ALL[usize::from(slot)])
            }),
            _ => Form::breed(k, skin, voice),
        };
        let preset = if bonded {
            Preset::Bonded
        } else if k == IronGolem && skin != 0 {
            Preset::Cracks(skin)
        } else {
            Preset::Plain
        };
        Self { form, preset }
    }

    fn held(self) -> Option<u8> {
        match self.form {
            Form::Copper { carrying: true, .. } => Some(0),
            Form::Sulfur(material) => Some(material as u8),
            _ => None,
        }
    }
}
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

pub(super) fn parse<'a>(
    k: Creature,
    young: bool,
    mut words: impl Iterator<Item = &'a str>,
) -> Result<Appearance> {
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
    Ok(Appearance::choose(
        k,
        young,
        skin.unwrap_or(0),
        voice.unwrap_or(0),
        held,
        bonded,
    ))
}

pub(super) fn write(line: &mut String, kind: Creature, young: bool, look: Appearance) {
    let variant = look.variant(kind);
    if variant != 0
        && let Some(name) = kind.coats_at(young).get(usize::from(variant))
    {
        line.push_str(&format!(" variant {name}"));
    }
    if kind.bondable_at(young) && look.bonded() {
        line.push_str(" bonded");
    }
    if !young && let Some(index) = look.held() {
        line.push_str(&format!(" carrying {}", carrying(kind)[usize::from(index)]));
    }
    let voice = look.form.voice();
    if voice != 0 {
        line.push_str(&format!(" voice {}", kind.voices()[usize::from(voice)]));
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
pub(super) fn controls(ui: &mut egui::Ui, kind: Creature, young: bool, look: &mut Appearance) {
    let mut coat = look.variant(kind);
    let mut voice = look.form.voice();
    let mut bonded = kind.bondable_at(young) && look.bonded();
    for (title, list, current) in [
        ("Variant", kind.coats_at(young), &mut coat),
        ("Voice", kind.voices(), &mut voice),
    ] {
        if usize::from(*current) >= list.len() {
            *current = 0;
        }
        if list.is_empty() {
            continue;
        }
        egui::ComboBox::from_label(title)
            .selected_text(list[usize::from(*current)])
            .show_ui(ui, |ui| {
                for (i, &name) in list.iter().enumerate() {
                    ui.selectable_value(current, i as u8, name);
                }
            });
    }
    if kind.bondable_at(young) {
        ui.checkbox(&mut bonded, "Bonded");
    }
    let mut held = None;
    if !young && !carrying(kind).is_empty() {
        let items = carrying(kind);
        held = look.held();
        egui::ComboBox::from_label("Carrying")
            .selected_text(held.map_or("None", |i| items[usize::from(i)]))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut held, None, "None");
                for (i, &name) in items.iter().enumerate() {
                    ui.selectable_value(&mut held, Some(i as u8), name);
                }
            });
    }
    let mut chosen = Appearance::choose(kind, young, coat, voice, held, bonded);
    if look.adult_only() {
        chosen.preset = look.preset;
    }
    *look = chosen;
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
            for coat in 0..k.coats_at(young).len().max(1) as u8 {
                for voice in 0..k.voices().len().max(1) as u8 {
                    let worn = if young { 0 } else { carrying(k).len() };
                    for item in 0..=worn as u8 {
                        for bonded in [false, true]
                            .into_iter()
                            .filter(|&b| !b || k.bondable_at(young))
                        {
                            let look = Appearance::choose(
                                k,
                                young,
                                coat,
                                voice,
                                item.checked_sub(1),
                                bonded,
                            );
                            let mut line = String::new();
                            write(&mut line, k, young, look);
                            assert_eq!(
                                parse(k, young, line.split_whitespace())?,
                                look,
                                "{k:?} {line}"
                            );
                        }
                    }
                }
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
