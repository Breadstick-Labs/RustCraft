//! Item names shared by the graphical and text inventories.
use crate::{Stack, item};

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

fn elixir(s: Stack) -> String {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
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
    let mut label = match kind {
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
    };
    if let Some(dose) = recipe.doses(form).next() {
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
    if matches!(
        s.id,
        373 | crate::alchemy::LINGERING | crate::alchemy::TIPPED
    ) {
        return elixir(s);
    }
    if s.is_quarry() {
        return match (s.id, s.meta) {
            (161, 1) => "Diorite",
            (161, 2) => "Andesite",
            (161, 3) => "Polished Granite",
            (161, 4) => "Polished Diorite",
            (161, 5) => "Polished Andesite",
            (162, 1) => "Chiseled Quartz Block",
            (162, 2) => "Quartz Pillar",
            (162, 3) => "Quartz Bricks",
            (162, 4) => "Smooth Quartz Block",
            (162, 5) => "Nether Quartz Ore",
            (163, 1) => "Red Sandstone",
            (163, 2) => "Chiseled Red Sandstone",
            (163, 3) => "Cut Red Sandstone",
            (163, 4) => "Smooth Red Sandstone",
            (164, 1) => "Diorite Slab",
            (164, 2) => "Granite Slab",
            (164, 3) => "Polished Andesite Slab",
            (164, 4) => "Polished Diorite Slab",
            (164, 5) => "Polished Granite Slab",
            (164, 6) => "Quartz Slab",
            (164, 7) => "Smooth Quartz Slab",
            (164, 8) => "Cut Red Sandstone Slab",
            (164, 9) => "Red Sandstone Slab",
            (164, 10) => "Smooth Red Sandstone Slab",
            (165, 1) => "Diorite Stairs",
            (165, 2) => "Granite Stairs",
            (165, 3) => "Polished Andesite Stairs",
            (165, 4) => "Polished Diorite Stairs",
            (165, 5) => "Polished Granite Stairs",
            (165, 6) => "Quartz Stairs",
            (165, 7) => "Smooth Quartz Stairs",
            (165, 8) => "Red Sandstone Stairs",
            (165, 9) => "Smooth Red Sandstone Stairs",
            (166, 1) => "Diorite Wall",
            (166, 2) => "Granite Wall",
            (166, 3) => "Red Sandstone Wall",
            (167, 1) => "Cobbled Deepslate",
            (167, 2) => "Polished Deepslate",
            (167, 3) => "Deepslate Bricks",
            (167, 4) => "Deepslate Tiles",
            (167, 5) => "Cracked Deepslate Bricks",
            (167, 6) => "Cracked Deepslate Tiles",
            (167, 7) => "Chiseled Deepslate",
            (168, 1) => "Polished Tuff",
            (168, 2) => "Tuff Bricks",
            (168, 3) => "Chiseled Tuff",
            (168, 4) => "Chiseled Tuff Bricks",
            (168, 5) => "Calcite",
            (168, 6) => "Calcite Pillar",
            (168, 7) => "Polished Calcite",
            (168, 8) => "Polished Calcite Bricks",
            (169, 1) => "Deepslate Brick Slab",
            (169, 2) => "Deepslate Tile Slab",
            (169, 3) => "Polished Deepslate Slab",
            (169, 4) => "Polished Tuff Slab",
            (169, 5) => "Tuff Brick Slab",
            (169, 6) => "Tuff Slab",
            (169, 7) => "Calcite Slab",
            (169, 8) => "Polished Calcite Brick Slab",
            (169, 9) => "Polished Calcite Slab",
            (170, 1) => "Deepslate Brick Stairs",
            (170, 2) => "Deepslate Tile Stairs",
            (170, 3) => "Polished Deepslate Stairs",
            (170, 4) => "Polished Tuff Stairs",
            (170, 5) => "Tuff Brick Stairs",
            (170, 6) => "Tuff Stairs",
            (170, 7) => "Calcite Stairs",
            (170, 8) => "Polished Calcite Brick Stairs",
            (170, 9) => "Polished Calcite Stairs",
            (173, 1) => "Deepslate Brick Wall",
            (173, 2) => "Deepslate Tile Wall",
            (173, 3) => "Polished Deepslate Wall",
            (173, 4) => "Polished Tuff Wall",
            (173, 5) => "Tuff Brick Wall",
            (173, 6) => "Tuff Wall",
            (173, 7) => "Calcite Wall",
            (173, 8) => "Polished Calcite Brick Wall",
            (173, 9) => "Polished Calcite Wall",
            (174, 1) => "Polished Basalt",
            (174, 2) => "Smooth Basalt",
            (174, 3) => "Blackstone",
            (174, 4) => "Gilded Blackstone",
            (174, 5) => "Polished Blackstone",
            (174, 6) => "Polished Blackstone Bricks",
            (174, 7) => "Cracked Polished Blackstone Bricks",
            (174, 8) => "Chiseled Polished Blackstone",
            (175, 1) => "Polished Blackstone Brick Slab",
            (175, 2) => "Polished Blackstone Slab",
            (176, 1) => "Polished Blackstone Brick Stairs",
            (176, 2) => "Polished Blackstone Stairs",
            (177, 1) => "Polished Blackstone Brick Wall",
            (177, 2) => "Polished Blackstone Wall",
            (_, 0) => item(s.id).map_or("?", |it| it.name),
            _ => "?",
        }
        .to_owned();
    }
    let base = match s.id {
        5 => "Planks",
        64 if s.meta != 0 => "Door Block",
        324 => "Door",
        204 if s.meta == 1 => return "Block of Stripped Bamboo".into(),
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
        && s.meta < 12
        && let Some(species) = wood::get(s.meta).map(|k| k.name)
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
        138 | 141 if s.meta == 13 => "Bamboo Mosaic",
        64 if s.meta != 0 => wood::get(s.meta).map_or("", |k| k.name),
        5 | 85 | 96 | 107 | 138 | 141 | 324 => wood::get(s.meta).map_or("", |k| k.name),
        6 | 17 | 18 if s.meta < 12 => wood::get(s.meta).map_or("", |k| k.name),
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
        let label = if matches!(
            s.id,
            373 | crate::alchemy::LINGERING | crate::alchemy::TIPPED
        ) {
            variant_name(s)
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
