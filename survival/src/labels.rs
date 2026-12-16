//! Item names shared by the graphical and text inventories.
use crate::{Stack, item};

pub(crate) fn variant_name(s: Stack) -> String {
    let base = item(s.id).map_or("?", |it| it.name);
    let meta = s.meta as usize & 15;
    let dyes = [
        "White",
        "Orange",
        "Magenta",
        "Light blue",
        "Yellow",
        "Lime",
        "Pink",
        "Gray",
        "Light gray",
        "Cyan",
        "Purple",
        "Blue",
        "Brown",
        "Green",
        "Red",
        "Black",
    ];
    let prefix = match s.id {
        31 if meta == 1 => return "Grass tuft".into(),
        31 if meta == 2 => return "Fern".into(),
        35 => dyes[meta],
        351 => dyes[15 - meta],
        44 | 43 => [
            "Stone",
            "Sandstone",
            "Wood",
            "Cobblestone",
            "Brick",
            "Stone brick",
        ]
        .get(meta)
        .copied()
        .unwrap_or(""),
        6 | 17 | 18 => ["Oak", "Spruce", "Birch"].get(meta).copied().unwrap_or(""),
        98 if meta == 1 => "Mossy",
        98 if meta == 2 => "Cracked",
        263 if meta == 1 => return "Charcoal".into(),
        _ => "",
    };
    if prefix.is_empty() {
        base.to_owned()
    } else {
        format!("{prefix} {base}")
    }
}

pub fn name(stack: Option<Stack>) -> String {
    stack.map_or_else(String::new, |s| {
        let base = item(s.id).map_or("?", |it| it.name);
        let label = if s.id == 373 {
            crate::alchemy::bottle_meta(s)
                .and_then(crate::alchemy::dose)
                .map_or_else(
                    || {
                        match s.meta {
                            0 => "Water bottle",
                            16 => "Awkward potion",
                            32 => "Thick potion",
                            64 | 8192 => "Mundane potion",
                            16384 => "Splash water bottle",
                            _ => "Unknown bottle",
                        }
                        .into()
                    },
                    |d| {
                        format!(
                            "{:?} {}{}",
                            d.effect,
                            d.amplifier + 1,
                            if d.splash { " splash" } else { "" }
                        )
                    },
                )
        } else if let Some(dimension) = s.map_dimension() {
            format!("{base} · {dimension:?} #{}", s.meta as u16)
        } else if s.spells().0 != 0 {
            format!("Enchanted {base}")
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
