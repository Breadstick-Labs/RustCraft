//! Egg profiles, pigments and markings share one light direction across the sheet.
use super::*;
use rustcraft_survival::{eggs, life::Creature};

// Pack tiles occupy gaps between the launch tools, quilts, armor,
// lead and bottle variants. Keep all addresses stable.
#[rustfmt::skip]
fn style(egg:eggs::Egg) -> (u32, Rgb) {
    use Creature::*;
    if egg.tadpole(){return (570,[94,70,48]);}
    if egg.infected(){return (210,[104,143,65]);}
    match egg.kind {
        Husk          => (546, [191, 157, 95]),
        Stray         => (547, [166, 196, 205]),
        Bogged        => (548, [132, 158, 97]),
        Parched       => (549, [209, 167, 110]),
        Frostbite     => (550, [118, 197, 214]),
        Drowned       => (551, [75, 136, 130]),
        Phantom       => (552, [56, 75, 126]),
        Pillager      => (553, [119, 134, 128]),
        Vindicator    => (554, [140, 149, 151]),
        Evoker        => (555, [87, 97, 90]),
        Ravager       => (556, [126, 109, 93]),
        Witch         => (557, [94, 59, 129]),
        Vex           => (558, [152, 185, 204]),
        Breeze        => (559, [124, 134, 198]),
        CopperGolem   => (560, [187, 98, 63]),
        IronGolem     => (561, [194, 189, 169]),
        Creaking      => (562, [119, 112, 106]),
        SulfurCube    => (563, [213, 185, 78]),
        Allay         => (564, [73, 193, 228]),
        Sniffer       => (565, [163, 56, 46]),
        Warden        => (566, [22, 53, 58]),
        Endermite     => (567, [73, 52, 96]),
        Shulker       => (568, [153, 95, 163]),
        Frog          => (569, [176, 97, 55]),
        Turtle        => (571, [89, 159, 75]),
        Axolotl       => (572, [235, 158, 174]),
        Dolphin       => (573, [95, 142, 172]),
        Nautilus      => (574, [218, 155, 103]),
        ZombieNautilus => (575, [117, 138, 120]),
        Guardian      => (589, [77, 147, 141]),
        ElderGuardian => (590, [202, 187, 156]),
        Donkey        => (591, [127, 123, 119]),
        Mule          => (592, [116, 70, 52]),
        Llama         => (593, [213, 180, 137]),
        TraderLlama   => (594, [197, 176, 133]),
        WanderingTrader => (595, [54, 85, 173]),
        Camel         => (596, [209, 146, 68]),
        CamelHusk     => (597, [143, 112, 78]),
        SkeletonHorse => (598, [199, 199, 183]),
        ZombieHorse   => (599, [68, 112, 80]),
        HappyGhast    => (600, [228, 232, 225]),
        Wither => (601, [51,49,58]),
        LanternMoth => (603, [59,102,123]),
        Giant | Illusioner | Mannequin | ArmorStand => (255, [0; 3]),
        Armadillo   => (310, [184, 105, 71]),
        Ocelot      => (311, [238, 172, 68]),
        PolarBear   => (312, [231, 239, 242]),
        Rabbit      => (313, [176, 129, 102]),
        Cat         => (314, [220, 140, 62]),
        Parrot      => (315, [204, 50, 43]),
        Goat        => (316, [212, 203, 181]),
        Bat         => (317, [91, 76, 107]),
        Fox         => (318, [225, 110, 47]),
        Panda       => (319, [241, 239, 218]),
        Piglin        => (540, [213, 131, 98]),
        PiglinBrute   => (541, [131, 76, 62]),
        Hoglin        => (542, [195, 108, 78]),
        Zoglin        => (543, [211, 147, 127]),
        WitherSkeleton=> (544, [54, 54, 65]),
        Strider       => (545, [209, 66, 54]),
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
    if meta == u64::from(eggs::DRAGON) {
        return 602;
    }
    eggs::from_meta(meta).map_or(255, |egg| style(egg).0)
}

// Half widths leave one clear texel on every side for the inked edge.
fn profile(kind: Creature) -> (usize, &'static [usize]) {
    use Creature::*;
    match kind {
        Bee => (2, &[2, 3, 4, 4, 4, 4, 4, 5, 5, 5, 4, 3]),
        Chicken | CaveSpider | Silverfish | Armadillo | Ocelot | Rabbit | Cat | Parrot | Bat
        | Endermite | Allay | LanternMoth => (4, &[1, 2, 3, 3, 4, 4, 4, 3, 2]),
        Horse | Cow | Mooshroom | Enderman | Ghast | Slime | MagmaCube | PolarBear | Panda
        | Hoglin | Zoglin | Ravager | IronGolem | Sniffer | Warden | Donkey | Mule | Camel
        | CamelHusk | HappyGhast | SkeletonHorse | ZombieHorse | Llama | TraderLlama => {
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
        Giant | Illusioner | Mannequin | ArmorStand => base,
        Wither => match (side, band) {
            (4 | 6, 5) | (3, 8) => [224, 228, 224],
            (6.., 7) | (4..=5, 8..=9) => [21, 20, 26],
            (4.., 10 | 12) | (7, 11) => [125, 132, 142],
            _ => base,
        },
        Donkey | Mule => match (side, band) {
            (6.., 1..=3) | (2..=3, 7..=11) => [53, 42, 40],
            (4, 6) => [32, 26, 27],
            (_, 10..=12) if side >= 5 => [210, 193, 164],
            (_, 8 | 9) if kind == Mule => [96, 60, 42],
            _ => base,
        },
        Llama | TraderLlama => match (side, band) {
            (_, 4 | 11) if kind == TraderLlama => [36, 81, 157],
            (3..=5, 5 | 12) if kind == TraderLlama => [196, 55, 38],
            (6.., 5 | 12) if kind == TraderLlama => [238, 185, 72],
            (4, 7) | (7, 9) => [59, 38, 31],
            (5.., 8..=10) => [246, 235, 201],
            (3..=4, 9) | (6.., 3) => [150, 110, 82],
            _ => base,
        },
        WanderingTrader => match (side, band) {
            (_, 4 | 11) => [237, 186, 70],
            (5.., 5..=8) => {
                if band == 6 && side == 5 {
                    [83, 152, 84]
                } else {
                    [150, 92, 64]
                }
            }
            (6.., 9) => [106, 64, 52],
            (3..=5, 12) => [171, 42, 33],
            _ => base,
        },
        Camel | CamelHusk => match (side, band) {
            (3..=4, 5..=6) => {
                if kind == Camel {
                    [61, 43, 24]
                } else {
                    [39, 33, 30]
                }
            }
            (5.., 8..=9) => [98, 62, 34],
            (_, 10..=12) if side >= 5 => [235, 192, 122],
            (_, 3 | 7 | 11) if kind == CamelHusk => [100, 88, 67],
            (4, 8) | (7, 13) => [174, 102, 39],
            _ => base,
        },
        SkeletonHorse => match (side, band) {
            (4..=5, 5..=6) | (7, 9) => [64, 59, 56],
            (2..=5, 9 | 11 | 13) => [116, 113, 101],
            (6.., 2..=4) => [236, 232, 211],
            _ => base,
        },
        ZombieHorse => match (side, band) {
            (4..=5, 5..=6) => [39, 45, 27],
            (3, 7..=9) | (6, 11..=13) => [146, 148, 71],
            (6.., 1..=4) | (3..=4, 12) => [43, 67, 43],
            (5.., 9..=10) => [95, 85, 70],
            _ => base,
        },
        HappyGhast => match (side, band) {
            (3..=5, 6) | (3 | 5, 7) | (6.., 10) | (5, 9) => [80, 76, 87],
            (3..=4, 9) => [226, 164, 157],
            (6.., 3) | (4..=5, 12) | (2, 10) => [183, 190, 196],
            _ => base,
        },
        Frog => match (side, band) {
            (4..=5, 6) => [48, 36, 23],
            (4..=5, 5 | 7) => [242, 182, 69],
            (_, 9) => [92, 57, 41],
            (5.., 10..) => [242, 217, 144],
            _ => base,
        },
        Turtle => match (side, band) {
            (5, 5 | 6) => [182, 219, 110],
            (_, 7 | 11) | (7, 7..=11) => [43, 91, 59],
            (5..=6, 8..=10) => [101, 128, 52],
            _ => base,
        },
        Axolotl => match (side, y) {
            (3..=4, 6 | 8 | 10) => [209, 51, 96],
            (5, 8) => [96, 39, 74],
            (6.., 10..=12) => [255, 212, 183],
            _ => base,
        },
        Dolphin => match (side, band) {
            (4, 7) => [27, 54, 64],
            (_, 9..) => [190, 225, 238],
            (6.., 4..=6) => [66, 95, 133],
            _ => base,
        },
        Nautilus | ZombieNautilus => match (x, y) {
            (6..=9, 5 | 10) | (5, 6..=9) | (10, 6..=8) | (7..=9, 8) | (7, 7) => [109, 63, 48],
            (_, 11..) => {
                if kind == ZombieNautilus {
                    [55, 76, 68]
                } else {
                    [250, 197, 142]
                }
            }
            _ => base,
        },
        Guardian | ElderGuardian => match (side, band) {
            (7, 7..=8) => [136, 35, 29],
            (6, 7..=8) => [245, 236, 211],
            (5..=7, 6 | 9) => [53, 75, 68],
            (4, 5 | 11) | (3, 8) => [235, 124, 54],
            _ => base,
        },
        CopperGolem | IronGolem => match (side, y) {
            (5, 7) if kind == IronGolem => [164, 41, 24],
            (4..=6, 7) => [48, 40, 35],
            (7, 7..=10) => [91, 77, 60],
            (4 | 5, 10..=12) if x < 8 && kind == IronGolem => [84, 121, 63],
            (_, 5) if kind == CopperGolem => [244, 168, 100],
            (_, 11) if kind == CopperGolem => [95, 49, 36],
            _ => base,
        },
        Creaking => match (x, y) {
            (5, 8) | (8, 6) | (9, 9) => [255, 166, 26],
            (5 | 8 | 9, 5..=10) => [53, 44, 39],
            (6 | 10, 8..=12) => [174, 159, 142],
            _ => base,
        },
        SulfurCube => match (side, band) {
            (5..=6, 7..=8) => [102, 67, 31],
            (7, 10) => [125, 81, 43],
            (4, 5..=11) | (_, 4 | 12) => [255, 227, 131],
            _ => base,
        },
        Allay => match (side, y) {
            (5..=6, 7..=8) => [238, 253, 247],
            (4..=5, 10..=12) => [155, 232, 241],
            (7, 10..=12) => [43, 121, 198],
            _ => base,
        },
        Sniffer => match (side, band) {
            (5, 8) => [39, 30, 17],
            (5 | 6, 11) => [118, 71, 25],
            (_, 0..=5) => [72, 117, 50],
            (4 | 6, 6) => [131, 160, 62],
            (_, 10..=12) => [243, 182, 58],
            _ => base,
        },
        Warden => match (side, y) {
            (3..=4, 5..=7) | (5, 7) | (7, 10..=11) => [74, 220, 189],
            (5..=6, 10 | 12) => [195, 201, 154],
            (5..=7, 7..=8) => [6, 17, 35],
            _ => base,
        },
        Endermite => match (side, band) {
            (7, 8) => [244, 66, 143],
            (_, 6 | 9 | 11) => [39, 27, 55],
            (_, 7) => [139, 106, 157],
            _ => base,
        },
        Shulker => match (side, y) {
            (5, 8) => [61, 43, 47],
            (5..=7, 8..=9) => [234, 214, 138],
            (_, 7 | 10) => [81, 46, 110],
            (4, 5..=6) => [200, 144, 189],
            _ => base,
        },
        Husk | Frostbite | Drowned => match (side, band) {
            (4..=6, 6..=7) if kind == Drowned => [141, 244, 210],
            (5..=6, 6..=7) => [44, 39, 29],
            (_, 4 | 10) if kind == Husk => [145, 102, 65],
            (4 | 7, 9..=12) if kind == Frostbite => [218, 250, 255],
            (_, 11..) => [45, 74, 84],
            _ => base,
        },
        Stray | Bogged | Parched => match (side, y) {
            (4..=6, 6 | 7) | (7, 8) => [42, 40, 33],
            (5..=7, 9) | (5 | 7, 10) => [239, 230, 195],
            (_, 11..) if kind == Stray => [75, 90, 115],
            (_, 11..) => [125, 81, 45],
            (6, 3..=4) if kind == Bogged => [207, 81, 61],
            _ => base,
        },
        Evoker | Vindicator | Pillager | Witch => match (side, y) {
            (_, 2..=5) if kind == Witch => [43, 34, 55],
            (4..=6, 6) => [28, 30, 34],
            (5, 7) => [138, 219, 172],
            (7, 7..=9) => [81, 81, 76],
            (6, 10..) if kind == Evoker => [245, 201, 72],
            (_, 10..) if kind == Pillager => [112, 48, 48],
            (_, 10..) if kind == Vindicator => [47, 74, 86],
            _ => base,
        },
        Ravager => match (side, y) {
            (4..=5, 4..=6) => [223, 214, 171],
            (5, 7) => [76, 178, 163],
            (4..=6, 8) => [43, 39, 36],
            (6.., 10..=11) => [72, 60, 54],
            (_, 12) => [174, 176, 167],
            _ => base,
        },
        Phantom | Vex => match (side, y) {
            (5..=6, 7) if kind == Phantom => [138, 244, 86],
            (5..=6, 7) => [254, 249, 232],
            (3..=4, 7..=10) | (5, 9..=10) => [196, 221, 236],
            (6.., 9 | 11) => [58, 64, 98],
            _ => base,
        },
        Breeze => match (side, band) {
            (5..=6, 6) => [252, 235, 148],
            (_, 7) | (7, 5..=6) => [53, 43, 94],
            (_, 4 | 9 | 12) => [214, 226, 246],
            _ => base,
        },
        Piglin | PiglinBrute => match (side, band) {
            (4, 6..=7) | (6.., 10) => [96, 50, 42],
            (5, 9..=10) => [255, 237, 198],
            (6.., 8..=9) => [241, 159, 138],
            (_, 11..) if kind == PiglinBrute => [43, 35, 43],
            (3..=5, 5) | (_, 12) => [247, 185, 58],
            _ => base,
        },
        Hoglin | Zoglin => match (x, y) {
            (_, 5..=11) if kind == Zoglin && x >= 8 => [127, 153, 99],
            (7..=8, 2..=6) | (6..=9, 3) => [70, 46, 45],
            (3 | 12, 7..=9) | (4 | 11, 9..=10) => [251, 223, 178],
            (5..=10, 9..=10) => [133, 67, 57],
            (_, 12..) => [94, 57, 54],
            _ => base,
        },
        WitherSkeleton => match (side, y) {
            (4..=6, 6 | 7) | (7, 8) => [22, 18, 29],
            (5 | 7, 10..=11) => [152, 146, 150],
            (_, 9 | 12) => [98, 92, 105],
            _ => base,
        },
        Strider => match (side, y) {
            (3..=4, 6 | 8 | 10) => [238, 213, 186],
            (5, 6..=7) | (6.., 9) => [78, 39, 56],
            (_, 11..) => [128, 42, 65],
            _ => base,
        },
        Armadillo => match (side, band) {
            (6.., 10..) => [250, 195, 142],
            (_, 6 | 9 | 12) => [112, 63, 54],
            (_, 7 | 10) => [219, 143, 88],
            _ => base,
        },
        Ocelot => match (x, y) {
            (6 | 9, 5..=6) | (4..=5 | 8, 8) | (10..=11, 9) | (5, 10) => [76, 47, 36],
            (7..=9, 10..) => [255, 232, 175],
            (_, 7 | 11) => [211, 129, 39],
            _ => base,
        },
        Fox => match (side, y) {
            (5, 7) | (7, 9) | (4, 6) => [47, 35, 38],
            (4, 8..=9) | (5..=6, 9..=10) | (7, 10..=11) => [255, 234, 185],
            (6, 7) => [245, 180, 56],
            (_, 12..) => [114, 52, 41],
            _ => base,
        },
        Panda => match (side, y) {
            (5, 7) => [249, 249, 241],
            (4..=5, 6..=8) | (6, 6..=7) | (7, 9) => [40, 47, 50],
            (_, 11..=12) => [43, 49, 50],
            (7, 10) => [172, 101, 98],
            _ => base,
        },
        LanternMoth => match (side, y) {
            (3..=5, 6..=7) | (4, 8..=9) => [99, 160, 174],
            (6..=7, 5) | (5, 8) => [32, 42, 56],
            (5..=6, 9) | (6..=7, 10..=11) => [255, 210, 79],
            (3..=4, 10) | (5, 11) => [222, 115, 79],
            _ => base,
        },
        Bat => match (side, y) {
            (5, 6) | (7, 9) => [208, 137, 151],
            (5, 8) => [240, 199, 122],
            (6.., 10..=11) => [152, 128, 151],
            (4, 9..=10) | (5, 11) => [48, 39, 61],
            _ => base,
        },
        Rabbit => match (side, y) {
            (5, 5..=6) | (7, 9) => [245, 159, 152],
            (5, 8) => [56, 41, 41],
            (6.., 9..=11) => [248, 222, 192],
            _ => base,
        },
        Cat => match (side, band) {
            (7, 5..=6) | (4..=5, 7 | 10) => [117, 66, 40],
            (5, 8) => [52, 96, 59],
            (6.., 9..) => [255, 237, 190],
            _ => base,
        },
        Parrot => match (side, band) {
            (5, 7..=8) => [250, 237, 201],
            (7, 8..=9) => [57, 50, 66],
            (0..=5, 9..=10) => [254, 200, 50],
            (0..=5, 11..) => [35, 117, 194],
            _ => base,
        },
        Goat => match (side, y) {
            (5, 7) | (7, 9) => [61, 53, 54],
            (6.., 9..=10) => [142, 112, 90],
            (7, 11..) | (3..=4, 5..=6) => [252, 240, 212],
            (0..=4, 9..) => [173, 159, 137],
            _ => base,
        },
        PolarBear => match (side, y) {
            (5, 7) | (7, 9..=10) | (6, 9) => [43, 53, 68],
            (6.., 8..=11) => [255, 254, 240],
            (0..=3, _) | (_, 13..) => [152, 186, 202],
            _ => base,
        },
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
    if meta == u64::from(eggs::DRAGON) {
        for (i, w) in [2usize, 3, 4, 4, 5, 5, 6, 6, 6, 6, 5, 5, 4, 2]
            .into_iter()
            .enumerate()
        {
            let y = i + 1;
            for (x, pixel) in c.pixels[y].iter_mut().enumerate().take(8 + w).skip(8 - w) {
                let edge = x.min(15 - x);
                let color = match (edge, y) {
                    (4..=6, 7) | (5..=6, 8) => [213, 100, 252],
                    (4, 3..=5) | (3, 3..=4) => [172, 171, 196],
                    (5..=7, 2..=4) => [88, 72, 120],
                    (6..=7, 10..=11) => [105, 59, 137],
                    (4..=6, 12) => [149, 90, 176],
                    _ if x > 8 || y >= 12 => [29, 22, 39],
                    _ => [60, 50, 76],
                };
                *pixel = Some(color);
            }
        }
        return;
    }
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
            } else if egg.tadpole() {
                match (x, y) {
                    (5 | 10, 7) => [20, 18, 22],
                    (5..=10, 9) => [164, 118, 73],
                    (7, 10) | (8, 11) | (9, 12) => [209, 176, 115],
                    _ => base,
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
        Fox => {
            pair(5, 2, [60, 37, 39]);
            pair(5, 3, [254, 190, 112]);
            pair(5, 4, [203, 75, 36]);
        }
        Panda => {
            pair(4, 2, [51, 54, 58]);
            pair(4, 3, [36, 41, 46]);
            pair(5, 2, [67, 74, 75]);
        }
        Bat => {
            pair(5, 4, [62, 53, 79]);
            pair(5, 5, [178, 106, 128]);
        }
        Rabbit => {
            pair(5, 4, [156, 106, 80]);
            pair(5, 5, [249, 174, 174]);
        }
        Cat => {
            pair(5, 5, [150, 86, 45]);
            pair(5, 6, [238, 163, 91]);
        }
        Goat => {
            pair(4, 2, [85, 74, 73]);
            pair(4, 3, [125, 107, 89]);
            pair(5, 4, [143, 119, 94]);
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
    for egg in eggs::all() {
        let mut c = Sprite::default();
        draw(&mut c, egg.meta.into());
        let i = match egg.kind {
            Chicken | CaveSpider | Silverfish | Armadillo | Ocelot | Rabbit | Cat | Parrot
            | Bat | Endermite | Allay | LanternMoth => 0,
            Horse | Cow | Mooshroom | Enderman | Ghast | Slime | MagmaCube | PolarBear | Panda
            | Hoglin | Zoglin | Ravager | IronGolem | Sniffer | Warden | Donkey | Mule | Camel
            | CamelHusk | HappyGhast | SkeletonHorse | ZombieHorse | Llama | TraderLlama => 2,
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
    assert_eq!(sizes, [12, 53, 24]);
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
    for n in (298..=317).chain(725..=728).filter_map(armor_tile) {
        used.insert([n % 16 * 16, n / 16 * 16]);
    }
    let atlas = sheet();
    let mut art = HashSet::new();
    for (meta, name) in eggs::all()
        .map(|e| (e.meta, e.name))
        .chain([(eggs::DRAGON, "Ender Dragon")])
    {
        let [x, y] = origin(Stack {
            meta: meta.into(),
            ..Stack::one(383)
        });
        assert!(used.insert([x, y]), "{}", name);
        let pixels = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect::<Vec<_>>();
        assert!(pixels.iter().filter(|p| p[3] > 0).count() > 70);
        assert!(art.insert(pixels), "{}", name);
    }
}
