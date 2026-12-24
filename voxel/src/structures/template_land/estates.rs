use super::*;

pub(super) fn village(b: &mut Brush, kind: Kind, biome: Biome) {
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
    let center = [7, y, 17];
    b.stamp(&name, center, turn);
    if b.trials() && matches!(kind, Village | DesertVillage) {
        // The plains wheat rules try carrots (30%) and potatoes (20%)
        // before beetroots (10%). Apply just the marginal beetroot chance
        // to source wheat, leaving other crop types and ages untouched.
        let chance = if kind == DesertVillage { 200 } else { 56 };
        let piece = templates::get(&name).unwrap();
        let [w, _, d] = piece.size();
        piece.source(v, |[x, y, z], state, _| {
            if state.split('[').next() == Some("rustcraft:wheat")
                && crate::climate::hash(v, x.into(), y.into(), z.into()) % 1000 < chance
            {
                let [dx, dy, dz] = Brush::turn_point([x - w / 2, y, z - d / 2], turn);
                b.set(center[0] + dx, center[1] + dy, center[2] + dz, Beetroots);
            }
        });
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
        for (x, z) in [(-8, -8), (8, -8), (-8, 8), (8, 8)] {
            if (floor, x, z) == (0, 8, 8) && jail {
                continue;
            }
            // Split one double room into two single bays on some starts.
            // Leave the partition and gallery wall of the secret bay intact.
            if (floor, x, z) == (0, 8, 8) && b.configured_cages() && (v >> 10) % 4 == 1 {
                b.stamp("woodland_mansion/1x1_a1", [8, 0, 4], 0);
                b.stamp("woodland_mansion/indoors_door_1", [4, 0, 4], 0);
                b.stamp("woodland_mansion/1x1_as2", [8, 0, 12], 0);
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
            b.stamp(
                &format!("woodland_mansion/{piece}"),
                [x, floor, z],
                if x < 0 { 2 } else { 0 },
            );
            let side = x.signum() * 4;
            b.stamp(
                &format!(
                    "woodland_mansion/indoors_door_{}",
                    if floor == 0 { 1 } else { 2 }
                ),
                [side, floor, z],
                0,
            );
        }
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
