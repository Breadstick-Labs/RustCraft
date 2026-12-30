//! The silhouette indicates delivery, the seal shows potency or duration,
//! and a small mark in the fluid distinguishes effects independently of hue.
use super::*;
use rustcraft_survival::alchemy::{self, Delivery, Effect, Formula, Grade};

const BASES: [u16; 6] = [0, 16, 32, 64, 8192, 16384];

pub(super) fn variants() -> impl Iterator<Item = u16> {
    // Drinkable and splash forms. The combined flags are aliases.
    BASES.into_iter().chain(
        [0x2000, 0x4000]
            .into_iter()
            .flat_map(|form| (1..80).map(move |code| form + code))
            .filter(|&meta| alchemy::dose(meta).is_some()),
    )
}

// These numbers remain part of the texture pack interface. The art and
// in-game descriptions use live formula data, independent of old timings.
pub(super) fn tile(meta: u16) -> u32 {
    use Effect::*;
    let Some(dose) = alchemy::dose(meta) else {
        return BASES
            .iter()
            .position(|&m| m == meta)
            .map_or(255, |index| 176 + index as u32);
    };
    let effect = match dose.effect {
        Regeneration => 0,
        Speed => 1,
        FireResistance => 2,
        Poison => 3,
        Healing => 4,
        Weakness => 5,
        Strength => 6,
        Slowness => 7,
        Harming => 8,
        WaterBreathing => return 268 + u32::from(meta & 64 != 0) + 2 * u32::from(dose.splash),
        _ => return 255,
    };
    let grade = if dose.amplifier > 0 {
        1
    } else if dose.ticks > 1 && meta & 64 != 0 {
        2
    } else {
        0
    };
    let i = 6 + 6 * effect + 3 * u32::from(dose.splash) + grade;
    if i < 16 { 176 + i } else { 204 + i - 16 }
}

// Every vessel uses the same glass, liquid and stopper slots. The
// opening pose swaps only the rim so the contents stay put during use.
const GLASS: [Rgb; 7] = [
    [26, 26, 48],
    [46, 56, 89],
    [71, 88, 123],
    [101, 155, 177],
    [144, 201, 209],
    [187, 229, 222],
    [243, 255, 255],
];
const CORK: [Rgb; 4] = [[66, 32, 44], [118, 60, 36], [184, 109, 49], [255, 172, 75]];

type Lip = [&'static [u8; 16]; 5];
const JAR: Lip = [
    b"................",
    b"...00......00...",
    b"...056....430...",
    b"...0652111230...",
    b"...0323443320...",
];
const BOTTLE: Lip = [
    b"................",
    b"....00....00....",
    b"....05....30....",
    b"....06511430....",
    b"....02233220....",
];

fn vessel(
    c: &mut Sprite,
    mut rows: [&[u8; 16]; 16],
    glass: [Rgb; 7],
    fluid: [Rgb; 5],
    seal: [Rgb; 4],
    lip: Option<Lip>,
) {
    if let Some(rim) = lip {
        rows[..5].copy_from_slice(&rim);
    }

    let mut ink = [[0; 3]; 16];
    ink[..7].copy_from_slice(&glass);
    ink[7..12].copy_from_slice(&fluid);
    ink[12..].copy_from_slice(&seal);
    c.open.fill(u16::MAX);
    c.stamp([0, 0], &rows, &ink);
}

pub(super) fn draw(c: &mut Sprite, stack: Stack, open: bool) {
    match stack.id {
        374 => return vessel(c, EMPTY, GLASS, [[0; 3]; 5], CORK, None),
        620 => {
            return vessel(
                c,
                HONEY,
                GLASS,
                [
                    [120, 48, 14],
                    [185, 86, 11],
                    [246, 153, 25],
                    [255, 204, 53],
                    [255, 244, 138],
                ],
                CORK,
                open.then_some(JAR),
            );
        }
        583 => {
            return vessel(
                c,
                BREATH,
                GLASS,
                [
                    [65, 38, 83],
                    [105, 54, 109],
                    [167, 67, 158],
                    [215, 115, 216],
                    [255, 187, 228],
                ],
                CORK,
                None,
            );
        }
        841 => {
            return vessel(
                c,
                EXPERIENCE,
                GLASS,
                [
                    [27, 99, 81],
                    [53, 147, 71],
                    [128, 200, 58],
                    [181, 227, 53],
                    [245, 253, 134],
                ],
                CORK,
                None,
            );
        }
        677 => {
            let glass = [
                [20, 17, 36],
                [40, 33, 63],
                [24, 67, 92],
                [31, 115, 132],
                [45, 161, 157],
                [92, 203, 191],
                [170, 241, 207],
            ];
            vessel(
                c,
                OMEN,
                glass,
                [
                    [32, 16, 51],
                    [95, 43, 112],
                    [126, 48, 107],
                    [253, 49, 97],
                    [113, 46, 118],
                ],
                CORK,
                open.then_some(BOTTLE),
            );
            // A scale etched into the heel still shows the level with the cork off.
            let level = stack.meta.min(4) as usize;
            for i in 0..=level {
                c.stamp([8 - level + i * 2, 13], &[b"0"], &[glass[6]]);
            }
            return;
        }
        _ => {}
    }
    let Some((f, form)) = Formula::read(stack) else {
        return;
    };
    let seal = match f.grade() {
        Grade::Base => CORK,
        Grade::Strong => [[83, 40, 23], [174, 83, 16], [255, 187, 25], [255, 254, 164]],
        Grade::Long => [[12, 42, 55], [29, 83, 106], [36, 191, 161], [148, 255, 211]],
    };
    let shape = match form {
        Delivery::Splash => SPLASH,
        Delivery::Lingering => MIST,
        Delivery::Drink => DRINK,
        Delivery::Tipped => return,
    };
    let legacy = stack.id == 373 && stack.meta == 8192;
    let color = if legacy { [100, 161, 165] } else { solution(f) };
    let fluid = [
        shade(color, 112),
        shade(color, 174),
        color,
        light(color, 83),
        light(color, 163),
    ];
    vessel(c, shape, GLASS, fluid, seal, open.then_some(BOTTLE));
    let splash = form == Delivery::Splash;
    // The gold diamond and pendant ends stay on the neck after uncorking.
    let neck = if splash { 7 } else { 5 };
    match f.grade() {
        Grade::Strong => c.stamp([neck, 3], &[b"..3...", b".2321.", b"..1..."], &seal),
        Grade::Long => c.stamp([neck, 4], &[b"322221", b"2....1"], &seal),
        Grade::Base => {}
    }
    let mark = if legacy {
        [b".....", b".....", b".0.0.", b"....."]
    } else {
        elixirs::badge(f.kind())
    };
    let x = if splash { 5 } else { 6 };
    // Leave the palest formulas legible on monochrome displays.
    if color[0] as u16 * 3 + color[1] as u16 * 6 + color[2] as u16 >= 1790 {
        c.stamp([x, 9], &[b"00000"; 4], &[shade(color, 191)]);
    }
    c.stamp([x, 9], &mark, &[light(color, 218)]);
}

const EMPTY: [&[u8; 16]; 16] = [
    b"................",
    b"................",
    b".....000000.....",
    b"....06555430....",
    b"....03122220....",
    b".....05.030.....",
    b"....05...020....",
    b"...06.....020...",
    b"..064......010..",
    b"..056......020..",
    b"..04.......020..",
    b"..03......0420..",
    b"..044.....0420..",
    b"...034...0320...",
    b"....02344320....",
    b".....000000.....",
];

const DRINK: [&[u8; 16]; 16] = [
    b"......cccc......",
    b".....cffedc.....",
    b".....ceeddc.....",
    b"....06555430....",
    b"....02111120....",
    b".....04..20.....",
    b"....05bba920....",
    b"...06bbbaa920...",
    b"..06baaaaa9820..",
    b"..046a99999880..",
    b"..046999999830..",
    b"..039999989850..",
    b"..028899888830..",
    b"...0288887710...",
    b"....02233310....",
    b".....000000.....",
];

const SPLASH: [&[u8; 16]; 16] = [
    b"............cc..",
    b"..........ccffc.",
    b".........cfedfec",
    b"........06cdeedc",
    b".......0650cdc..",
    b".....0054120....",
    b"....06bba010....",
    b"...06baaaa920...",
    b"..05baaa99940...",
    b".064a99999970...",
    b".046999999830...",
    b".039999989850...",
    b".028899888830...",
    b"..0288887710....",
    b"...02344310.....",
    b"....000000......",
];

const MIST: [&[u8; 16]; 16] = [
    b"......cccc......",
    b"..6..cfeedc..5..",
    b".545.ceeddc.....",
    b"..3.06555430.6..",
    b"....03111220....",
    b".....04..20.....",
    b"...006bbba920...",
    b"..065baaaaa420..",
    b".066a9999999930.",
    b"055a999999999430",
    b"0599999999999820",
    b"0499999999898850",
    b"0388899989888430",
    b".02888888877710.",
    b"..002233333100..",
    b".....000000.....",
];

const HONEY: [&[u8; 16]; 16] = [
    b".....cccccc.....",
    b"....cffffedc....",
    b"....ceeeddcc....",
    b"...0665555430...",
    b"...0321111120...",
    b"....056ba9210...",
    b"...06bbbaa920...",
    b"..06abbbbbba20..",
    b".066baaba999820.",
    b".056a9999999820.",
    b".0599999ba99820.",
    b".03999999998810.",
    b".02888888888710.",
    b"..027777777720..",
    b"...0223443310...",
    b"....00000000....",
];

const OMEN: [&[u8; 16]; 16] = [
    b"......cccc......",
    b".....cffedc.....",
    b".....ceeddc.....",
    b"....06555430....",
    b"....02111120....",
    b".....04..20.....",
    b"....05..0120....",
    b"...06...01220...",
    b"..06bbbbbbbb20..",
    b"..048877778810..",
    b".037aa7887aa720.",
    b".027aa7887aa710.",
    b".02777877877710.",
    b"..027777777770..",
    b"...0233443320...",
    b"....00000000....",
];

const BREATH: [&[u8; 16]; 16] = [
    b"......cccc......",
    b".....cffedc.....",
    b".....ceeddc.....",
    b"....06555430....",
    b"....02211220....",
    b".....05.320.....",
    b"....06.a.020....",
    b"...05a.ba.020...",
    b"..06ba.aa9.b20..",
    b"..05ba9ba9a810..",
    b"..06bab9a99810..",
    b"..04a99ba89820..",
    b"..028a98988710..",
    b"...0278887710...",
    b"....02344310....",
    b".....000000.....",
];

const EXPERIENCE: [&[u8; 16]; 16] = [
    b".......cccc.....",
    b"......cffedc....",
    b"......ceeddc....",
    b".....06555430...",
    b".....02111120...",
    b"......05.20.....",
    b"....005.ba20....",
    b"...05bbbaaa30...",
    b"..06baba999920..",
    b"..046a9b999970..",
    b"..0469aba99a70..",
    b"..0399b9989870..",
    b"..028899888710..",
    b"...0288887710...",
    b"....02233310....",
    b".....000000.....",
];

#[test]
fn effect_marks_stay_distinct_in_grayscale_on_both_bottle_shapes() {
    let mut labels = std::collections::HashMap::new();
    for meta in variants() {
        let Some(dose) = alchemy::dose(meta) else {
            continue;
        };
        let [x, y] = origin(Stack {
            meta: u64::from(meta),
            ..Stack::one(373)
        });
        let left = x + if dose.splash { 5 } else { 6 };
        let label = std::array::from_fn::<_, 20, _>(|i| {
            let (u, v) = (i as u32 % 5, i as u32 / 5);
            let [r, g, b, _] = sheet()[(left + u, y + 9 + v)].0;
            3 * u16::from(r) + 6 * u16::from(g) + u16::from(b) >= 1920
        });
        assert!(label.contains(&true));
        if let Some(effect) = labels.insert(label, dose.effect) {
            assert_eq!(effect, dose.effect);
        }
    }
}

#[test]
fn every_brew_has_the_art_of_its_actual_dose() {
    let atlas = sheet();
    let mut profiles = Vec::new();
    let mut art = std::collections::HashSet::new();
    for meta in BASES
        .into_iter()
        .chain((0..=u16::MAX).filter(|&m| alchemy::dose(m).is_some()))
    {
        let [x, y] = origin(Stack {
            meta: u64::from(meta),
            ..Stack::one(373)
        });
        let pixels: Vec<_> = (0..256)
            .map(|i| atlas[(x + i % 16, y + i / 16)].0)
            .collect();
        assert!(pixels.iter().any(|p| p[3] > 0), "missing {meta}");
        if let Some(dose) = alchemy::dose(meta) {
            if let Some((_, seen)) = profiles.iter().find(|(d, _)| *d == dose) {
                assert_eq!(seen, &[x, y], "alias {meta}");
                continue;
            }
            profiles.push((dose, [x, y]));
        }
        assert!(art.insert(pixels), "same art on different brews, {meta}");
    }
    assert_eq!(art.len(), 54);
}
