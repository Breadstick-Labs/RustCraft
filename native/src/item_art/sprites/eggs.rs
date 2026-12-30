//! Each spawn egg has its own shell. Drawing the rim after the shell leaves
//! space for fine horns, fins and wings, even on the smallest profiles.
use super::*;
use rustcraft_survival::{eggs, life::Creature};

static SHELLS: Sheet = Sheet::new(include_bytes!("../../../assets/classic/eggs.png"), 10, 9);

// The first number is the public pack tile. The second addresses the
// original shell atlas and is independent of the species discriminant.
#[rustfmt::skip]
fn shell(meta: u64) -> Option<(u32, u32)> {
    use Creature::*;
    if meta == u64::from(eggs::DRAGON) {
        return Some((602, 88));
    }
    let egg = eggs::from_meta(meta)?;
    Some(match egg.kind {
        Zombie if egg.infected()   => (210,  0),
        Creeper                    => (157,  1),
        Skeleton                   => (156,  2),
        Spider                     => (158,  3),
        Zombie                     => (149,  4),
        Slime                      => (249,  5),
        Ghast                      => (252,  6),
        Pigman                     => (253,  7),
        Enderman                   => (250,  8),
        CaveSpider                 => (159,  9),
        Silverfish                 => (248, 10),
        Blaze                      => (251, 11),
        MagmaCube                  => (254, 12),
        Pig                        => ( 95, 13),
        Sheep                      => (117, 14),
        Cow                        => (142, 15),
        Chicken                    => (143, 16),
        Squid                      => (146, 17),
        Wolf                       => (145, 18),
        Mooshroom                  => (144, 19),
        SnowGolem                  => (147, 20),
        Horse                      => (220, 21),
        Villager                   => (148, 22),
        TropicalFish               => (264, 23),
        Cod                        => (265, 24),
        Salmon                     => (266, 25),
        Pufferfish                 => (267, 26),
        GlowSquid                  => (737, 27),
        Bee                        => (916, 28),
        Armadillo                  => (310, 29),
        Ocelot                     => (311, 30),
        PolarBear                  => (312, 31),
        Rabbit                     => (313, 32),
        Cat                        => (314, 33),
        Parrot                     => (315, 34),
        Goat                       => (316, 35),
        Bat                        => (317, 36),
        Fox                        => (318, 37),
        Panda                      => (319, 38),
        Piglin                     => (540, 39),
        PiglinBrute                => (541, 40),
        Hoglin                     => (542, 41),
        Zoglin                     => (543, 42),
        WitherSkeleton             => (544, 43),
        Strider                    => (545, 44),
        Husk                       => (546, 45),
        Stray                      => (547, 46),
        Bogged                     => (548, 47),
        Parched                    => (549, 48),
        Frostbite                  => (550, 49),
        Drowned                    => (551, 50),
        Phantom                    => (552, 51),
        Pillager                   => (553, 52),
        Vindicator                 => (554, 53),
        Evoker                     => (555, 54),
        Ravager                    => (556, 55),
        Witch                      => (557, 56),
        Vex                        => (558, 57),
        Breeze                     => (559, 58),
        CopperGolem                => (560, 59),
        IronGolem                  => (561, 60),
        Creaking                   => (562, 61),
        SulfurCube                 => (563, 62),
        Allay                      => (564, 63),
        Sniffer                    => (565, 64),
        Warden                     => (566, 65),
        Endermite                  => (567, 66),
        Shulker                    => (568, 67),
        Frog if egg.tadpole()      => (570, 69),
        Frog                       => (569, 68),
        Turtle                     => (571, 70),
        Axolotl                    => (572, 71),
        Dolphin                    => (573, 72),
        Nautilus                   => (574, 73),
        ZombieNautilus             => (575, 74),
        Guardian                   => (589, 75),
        ElderGuardian              => (590, 76),
        Donkey                     => (591, 77),
        Mule                       => (592, 78),
        Llama                      => (593, 79),
        TraderLlama                => (594, 80),
        WanderingTrader            => (595, 81),
        Camel                      => (596, 82),
        CamelHusk                  => (597, 83),
        SkeletonHorse              => (598, 84),
        ZombieHorse                => (599, 85),
        HappyGhast                 => (600, 86),
        Wither                     => (601, 87),
        LanternMoth                => (603, 89),
        Giant | Illusioner | Mannequin | ArmorStand => return None,
    })
}

pub(super) fn tile(meta: u64) -> u32 {
    shell(meta).map_or(255, |(tile, _)| tile)
}

pub(super) fn draw(c: &mut Sprite, meta: u64) {
    if let Some((_, index)) = shell(meta) {
        c.layer(&SHELLS, index);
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
