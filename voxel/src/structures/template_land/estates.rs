use super::*;

pub(super) fn village(b: &mut Brush, site: Site, biome: Biome) {
    let kind = site.kind;
    let v = b.variant();
    let abandoned = kind == AbandonedVillage;
    let path = if abandoned { MossyCobblestone } else { Gravel };
    let (style, cache, mason, home_turns): (&str, usize, &str, &[u64]) = match biome {
        Biome::Taiga => ("taiga", 3, "masons_house_1", &[3, 3, 3, 1, 0]),
        Biome::IcePlains => ("snowy", 6, "masons_house_2", &[1, 3, 1, 0, 0, 0, 0, 0]),
        Biome::Desert => ("desert", 4, "mason_1", &[0, 0, 1, 1, 3, 0, 0, 3]),
        Biome::Savanna => ("savanna", 2, "mason_1", &[1, 1, 1, 1, 2, 0, 1, 0]),
        _ => ("plains", 7, "masons_house_1", &[0; 8]),
    };
    let root = format!("village/{style}/{}", if abandoned { "zombie/" } else { "" });
    // Relative town-center weights are the same for occupied and abandoned lots.
    let centers: &[u8] = match biome {
        Biome::Taiga => &[1, 2],
        Biome::IcePlains => &[1, 1, 2, 3, 3, 3],
        Biome::Desert => &[1, 1, 2, 2, 3],
        Biome::Savanna => &[1, 1, 2, 3, 3, 3, 4, 4, 4],
        _ => &[1, 2, 3, 4],
    };
    let center = centers[(v % centers.len() as u64) as usize];
    let square = if style == "plains" && center == 4 {
        "fountain_01".to_owned()
    } else {
        format!("meeting_point_{center}")
    };
    // Keep the gravel roads that villagers use as spawn locations. The
    // zombie templates lose their remaining doors and use mossy paving.
    b.fill([-22, 0, -1], [22, 0, 1], path);
    b.fill([-1, 0, -22], [1, 0, 22], path);
    let mut lots = [(-16, -10), (16, -10), (-16, 10), (17, 8)];
    if style == "plains" {
        lots[0] = (-11, -9);
    }
    for (x, z) in lots {
        b.fill([x.min(0), 0, z - 1], [x.max(0), 0, z + 1], path);
    }
    let y = if style == "taiga" && center == 2 {
        -1
    } else {
        0
    };
    b.stamp(
        &format!("{root}town_centers/{style}_{square}"),
        [0, y, 0],
        0,
    );

    for (i, (x, z)) in lots.into_iter().enumerate() {
        let inward = if x < 0 { 2 } else { 0 };
        if i == 0 && !abandoned {
            b.stamp(
                &format!("{root}houses/{style}_{mason}"),
                [x, if style == "taiga" { -1 } else { 0 }, z],
                inward,
            );
            let (dx, dz) = match style {
                "taiga" => (-1, 0),
                "desert" => (-1, -2),
                "savanna" => (0, 3),
                "snowy" => (0, 2),
                _ => (0, -2),
            };
            b.focus(x + dx, 1, z + dz);
            b.interior(x, 2, z);
            continue;
        }
        let n = if i == 1 {
            cache
        } else {
            1 + ((v >> (5 * i)) % home_turns.len() as u64) as usize
        };
        let turn = (inward + home_turns[n - 1]) % 4;
        b.stamp(
            &format!("{root}houses/{style}_small_house_{n}"),
            [x, 0, z],
            turn,
        );
        if abandoned {
            b.set(x, 2, z, Cobweb);
            b.focus(x, 2, z);
            b.interior(x, 1, z);
        }
    }
    let (farm, turn, y) = match style {
        "snowy" => ("farm_1", 1, 0),
        "desert" => ("large_farm_1", 1, -1),
        "savanna" => ("large_farm_1", 2, 0),
        _ => ("large_farm_1", 1, 0),
    };
    let name = format!("village/{style}/houses/{style}_{farm}");
    b.stamp_with(&name, [7, y, 17], turn, |[x, y, z], block, state| {
        if !site.generator.has_trials() || state.split('[').next() != Some("rustcraft:wheat") {
            return block;
        }
        let roll = crate::climate::hash(v, x.into(), y.into(), z.into()) % 1000;
        if site.generator.has_fields() {
            farm_crop(style, roll, block)
        } else if matches!((kind, roll), (Village, 0..56) | (DesertVillage, 0..200)) {
            // Generators 46 and 47 replace only occupied farms' beetroot cells.
            Beetroots
        } else {
            block
        }
    });
}

// Each rule applies only to the wheat left by previous rules. For example,
// plains potatoes get 20% of 70%, then beetroot gets 10% of 56%. Use one
// roll and retain the existing beetroot slots. Unchanged wheat keeps its age.
fn farm_crop(style: &str, roll: u64, wheat: crate::Block) -> crate::Block {
    match (style, roll) {
        ("plains", 0..56) | ("desert", 0..200) => Beetroots,
        ("plains", 56..356) | ("snowy", 0..100) => Carrots,
        ("plains", 356..496) | ("snowy", 100..820) | ("taiga", 300..440) => Potatoes,
        ("desert", 200..280) | ("savanna", 0..100) => MelonStem0,
        ("taiga", 0..300) => PumpkinStem0,
        _ => wheat,
    }
}

/// Apply the village style's abandonment rules before another piece can
/// overwrite this cell. The two rolls use separate bits of a site-space hash.
pub(in crate::structures) fn abandoned(
    piece: &str,
    state: &str,
    block: crate::Block,
    roll: u64,
) -> crate::Block {
    let style = piece.split('/').nth(1).unwrap_or_default();
    let name = state
        .split('[')
        .next()
        .unwrap()
        .trim_start_matches("rustcraft:");
    if block == Gravel {
        return MossyCobblestone;
    }
    if name.ends_with("_door")
        || matches!(name, "torch" | "wall_torch")
        || (style == "snowy" && name == "lantern")
    {
        return Air;
    }
    if style == "taiga" && name == "campfire" {
        // Unlit campfire, as represented by the source palette mapper.
        return SpruceSlab;
    }
    if matches!(style, "plains" | "taiga") && name == "cobblestone" && roll % 5 < 4 {
        return MossyCobblestone;
    }
    let percent = match (style, name) {
        ("plains", "cobblestone" | "mossy_cobblestone" | "white_terracotta") => 7,
        ("plains", "oak_log") => 5,
        ("plains", "oak_planks" | "oak_stairs") => 10,
        ("plains", "stripped_oak_log") => 2,
        ("snowy", "spruce_planks") => 20,
        ("snowy", "spruce_slab") => 40,
        ("snowy", "stripped_spruce_log" | "stripped_spruce_wood") => 5,
        ("savanna", "acacia_planks" | "acacia_stairs") => 20,
        (
            "savanna",
            "acacia_log" | "acacia_wood" | "orange_terracotta" | "yellow_terracotta"
            | "red_terracotta",
        ) => 5,
        ("taiga", "cobblestone" | "spruce_log") => 8,
        ("desert", "cut_sandstone") => 10,
        (
            "desert",
            "smooth_sandstone" | "terracotta" | "smooth_sandstone_stairs" | "smooth_sandstone_slab",
        ) => 8,
        (_, "glass_pane") if style != "desert" => 50,
        _ => 0,
    };
    if (roll >> 32) % 100 < percent {
        Cobweb
    } else {
        block
    }
}

// Placement and resident discovery must visit exactly the same rooms.
pub(super) fn storey(
    v: u64,
    floor: i32,
    jail: bool,
    configured: bool,
    mut stamp: impl FnMut(&str, [i32; 3], u64),
) {
    for (x, z) in [(-8, -8), (8, -8), (-8, 8), (8, 8)] {
        if (floor, x, z) == (0, 8, 8) && jail {
            continue;
        }
        // Split one double room into two single bays on some starts.
        // Leave the partition and gallery wall of the secret bay intact.
        if (floor, x, z) == (0, 8, 8) && configured && (v >> 10) % 4 == 1 {
            stamp("woodland_mansion/1x1_a1", [8, 0, 4], 0);
            stamp("woodland_mansion/indoors_door_1", [4, 0, 4], 0);
            stamp("woodland_mansion/1x1_as2", [8, 0, 12], 0);
            continue;
        }
        let piece = match (floor, x, z) {
            (0, -8, -8) => "1x2_a6".to_owned(),
            (0, 8, -8) => "1x2_a7".to_owned(),
            (0, -8, 8) => "1x2_a4".to_owned(),
            (0, _, _) => format!("1x2_b{}", 1 + v % 5),
            (8, -8, -8) => format!("1x2_c{}", 1 + (v >> 4) % 4),
            (8, 8, -8) => format!("1x2_d{}", 1 + (v >> 6) % 5),
            (8, -8, 8) => "1x2_se1".to_owned(),
            _ => "1x2_d2".to_owned(),
        };
        stamp(
            &format!("woodland_mansion/{piece}"),
            [x, floor, z],
            if x < 0 { 2 } else { 0 },
        );
        let side = x.signum() * 4;
        stamp(
            &format!(
                "woodland_mansion/indoors_door_{}",
                if floor == 0 { 1 } else { 2 }
            ),
            [side, floor, z],
            0,
        );
    }
}

pub(super) fn mansion(b: &mut Brush, jail: bool) {
    // Stack the 8- and 11-high room sets around a two-storey stairwell.
    // One-block partitions leave a seven-wide clear central gallery.
    let v = b.variant();
    b.fill([-13, -3, -16], [13, 0, 16], Cobblestone);
    for (floor, h) in [(0, 8), (8, 11)] {
        b.fill([-12, floor, -16], [12, floor + h - 1, 16], DarkOakPlanks);
        b.fill([-3, floor + 1, -15], [3, floor + h - 1, 15], Air);
        for z in [-12, -4, 4, 12] {
            b.stamp("woodland_mansion/corridor_floor", [0, floor, z], 0);
            for x in [-13, 13] {
                b.stamp(
                    "woodland_mansion/wall_window",
                    [x, floor, z],
                    if x < 0 { 0 } else { 2 },
                );
            }
        }
        storey(v, floor, jail, b.configured_cages(), |name, p, turn| {
            b.stamp(name, p, turn)
        });
    }
    if jail {
        // Project one ground-floor wing beyond the upper storey. Its
        // central passage opens to the gallery, never through a cell.
        b.fill([4, -4, 0], [19, 0, 16], Cobblestone);
        b.fill([3, 0, 0], [19, 7, 16], DarkOakPlanks);
        b.fill([4, 1, 1], [18, 6, 15], Air);
        b.stamp("woodland_mansion/2x2_a1", JAIL, JAIL_TURN);
        b.fill([3, 1, 10], [5, 3, 11], Air);
        b.fill([14, 8, 0], [19, 8, 16], OakSlab);
        for z in [0, 8, 16] {
            b.fill([19, 0, z], [19, 7, z], DarkOakLog);
        }
    }
    b.fill([-1, 1, -16], [1, 4, -15], Air);
    for z in [-12, -4, 4, 12] {
        for x in [-8, 0, 8] {
            b.stamp("woodland_mansion/roof", [x, 19, z], 0);
        }
    }
    b.fill([-14, 19, -17], [14, 19, -16], DarkOakPlanks);
    b.fill([-14, 19, 16], [14, 19, 17], DarkOakPlanks);
    for x in [-14, 14] {
        b.fill([x - 2, 19, -15], [x + 2, 19, 15], DarkOakPlanks);
    }
    super::super::land::flight(b, [-1, 0, -6], 3, 8, DarkOakPlanks, OakSlab);
    b.interior(0, 2, -10);
    b.focus(-8, 2, 8);
}

#[test]
fn trials_village_beetroots_replace_only_source_wheat_across_columns() {
    use crate::{
        Generator, World,
        structures::{plan, view},
    };
    for (kind, count) in [
        (Village, 1),
        (DesertVillage, 9),
        (SnowyVillage, 0),
        (AbandonedVillage, 0),
    ] {
        let site = plan::legacy_example(kind);
        let old = view::isolated(Site {
            generator: Generator::CopperVeins,
            ..site
        });
        let new = view::isolated(site);
        let [a, b, c] = site.origin;
        let mut world = World::with_generator(new.seed, Generator::Trials);
        assert_eq!(old.blocks.len(), new.blocks.len());
        let mut crops = 0;
        for ((p, before), (q, after)) in old.blocks.into_iter().zip(new.blocks).rev() {
            assert_eq!(p, q);
            assert!(before.beetroot_age().is_none());
            if after != Beetroots {
                assert_eq!(before, after);
                continue;
            }
            assert!(before.wheat_age().is_some());
            let [x, y, z] = [a + p[0], b + p[1], c + p[2]];
            assert_eq!(world.get(x, y, z), Beetroots);
            assert_eq!(world.get(x, y - 1, z), Farmland);
            crops += 1;
        }
        assert_eq!(crops, count, "{kind:?}");
    }
}

#[cfg(test)]
mod farms;
