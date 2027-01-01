//! One five-cell engraving per die, also used on the inventory silhouette
//! and the worn plate. Tide keeps its original stepped band.
use super::{Rgb, Sprite};

pub(crate) fn engraving(id: u16) -> [&'static [u8; 5]; 5] {
    match id {
        744 => [b"..##.", b".##..", b"#####", b"..##.", b".##.."], // Bolt
        745 => [b"....#", b"#..#.", b".##..", b"#...#", b".###."], // Coast
        746 => [b"..#..", b".#.#.", b"#...#", b"..#..", b".###."], // Dune
        747 => [b".###.", b"#...#", b"#.#.#", b"#...#", b".###."], // Eye
        748 => [b".####", b"#....", b"#.##.", b"#...#", b".###."], // Flow
        749 => [b"#...#", b"#.#.#", b"#####", b".#.#.", b"..#.."], // Host
        750 => [b"..#..", b".###.", b"#.#.#", b"..#..", b".###."], // Raiser
        751 => [b"##.##", b"..#..", b"##.##", b"..#..", b"##.##"], // Rib
        752 => [b"#####", b"#.#.#", b"..#..", b".#.#.", b"#...#"], // Sentry
        753 => [b"##.##", b"#...#", b".###.", b"#...#", b"##.##"], // Shaper
        754 => [b"#.#.#", b".#.#.", b".....", b".#.#.", b"#.#.#"], // Silence
        755 => [b"##.##", b".###.", b"#####", b"#.#.#", b".###."], // Snout
        756 => [b"..#..", b"..#..", b".###.", b".#.#.", b"#...#"], // Spire
        757 => [b"#...#", b"##.##", b".#.#.", b"..#..", b"#.#.#"], // Vex
        758 => [b"#...#", b".###.", b"..#..", b"#####", b".#.#."], // Ward
        759 => [b"...##", b"...#.", b"..#..", b".#...", b"##..."], // Wayfinder
        760 => [b"#.#.#", b"#####", b"..#..", b".#.#.", b".#.#."], // Wild
        _ => unreachable!("unknown armor trim template"),
    }
}

pub(super) fn template(c: &mut Sprite, id: u16) {
    let stone: Rgb = match id {
        744 => [90, 136, 118],
        745 | 752 | 757 => [97, 110, 123],
        746 | 747 => [180, 150, 92],
        748 => [120, 135, 188],
        749 | 750 | 753 | 759 => [157, 89, 65],
        751 | 755 => [100, 58, 70],
        754 | 758 => [65, 75, 86],
        756 => [151, 99, 150],
        760 => [81, 119, 68],
        _ => unreachable!(),
    };
    c.stamp(
        [2, 1],
        &[
            b"..55555544..",
            b".5322222224.",
            b"532111111124",
            b"521000000124",
            b"521000000124",
            b"521000000124",
            b"521000000124",
            b"521000000124",
            b"521000000124",
            b"521111111124",
            b"451221111224",
            b".4122222214.",
            b".0411111140.",
            b"..00000000..",
        ],
        &[
            super::shade(stone, 105),
            stone,
            super::light(stone, 55),
            super::light(stone, 100),
            [163, 86, 60],
            [249, 176, 93],
        ],
    );
    for (y, row) in engraving(id).iter().enumerate() {
        for (x, &ink) in row.iter().enumerate() {
            if ink == b'#' {
                c.pixels[y + 5][x + 5] = Some(if y < 2 {
                    [251, 244, 193]
                } else {
                    [255, 191, 100]
                });
            }
        }
    }
}

#[test]
fn every_die_has_a_distinct_icon_and_changes_each_armor_slot() {
    use super::{origin, sheet, trimmed_armor};
    use rustcraft_survival::{
        Stack,
        life::{Explorer, Station},
        trim::TEMPLATES,
        workshop::Kind,
    };
    let mut actor = Explorer::default();
    actor.station = Station::Workshop([0; 3], Kind::Smithing);
    let mut markings = std::collections::BTreeSet::new();
    let mut templates = std::collections::BTreeSet::new();
    for id in 310..=313 {
        let mut results = std::collections::BTreeSet::new();
        for template in TEMPLATES {
            if id == 310 {
                if template != rustcraft_survival::trim::TIDE {
                    assert!(markings.insert(engraving(template)));
                }
                let [x, y] = origin(Stack::one(template));
                let tile = image::imageops::crop_imm(sheet(), x, y, 16, 16).to_image();
                assert!(tile.pixels().filter(|p| p[3] != 0).count() > 100);
                assert!(templates.insert(tile.into_raw()));
            }
            actor.pack.grid.slots[..3]
                .copy_from_slice(&[template, id, 266].map(|i| Some(Stack::one(i))));
            let stack = actor.workshop().unwrap().result;
            let icon = trimmed_armor(stack).unwrap();
            assert!(results.insert(icon.into_raw()), "{id} plus {template}");
        }
    }
}

#[test]
fn painted_leather_preserves_the_exact_swatch_and_smithing_inlay() {
    use super::{origin, sheet, trimmed_armor};
    use rustcraft_survival::{
        Stack,
        life::{Explorer, Station},
        workshop::Kind,
    };
    let mut actor = Explorer::default();
    actor.station = Station::Workshop([0; 3], Kind::Smithing);
    for id in 298..=301 {
        let gear = Stack::one(id).with_armor_tint([9, 73, 233]).unwrap();
        let [x, y] = origin(gear);
        let dyed = trimmed_armor(gear).unwrap();
        assert!(dyed.pixels().any(|p| p.0 == [9, 73, 233, 255]));
        for (i, j, p) in dyed.enumerate_pixels() {
            assert_eq!(p[3], sheet()[(x + i, y + j)][3]);
        }
        actor.pack.grid.slots[..3].copy_from_slice(&[
            Some(Stack::one(760)),
            Some(gear),
            Some(Stack::one(266)),
        ]);
        let decorated = trimmed_armor(actor.workshop().unwrap().result).unwrap();
        assert!(decorated.pixels().any(|p| p.0 == [9, 73, 233, 255]));
        assert!(decorated.pixels().any(|p| p.0 == [0xff, 0xd3, 0x38, 255]));
    }
}
