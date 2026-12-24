//! Turntable controls and script names share the same coat codes.
use super::*;
use rustcraft_survival::{
    Stack,
    life::horses::{Armor, Coat, Color, Marking, Tack},
};
pub(super) const COATS: [&str; 7] = [
    "White",
    "Creamy",
    "Chestnut",
    "Brown",
    "Black",
    "Gray",
    "DarkBrown",
];
pub(super) const MARKINGS: [&str; 5] = ["Plain", "Stockings", "Field", "Spots", "Dots"];
pub(super) const PLATES: [&str; 6] = [
    "Leather",
    "Copper",
    "Iron",
    "Golden",
    "Diamond",
    "Netherite",
];

pub(super) fn names(fleece: u8) -> [&'static str; 2] {
    let coat = Coat::from_code(fleece).expect("valid horse appearance");
    [COATS[coat.color as usize], MARKINGS[coat.marking as usize]]
}

fn parse<T: Copy>(s: Option<&str>, names: &[&str], options: &[T]) -> Result<T> {
    let name = s.context("missing horse appearance name")?;
    names
        .iter()
        .position(|&n| n == name)
        .map(|i| options[i])
        .with_context(|| {
            format!(
                "unknown horse option '{name}', choose from {}",
                names.join(", ")
            )
        })
}

pub(super) fn parse_coat<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<u8> {
    let (mut color, mut marking) = (None, None);
    while let Some(key) = args.next() {
        match key {
            "coat" if color.is_none() => color = Some(parse(args.next(), &COATS, &Color::ALL)?),
            "marking" if marking.is_none() => {
                marking = Some(parse(args.next(), &MARKINGS, &Marking::ALL)?)
            }
            _ => bail!("Invalid or duplicate '{key}'. Horse takes a coat and a marking"),
        }
    }
    Ok(Coat {
        color: color.unwrap_or(Color::White),
        marking: marking.unwrap_or(Marking::Plain),
    }
    .code())
}

pub(super) fn plate(name: &str) -> Result<Stack> {
    Ok(Stack::one(parse(Some(name), &PLATES, &Armor::ALL)? as u16))
}

pub(super) fn carpet(color: u8) -> Stack {
    Stack {
        id: 171,
        meta: u64::from(color),
        count: 1,
    }
}

fn select<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    key: &str,
    value: &mut T,
    names: &[&str],
    options: &[T],
) {
    let index = options.iter().position(|c| *c == *value).unwrap();
    egui::ComboBox::from_label(key)
        .selected_text(names[index])
        .show_ui(ui, |ui| {
            for (&option, &name) in options.iter().zip(names) {
                ui.selectable_value(value, option, name);
            }
        });
}
pub(super) fn controls(
    ui: &mut egui::Ui,
    kind: Creature,
    code: &mut u8,
    young: bool,
    gear: &mut Tack,
) {
    if kind == Creature::Horse {
        let mut coat = Coat::from_code(*code).unwrap();
        select(ui, "Coat", &mut coat.color, &COATS, &Color::ALL);
        select(ui, "Marks", &mut coat.marking, &MARKINGS, &Marking::ALL);
        *code = coat.code();
    }
    if !young && TackSlot::can_decorate(kind) {
        let colors = rustcraft_survival::fish::COLORS;
        let mut dye = gear.carpet();
        egui::ComboBox::from_label("Carpet")
            .selected_text(dye.map_or("None", |i| colors[usize::from(i)]))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut dye, None, "None");
                for (i, name) in colors.iter().enumerate() {
                    ui.selectable_value(&mut dye, Some(i as u8), *name);
                }
            });
        *gear = Tack {
            saddle: None,
            armor: dye.map(carpet),
        };
        return;
    }
    if young || !TackSlot::Saddle.allowed(kind) {
        *gear = Tack::default();
        return;
    }
    let mut saddle = gear.saddle.is_some();
    if ui.checkbox(&mut saddle, "Saddle").changed() {
        gear.saddle = saddle.then(|| Stack::one(329));
    }
    if !TackSlot::Armor.allowed(kind) {
        gear.armor = None;
        return;
    }
    let mut armor = gear.material();
    let prev = armor;
    egui::ComboBox::from_label("Armor")
        .selected_text(armor.map_or("None", |v| {
            PLATES[Armor::ALL.iter().position(|m| *m == v).unwrap()]
        }))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut armor, None, "None");
            for (kind, name) in Armor::ALL.into_iter().zip(PLATES) {
                ui.selectable_value(&mut armor, Some(kind), name);
            }
        });
    if armor != prev {
        gear.armor = armor.map(|kind| Stack::one(kind as u16));
    }
    if let Some(piece) = gear.armor.as_mut().filter(|s| s.id == 512) {
        let mut rgb = Armor::tint(*piece).unwrap_or([159, 87, 52]);
        ui.horizontal(|ui| {
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                *piece = Armor::dye(Stack::one(512), &[rgb]).unwrap();
            }
            if ui.button("Clear dye").clicked() {
                piece.meta = 0;
            }
        });
    }
}
