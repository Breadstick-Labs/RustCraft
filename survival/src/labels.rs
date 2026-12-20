//! Item names shared by the graphical and text inventories.
use crate::{Stack, item};

/// The catalog stores the last *surviving* damage value. Show wear points,
/// since a single action may spend more than one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Durability {
    pub remaining: u16,
    pub total: u16,
}

pub fn durability(stack: Stack) -> Option<Durability> {
    let wear = item(stack.id)?.wear;
    if wear == 0 {
        return None;
    }
    let total = wear + 1;
    Some(Durability {
        remaining: total.saturating_sub(stack.damage()),
        total,
    })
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

const WOOD: [&str; 12] = [
    "Oak", "Spruce", "Birch", "Jungle", "Acacia", "Dark Oak", "Mangrove", "Cherry", "Pale Oak",
    "Poplar", "Crimson", "Warped",
];

pub(crate) fn variant_name(s: Stack) -> String {
    let base = match s.id {
        5 => "Planks",
        137 | 138 => "Slab",
        140 | 141 => "Stairs",
        _ => item(s.id).map_or("?", |it| it.name),
    };
    if let Some([r, g, b]) = crate::life::horses::Armor::tint(s) {
        return format!("{base} #{r:02X}{g:02X}{b:02X}");
    }
    if let Some(detail) = crate::fish::Fish::bucket_detail(s) {
        return if s.id == crate::fish::SALMON_BUCKET {
            format!("Bucket of {detail} Salmon")
        } else {
            format!("{detail} Bucket")
        };
    }
    let meta = s.meta as usize & 15;
    if matches!(s.id, 17 | 151..=153)
        && let Some(species) = WOOD.get(meta)
    {
        let stripped = if matches!(s.id, 151 | 153) {
            "Stripped "
        } else {
            ""
        };
        let form = match (matches!(s.id, 17 | 151), matches!(meta, 10 | 11)) {
            (true, false) => "Log",
            (true, true) => "Stem",
            (false, false) => "Wood",
            (false, true) => "Hyphae",
        };
        return format!("{stripped}{species} {form}");
    }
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
        35 | 145..=148 | 159 | 160 | 171 | 235 | 251..=253 => dyes[meta],
        26 | 355 => dyes[rustcraft_voxel::Block::bed_wool(meta as u8) as usize],
        351 => dyes[15 - meta],
        383 => crate::eggs::from_meta(s.meta).map_or("", |egg| egg.name),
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
        150 => [
            "Brick",
            "Cobblestone",
            "End Stone Brick",
            "Mossy Cobblestone",
            "Mossy Stone Brick",
            "Nether Brick",
            "Red Nether Brick",
            "Sandstone",
            "Stone Brick",
        ]
        .get(meta)
        .copied()
        .unwrap_or(""),
        137 => [
            "Mossy Cobblestone",
            "Mossy Stone Brick",
            "Smooth Sandstone",
            "End Stone Brick",
            "Nether Brick",
            "Red Nether Brick",
            "Smooth Stone",
            "Cut Sandstone",
        ]
        .get(meta)
        .copied()
        .unwrap_or(""),
        140 => [
            "Stone",
            "Mossy Cobblestone",
            "Mossy Stone Brick",
            "Sandstone",
            "Smooth Sandstone",
            "End Stone Brick",
            "Red Nether Brick",
        ]
        .get(meta)
        .copied()
        .unwrap_or(""),
        157 => {
            return [
                "Crimson Nylium",
                "Warped Nylium",
                "Nether Wart Block",
                "Warped Wart Block",
                "Shroomlight",
            ]
            .get(meta)
            .copied()
            .unwrap_or(base)
            .into();
        }
        158 => {
            return [
                "Crimson Fungus",
                "Warped Fungus",
                "Crimson Roots",
                "Warped Roots",
                "Nether Sprouts",
                "Weeping Vines",
                "Twisting Vines",
            ]
            .get(meta)
            .copied()
            .unwrap_or(base)
            .into();
        }
        6 if meta == 6 => return "Mangrove Propagule".into(),
        18 if meta == 9 => "Yellow Poplar",
        18 if meta == 10 => "Orange Poplar",
        18 if meta == 11 => "Red Poplar",
        5 | 6 | 17 | 18 | 138 | 141 => WOOD.get(meta).copied().unwrap_or(""),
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
                        if d.effect == crate::alchemy::Effect::WaterBreathing {
                            return format!(
                                "{}Water Breathing {}:00",
                                if d.splash { "Splash " } else { "" },
                                d.ticks / 1200
                            );
                        }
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

#[test]
fn displayed_points_follow_actual_wear_through_the_last_use() {
    for def in crate::ITEMS {
        let mut slot = Some(Stack::one(def.id));
        if def.wear == 0 {
            assert_eq!(durability(slot.unwrap()), None);
            continue;
        }
        let total = def.wear + 1;
        for remaining in (1..=total).rev() {
            let display = durability(slot.unwrap()).unwrap();
            assert_eq!(display, Durability { remaining, total });
            assert!(!display.to_string().ends_with("(0%)"));
            crate::wear_tool(&mut slot, 1);
        }
        assert!(slot.is_none());
    }
}
