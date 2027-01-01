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

pub(super) fn names(coat: Coat) -> [&'static str; 2] {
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

pub(super) fn plain() -> Coat {
    Coat {
        color: Color::White,
        marking: Marking::Plain,
    }
}

pub(super) fn parse_coat<'a>(mut args: impl Iterator<Item = &'a str>) -> Result<Coat> {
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
        color: color.unwrap_or(plain().color),
        marking: marking.unwrap_or(plain().marking),
    })
}

pub(super) fn plates(shell: bool) -> &'static [&'static str] {
    if shell { &PLATES[1..] } else { &PLATES }
}

fn plate_stack(material: Armor, shell: bool) -> Option<Stack> {
    if shell {
        (526..=530)
            .find(|&id| Armor::nautilus(id) == Some(material))
            .map(Stack::one)
    } else {
        Some(Stack::one(material as u16))
    }
}

pub(super) fn plate(name: &str, shell: bool) -> Result<Stack> {
    let material = parse(Some(name), &PLATES, &Armor::ALL)?;
    plate_stack(material, shell).context("Nautiluses require metal or diamond armor")
}

pub(super) fn harness(color: u8) -> Stack {
    Stack {
        meta: u64::from(color),
        ..Stack::one(708)
    }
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
    form: &mut Form,
    young: bool,
    gear: &mut Tack,
) {
    if kind == Creature::Horse {
        let mut coat = form.horse().unwrap();
        select(ui, "Coat", &mut coat.color, &COATS, &Color::ALL);
        select(ui, "Marks", &mut coat.marking, &MARKINGS, &Marking::ALL);
        *form = Form::Horse(coat);
    }
    let ghast = kind == Creature::HappyGhast;
    if !young && (ghast || TackSlot::can_decorate(kind)) {
        let colors = rustcraft_survival::fish::COLORS;
        let mut dye = if ghast { gear.harness() } else { gear.carpet() };
        egui::ComboBox::from_label(if ghast { "Harness" } else { "Carpet" })
            .selected_text(dye.map_or("None", |i| colors[usize::from(i)]))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut dye, None, "None");
                for (i, name) in colors.iter().enumerate() {
                    ui.selectable_value(&mut dye, Some(i as u8), *name);
                }
            });
        *gear = Tack {
            saddle: None,
            armor: dye.map(|d| if ghast { harness(d) } else { carpet(d) }),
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
            for (material, name) in Armor::ALL.into_iter().zip(PLATES) {
                if plate_stack(material, kind.nautilus()).is_some() {
                    ui.selectable_value(&mut armor, Some(material), name);
                }
            }
        });
    if armor != prev {
        gear.armor = armor.and_then(|material| plate_stack(material, kind.nautilus()));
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
