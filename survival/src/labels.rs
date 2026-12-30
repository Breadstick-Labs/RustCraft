//! Item names shared by the graphical and text inventories.
use crate::{Components, Stack, item};

pub mod tooltip;
pub use crate::Durability;
pub fn durability(stack: Stack) -> Option<Durability> {
    stack.durability()
}

impl std::fmt::Display for Durability {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let percent = 100 * u32::from(self.remaining) / u32::from(self.total);
        write!(f, "Durability {}/{} ", self.remaining, self.total)?;
        if percent == 0 && self.remaining > 0 {
            f.write_str("(<1%)")
        } else {
            write!(f, "({percent}%)")
        }
    }
}

use rustcraft_voxel::wood;

fn elixir_title(s: Stack) -> String {
    use crate::alchemy::{Delivery, Formula, Kind};
    let Some((recipe, form)) = Formula::read(s) else {
        return "Unknown bottle".into();
    };
    let prefix = match form {
        Delivery::Drink | Delivery::Tipped => "",
        Delivery::Splash => "Splash ",
        Delivery::Lingering => "Lingering ",
    };
    let kind = recipe.kind();
    let name = kind.name();
    match kind {
        Kind::Water if form != Delivery::Tipped => format!("{prefix}Water Bottle"),
        Kind::Water | Kind::Mundane | Kind::Awkward | Kind::Thick | Kind::Uncraftable => {
            if form == Delivery::Tipped {
                format!("Tipped Arrow ({name})")
            } else if s.id == 373 && s.meta == 8192 {
                "Legacy Mundane Potion".into()
            } else {
                format!("{prefix}{name} Potion")
            }
        }
        _ if form == Delivery::Tipped => format!("Arrow of {name}"),
        _ => format!("{prefix}Potion of {name}"),
    }
}

fn elixir(s: Stack) -> String {
    use crate::alchemy::{Formula, Grade, Kind};
    let mut label = elixir_title(s);
    if let Some((recipe, form)) = Formula::read(s)
        && let Some(dose) = recipe.doses(form).next()
    {
        let kind = recipe.kind();
        if kind == Kind::TurtleMaster {
            label.push_str(if recipe.grade() == Grade::Strong {
                " (Slowness VI, Resistance IV)"
            } else {
                " (Slowness IV, Resistance III)"
            });
        } else if recipe.grade() == Grade::Strong {
            label.push_str(if dose.amplifier == 3 { " IV" } else { " II" });
        }
        if dose.ticks > 1 {
            let seconds = dose.ticks / 20;
            label.push_str(&format!(" {}:{:02}", seconds / 60, seconds % 60));
        }
    }
    label
}

pub(crate) fn variant_name(s: Stack) -> String {
    if let Some(flag) = s.shield_banner() {
        let base = variant_name(flag);
        return format!("{} Shield", base.trim_end_matches(" Banner"));
    }
    if s.is_ominous_banner() {
        return "Ominous Banner".into();
    }
    if matches!(
        s.id,
        373 | crate::alchemy::LINGERING | crate::alchemy::TIPPED
    ) {
        return elixir(s);
    }
    // Studio also renders installed door surfaces separately from the
    // portable stack. They share the species data, without a player slot.
    if s.id == 64
        && s.meta != 0
        && let Some(kind) = wood::get(s.meta)
    {
        return format!("{} Door Block", kind.name);
    }
    if let Some(name) = crate::creative::variant(s.id, s.meta) {
        return name.to_owned();
    }
    let base = item(s.id).map_or("?", |it| it.name);
    let components = s.components();
    if let Some(Components::Hive {
        residents, honey, ..
    }) = components
        && (residents != 0 || honey != 0)
    {
        return format!("{base} · Honey {honey}/5 · Bees {residents}/3");
    }
    if let Some([r, g, b]) = crate::life::horses::Armor::tint(s)
        .or_else(|| s.wolf_tint())
        .or_else(|| s.leather_tint())
    {
        return format!("{base} #{r:02X}{g:02X}{b:02X}");
    }
    if s.id == 524
        && let Some(Components::Pond { coat, young, .. }) = components
    {
        let coat = crate::life::Creature::Axolotl.coats()[usize::from(coat)];
        let age = if young { "Young " } else { "" };
        return format!("Bucket of {age}{coat} Axolotl");
    }
    if let Some(detail) = crate::fish::Fish::bucket_detail(s) {
        return if s.id == crate::fish::SALMON_BUCKET {
            format!("Bucket of {detail} Salmon")
        } else {
            format!("{detail} Bucket")
        };
    }
    match components {
        Some(Components::DragonEgg) => return format!("Ender Dragon {base}"),
        Some(Components::Egg(egg)) => return format!("{} {base}", egg.name),
        _ => {}
    }
    if s.is_quarry() && s.meta != 0 {
        return "?".into();
    }
    base.to_owned()
}

pub fn name(stack: Option<Stack>) -> String {
    stack.map_or_else(String::new, |s| {
        let base = item(s.id).map_or("?", |it| it.name);
        let data = s.components();
        let label = if let Some(Components::Knowledge([Some(first), second])) = data {
            let names = std::iter::once(first)
                .chain(second)
                .filter_map(|key| crate::recipe_by_key(key.as_str()))
                .map(|r| name(Some(r.output)))
                .collect::<Vec<_>>();
            format!("{base} · {}", names.join(" + "))
        } else if let Some(Components::Light(Some(level))) = data {
            format!("{base} {level}")
        } else if matches!(
            s.id,
            373 | crate::alchemy::LINGERING | crate::alchemy::TIPPED
        ) {
            variant_name(s)
        } else if s.id == 677 {
            // Single-line labels have no separate effect tooltip.
            tooltip::omen_rank(s.meta)
                .map_or_else(|| "?".to_owned(), |rank| format!("{base}{rank}"))
        } else if let Some(Components::Map {
            sheet,
            dimension: Some(dimension),
        }) = data
        {
            format!("{base} · {dimension:?} #{sheet}")
        } else if s.id == 403 {
            // The same rank must be readable in the hotbar, guide and
            // trade prompt, including after an anvil has recorded work.
            let mut label = base.to_owned();
            for (name, level) in s.spells().names() {
                label.push_str(" · ");
                label.push_str(name);
                label.push_str(tooltip::rank(level));
            }
            label
        } else if s.spells().0 != 0 {
            if s.shield_bits() != 0 {
                format!("Enchanted {}", variant_name(s))
            } else {
                format!("Enchanted {base}")
            }
        } else {
            variant_name(s)
        };
        if s.count == 1 {
            label
        } else {
            format!("{label} ×{}", s.count)
        }
    })
}

/// Inventory details only. The HUD and recipe index keep the short item name.
pub fn append_pot_materials(label: &mut String, stack: Stack) {
    use std::fmt::Write;
    if stack.meta != 0
        && let Some([back, left, right, front]) = stack.pot_sides()
    {
        for (face, id) in [
            ("Front", front),
            ("Left", left),
            ("Right", right),
            ("Back", back),
        ] {
            let material = item(id).expect("registered pot material").name;
            write!(label, "\n{face} · {material}").unwrap();
        }
    }
}

#[test]
fn grass_variants_have_distinct_inventory_and_search_labels() {
    for (meta, label) in [(0, "Tall grass"), (1, "Grass tuft"), (2, "Fern")] {
        let stack = Stack {
            meta,
            ..Stack::one(31)
        };
        assert_eq!(name(Some(stack)), label);
        if meta != 0 {
            assert!(
                crate::creative::search(label)
                    .any(|(_, s, entry)| s.id == stack.id && s.meta == meta && entry == label)
            );
        }
    }
}

#[test]
fn displayed_points_follow_actual_wear_through_the_last_use() {
    for def in crate::ITEMS {
        let mut slot = Some(Stack::one(def.id));
        if def.wear == 0 {
            assert_eq!(durability(slot.unwrap()), None);
            continue;
        }
        let total = def.wear;
        for remaining in (1..=total).rev() {
            let display = durability(slot.unwrap()).unwrap();
            assert_eq!(display, Durability { remaining, total });
            assert!(!display.to_string().ends_with("(0%)"));
            crate::wear_tool(&mut slot, 1);
        }
        assert!(slot.is_none());
    }
}
