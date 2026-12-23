//! Egg profiles, pigments and markings share one light direction across the sheet.
use super::*;
use rustcraft_survival::{eggs, life::Creature};

// Pack tiles occupy gaps between the launch tools, quilts, armor,
// lead and bottle variants. Keep all addresses stable.
#[rustfmt::skip]
fn style(egg:eggs::Egg) -> (u32, Rgb) {
    use Creature::*;
    if egg.infected(){return (210,[104,143,65]);}
    match egg.kind {
        // Trial configurations, hatchlings and city sentries have no inventory sprite.
        Husk | Stray | Bogged | Breeze | HappyGhast | Frog | Sniffer | Turtle | Shulker
        | Allay | Armadillo | Axolotl | Bat | Camel | CamelHusk | Cat
        | CopperGolem | Creaking | Dolphin | Donkey | Drowned | ElderGuardian | Endermite
        | Evoker | Fox | Frostbite | Giant | Goat | Guardian | Hoglin
        | Illusioner | IronGolem | Llama | Mule | Nautilus | Ocelot | Panda
        | Parched | Parrot | Phantom | Piglin | PiglinBrute | Pillager | PolarBear
        | Rabbit | Ravager | SkeletonHorse | Strider | SulfurCube | TraderLlama | Vex
        | Vindicator | WanderingTrader | Warden | Witch | Wither | WitherSkeleton | Zoglin
        | ZombieHorse | ZombieNautilus => (255, [0; 3]),
        TropicalFish=> (264, [245, 123, 42]),
        Cod         => (265, [204, 178, 125]),
        Salmon      => (266, [202, 74, 68]),
        Pufferfish  => (267, [252, 199, 53]),
        Pig         => (95, [246, 161, 165]),
        Sheep       => (117, [244, 241, 231]),
        Horse       => (220, [169, 91, 51]),
        Cow         => (142, [83, 65, 57]),
        Chicken     => (143, [237, 235, 225]),
        Mooshroom   => (144, [193, 48, 45]),
        Wolf        => (145, [191, 188, 181]),
        Squid       => (146, [60, 91, 110]),
        GlowSquid   => (737, [25, 128, 129]),
        Bee         => (916, [245, 172, 54]),
        SnowGolem   => (147, [221, 234, 234]),
        Villager    => (148, [173, 111, 82]),
        Zombie      => (149, [112, 151, 74]),
        Skeleton    => (156, [208, 205, 199]),
        Creeper     => (157, [74, 177, 66]),
        Spider      => (158, [76, 66, 60]),
        CaveSpider  => (159, [39, 86, 81]),
        Silverfish  => (248, [142, 145, 147]),
        Slime       => (249, [126, 198, 91]),
        Enderman    => (250, [36, 25, 51]),
        Blaze       => (251, [250, 190, 43]),
        Ghast       => (252, [237, 233, 231]),
        Pigman      => (253, [223, 136, 129]),
        MagmaCube   => (254, [88, 26, 31]),
    }
}

pub(super) fn tile(meta: u64) -> u32 {
    eggs::from_meta(meta).map_or(255, |egg| style(egg).0)
}

// Half widths leave one clear texel on every side for the inked edge.
fn profile(kind: Creature) -> (usize, &'static [usize]) {
    use Creature::*;
    match kind {
        Bee => (2, &[2, 3, 4, 4, 4, 4, 4, 5, 5, 5, 4, 3]),
        Chicken | CaveSpider | Silverfish => (4, &[1, 2, 3, 3, 4, 4, 4, 3, 2]),
        Horse | Cow | Mooshroom | Enderman | Ghast | Slime | MagmaCube => {
            (1, &[1, 2, 3, 4, 4, 5, 5, 6, 6, 6, 6, 5, 4, 2])
        }
        _ => (2, &[1, 2, 3, 4, 4, 5, 5, 5, 5, 4, 3, 2]),
    }
}

// Wrap stripes around the shell. Irregular patches and features use
// absolute coordinates so a one-pixel beak or horn stays crisp.
fn pigment(kind: Creature, base: Rgb, x: usize, y: usize) -> Rgb {
    use Creature::*;
    let side = x.min(15 - x);
    let band = y + usize::from(side <= 4);
    match kind {
        Husk | Stray | Bogged | Breeze | HappyGhast | Frog | Sniffer | Turtle | Shulker | Allay
        | Armadillo | Axolotl | Bat | Camel | CamelHusk | Cat | CopperGolem | Creaking
        | Dolphin | Donkey | Drowned | ElderGuardian | Endermite | Evoker | Fox | Frostbite
        | Giant | Goat | Guardian | Hoglin | Illusioner | IronGolem | Llama | Mule | Nautilus
        | Ocelot | Panda | Parched | Parrot | Phantom | Piglin | PiglinBrute | Pillager
        | PolarBear | Rabbit | Ravager | SkeletonHorse | Strider | SulfurCube | TraderLlama
        | Vex | Vindicator | WanderingTrader | Warden | Witch | Wither | WitherSkeleton
        | Zoglin | ZombieHorse | ZombieNautilus => base,
        TropicalFish => match (side, band) {
            (4 | 7, 5..=8) | (5.., 10..=11) => [252, 242, 212],
            (3 | 6, 6..=8) | (5.., 9 | 12) => [56, 51, 63],
            _ => base,
        },
        Cod => match (side, band) {
            (4.., 9..=12) => [244, 223, 176],
            (4 | 6, 4 | 7) | (5, 5) => [82, 59, 42],
            (_, 3..=5 | 8) => [147, 118, 85],
            _ => base,
        },
        Salmon => match (side, band) {
            (_, 1..=5 | 12..) => [54, 102, 98],
            (5 | 7, 4..=7) => [42, 64, 61],
            (4.., 8) => [243, 157, 123],
            _ => base,
        },
        Pufferfish => match (side, band) {
            (_, 10..) => [255, 241, 190],
            (4 | 7, 5 | 8) | (5, 3 | 6) => [70, 85, 89],
            (_, 3 | 7 | 9) => [184, 122, 64],
            _ => base,
        },
        // Chestnut shell with a pale forehead blaze, flank dapples and a dark nose.
        Horse => match (side, y) {
            (6.., 2..=5) | (7, 6..=9) | (3, 8..=9) | (4, 9) => [247, 218, 174],
            (5, 6) | (6, 11) => [54, 27, 24],
            (5.., 10..=12) => [109, 69, 59],
            (3..=4, 4..=6) | (4, 13) => [85, 40, 32],
            _ => base,
        },
        Cow | Mooshroom => match (x, y) {
            (6..=8, 2..=4)
            | (6..=7, 5..=6)
            | (2..=4, 8..=10)
            | (5, 9)
            | (9..=11, 10..=12)
            | (8, 11..=13)
            | (11..=12, 6..=7) => [239, 230, 216],
            _ => base,
        },
        Pig => match (x, y) {
            (6 | 9, 10) => [131, 53, 56],
            (6..=9, 9) => [255, 195, 185],
            (5..=10, 9..=11) | (4 | 11, 6..=7) => [212, 112, 116],
            _ => base,
        },
        Sheep => match (side, y) {
            (6.., 10..=11) => [223, 177, 155],
            (5.., 8..=11) => [166, 124, 102],
            (3..=4, 9) | (6.., 13) => [202, 185, 167],
            _ => base,
        },
        Chicken => match (x, y) {
            (6..=9, 8) => [255, 205, 76],
            (6..=9, 9) => [211, 127, 37],
            (7..=8, 10..=11) => [195, 49, 37],
            _ => base,
        },
        Wolf => match (side, y) {
            (7, 9) => [47, 39, 35],
            (6.., 9..=11) | (5, 10) | (7, 3..=7) => [241, 234, 219],
            (5, 8..=9) | (4, 10) => [117, 110, 107],
            _ => base,
        },
        Bee => match (side, band) {
            (_, 9 | 12..) => [81, 46, 33],
            (5.., 10) => [111, 67, 35],
            (6, 4 | 5) => [255, 224, 139],
            (_, 11) => [247, 174, 45],
            _ => base,
        },
        GlowSquid => match (x, y) {
            (6, 6) | (10, 8) | (5, 10) => [155, 255, 218],
            (5 | 7, 6) | (6, 5 | 7) | (10, 9) | (7, 11) => [76, 208, 172],
            (7 | 10, 12) | (4, 11) => [89, 218, 240],
            (_, 11..) => [30, 101, 161],
            (7, 4) | (9, 6) | (4, 8) | (11, 10) => [26, 87, 102],
            _ => base,
        },
        Squid => match (side, y) {
            (5.., 10 | 11) => [133, 63, 94],
            (3 | 5 | 7, 11..=13) => [100, 129, 174],
            (_, 11..) => [58, 64, 110],
            _ => base,
        },
        SnowGolem => match (side, band) {
            (4 | 6, ..=7) => [190, 93, 19],
            (_, ..=7) | (7, 8) => [232, 143, 34],
            (3..=4, 9..=11) => [123, 81, 45],
            (7, 10 | 12) if x == 7 => [65, 68, 70],
            _ => base,
        },
        Villager => match (side, y) {
            (5.., 6) => [97, 59, 42],
            (5, 7) => [83, 126, 71],
            (7, 7..=9) => [209, 144, 98],
            (6, 8..=10) | (7, 10) => [124, 72, 53],
            (_, 11..) => [114, 78, 58],
            _ => base,
        },
        Zombie => match band {
            13.. => [71, 66, 151],
            10.. => [35, 174, 172],
            9 if side < 6 => [35, 144, 142],
            _ => base,
        },
        Skeleton => match (x, band) {
            (8, 2..=4) | (7, 4..=5) | (6, 5..=6) | (4..=6 | 9..=11, 9 | 11) => [135, 132, 129],
            (_, 13..) => [178, 174, 167],
            _ => base,
        },
        Creeper => match (side, y) {
            (4..=5, 6..=7) | (7, 8..=9) | (6, 9..=11) => [26, 73, 36],
            (3..=4, 9) | (6, 4..=5) | (5, 12) => [141, 212, 78],
            _ => base,
        },
        Spider | CaveSpider => match (side, band) {
            (5, 9) | (6, 8) => [184, 60, 49],
            (6, 10..=11) => [167, 153, 131],
            _ => base,
        },
        Silverfish => match (side, band) {
            (6.., 7 | 10) | (4..=5, 8 | 11) => [90, 94, 98],
            (7, 6 | 9) | (4, 9) => [185, 185, 174],
            _ => base,
        },
        Slime => match (x, y) {
            (5..=6, 7..=8) | (9..=10, 6..=7) | (7, 10..=11) => [85, 156, 61],
            (3, 9..=10) | (8..=10, 12) | (10, 9) => [162, 233, 96],
            _ => base,
        },
        Enderman => match (x, y) {
            (4, 10) | (10, 11) | (7, 6) | (11, 5) => [229, 130, 244],
            (3..=5, 9..=11) | (10..=11, 10..=12) | (6..=8, 5..=7) => [136, 48, 169],
            (4, 5) | (12, 8) | (7, 13) => [99, 43, 124],
            _ => base,
        },
        Blaze => match band + (x * 3 % 5) / 2 {
            13.. => [112, 39, 18],
            11.. => [193, 69, 17],
            9.. => [243, 117, 16],
            6.. => [255, 223, 74],
            _ => base,
        },
        Ghast => match (side, band) {
            (3..=5, 9 | 11) | (5, 10) | (6, 13) => [190, 181, 177],
            (6, 8) | (7, 10) => [255, 255, 247],
            _ => base,
        },
        Pigman => match (x, y) {
            (4..=6, 6..=9) | (6..=7, 4..=5) | (8, 7..=8) => [231, 220, 186],
            (10..=11, 7) | (9, 8..=9) | (6..=7, 10) => [146, 165, 80],
            (_, 11..) => [133, 92, 69],
            (3..=5, _) => [120, 130, 72],
            _ => base,
        },
        MagmaCube => match band {
            9 | 12 if side >= 5 => [255, 183, 45],
            9 | 12 => [234, 88, 12],
            8 | 11 if side < 6 => [171, 53, 14],
            10 | 13 => [51, 21, 31],
            _ => base,
        },
    }
}

pub(super) fn draw(c: &mut Sprite, meta: u64) {
    use Creature::*;
    let Some(egg) = eggs::from_meta(meta) else {
        return;
    };
    let kind = egg.kind;
    let (_, base) = style(egg);
    let (top, widths) = profile(kind);
    for (i, &w) in widths.iter().enumerate() {
        let y = i + top;
        for (x, pixel) in c.pixels[y].iter_mut().enumerate().take(8 + w).skip(8 - w) {
            let dye = if kind.fish() && y >= 11 {
                if y == 11 {
                    [102, 193, 231]
                } else {
                    [43, 120, 192]
                }
            } else if egg.infected() {
                match (x.min(15 - x), y) {
                    (5.., 5) => [49, 56, 35],
                    (5, 6) => [249, 170, 76],
                    (7, 6..=8) => [142, 174, 86],
                    (6, 8) | (4, 11) => [78, 67, 47],
                    (_, 9) => [212, 153, 62],
                    (_, 10..) => [124, 76, 49],
                    _ => base,
                }
            } else {
                pigment(kind, base, x, y)
            };
            let speck = ((x * 5 + y * 7 + x * y) % 4) as u8 * 6;
            *pixel = Some(if i + 1 == widths.len() || x + 1 == 8 + w {
                shade(dye, 139 + speck)
            } else if i + 3 >= widths.len() || x + 2 == 8 + w {
                shade(dye, 186 + speck)
            } else if i < widths.len() / 2 && x == 9 - w {
                light(dye, 83 + speck)
            } else if x == 8 - w || x > 8 {
                shade(dye, 212 + speck)
            } else if x < 8 && y <= 8 {
                light(dye, 29 + speck)
            } else {
                shade(dye, 236 + speck)
            });
        }
    }
    // Appendages interrupt the outline, including on the smallest eggs.
    let mut pair = |x: usize, y: usize, color| {
        c.pixels[y][x] = Some(color);
        c.pixels[y][15 - x] = Some(shade(color, 201));
    };
    match kind {
        Bee => {
            // Three cool edges frame an open, faceted wing on either side.
            pair(3, 4, [193, 227, 237]);
            pair(2, 4, [223, 247, 249]);
            pair(1, 5, [231, 250, 245]);
            pair(1, 6, [195, 229, 238]);
            pair(1, 7, [149, 192, 204]);
            pair(2, 8, [145, 173, 188]);
            pair(3, 8, [112, 147, 162]);
        }
        Pufferfish => {
            pair(4, 4, [201, 156, 45]);
            pair(3, 9, [83, 184, 200]);
            pair(4, 9, [103, 208, 214]);
        }
        Cow | Mooshroom => {
            pair(3, 3, [199, 188, 165]);
            pair(3, 4, [161, 144, 114]);
            pair(3, 5, [126, 103, 85]);
        }
        Wolf => {
            pair(4, 3, [167, 151, 139]);
            pair(4, 4, [205, 204, 196]);
            pair(4, 5, [143, 125, 114]);
        }
        Spider | CaveSpider => {
            for y in [9, 11] {
                pair(3, y, light(base, 34));
                pair(2, y + 1, base);
            }
        }
        Silverfish => {
            pair(6, 4, [115, 117, 121]);
            for y in [8, 10] {
                pair(3, y, shade(base, 206));
            }
        }
        Pigman => pair(3, 6, [222, 154, 147]),
        Squid => {
            pair(3, 11, [128, 132, 171]);
            pair(4, 12, [92, 99, 137]);
        }
        SnowGolem => {
            pair(2, 10, [119, 83, 44]);
            pair(1, 11, [112, 75, 32]);
        }
        _ => {}
    }
}

#[test]
fn shell_profiles_fit_their_species_and_leave_room_for_the_rim() {
    use rustcraft_survival::life::Creature::*;
    let mut sizes = [0; 3];
    for egg in eggs::EGGS {
        let mut c = Sprite::default();
        draw(&mut c, egg.meta.into());
        let i = match egg.kind {
            Chicken | CaveSpider | Silverfish => 0,
            Horse | Cow | Mooshroom | Enderman | Ghast | Slime | MagmaCube => 2,
            _ => 1,
        };
        sizes[i] += 1;
        let left = match egg.kind {
            SnowGolem | Bee => 1,
            Spider | CaveSpider => 2,
            Silverfish => 3,
            _ => [4, 3, 2][i],
        };
        let top = [4, 2, 1][i];
        let bottom = [12, 13, 14][i];
        let mut colors = std::collections::HashSet::new();
        for (y, row) in c.pixels.iter().enumerate() {
            assert_eq!(
                row.iter().any(Option::is_some),
                (top..=bottom).contains(&y),
                "{}",
                egg.name
            );
            for (x, pixel) in row.iter().enumerate() {
                if let Some(rgb) = pixel {
                    assert!((left..16 - left).contains(&x), "{}", egg.name);
                    colors.insert(*rgb);
                }
            }
        }
        assert!(
            c.pixels
                .iter()
                .any(|r| r[left].is_some() && r[15 - left].is_some())
        );
        assert!(colors.len() >= 10, "{}", egg.name);
    }
    assert_eq!(sizes, [3, 19, 7]);
}

#[test]
fn all_eggs_have_unique_art_and_do_not_overwrite_existing_pack_slots() {
    use std::collections::HashSet;
    let mut used: HashSet<_> = rustcraft_survival::ITEMS
        .iter()
        .filter(|it| sprite_item(it.id) && it.id != 383)
        .map(|it| origin(Stack::one(it.id)))
        .collect();
    for (id, meta) in (0..16)
        .flat_map(|m| [(351, m), (355, m)])
        .chain([(263, 1)])
        .chain(bottles::variants().map(|m| (373, m.into())))
    {
        used.insert(origin(Stack {
            meta,
            ..Stack::one(id)
        }));
    }
    for n in (298..=317).filter_map(armor_tile) {
        used.insert([n % 16 * 16, n / 16 * 16]);
    }
    let atlas = sheet();
    let mut art = HashSet::new();
    for egg in eggs::EGGS {
        let [x, y] = origin(Stack {
            meta: egg.meta.into(),
            ..Stack::one(383)
        });
        assert!(used.insert([x, y]), "{}", egg.name);
        let pixels = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect::<Vec<_>>();
        assert!(pixels.iter().filter(|p| p[3] > 0).count() > 70);
        assert!(art.insert(pixels), "{}", egg.name);
    }
}
