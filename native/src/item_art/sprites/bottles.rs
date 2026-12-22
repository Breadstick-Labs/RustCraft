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

// A wide jar with a dipped lip and a bubble under the honey line.
// Keep the shoulder and base identical in the raised and sealed poses.
fn honey(c: &mut Sprite, open: bool) {
    let ink = [
        [60, 81, 106],
        [120, 169, 188],
        [189, 232, 231],
        [255, 255, 239],
        [126, 55, 21],
        [199, 92, 14],
        [246, 153, 25],
        [255, 201, 50],
        [255, 232, 116],
        [255, 246, 189],
    ];
    if open {
        c.stamp([4, 2], &[b"32____21", b"21000010", b"12322211"], &ink);
    } else {
        c.stamp([5, 1], &[b"877655", b"655554", b"454444"], &ink);
        c.stamp([4, 3], &[b"33222111", b"10000000"], &ink);
    }
    c.stamp(
        [2, 5],
        &[
            b"...257651...",
            b"..32776651..",
            b".3288898771.",
            b"239777766651",
            b"327766677650",
            b"216666697650",
            b"216656666550",
            b"215555555540",
            b".3244444410.",
            b"..12221100..",
        ],
        &ink,
    );
}

pub(super) fn draw(c: &mut Sprite, stack: Stack, open: bool) {
    if stack.id == 620 {
        honey(c, open);
        return;
    }
    let glass = [
        [55, 81, 114],
        [108, 158, 184],
        [172, 222, 233],
        [249, 255, 249],
    ];
    if stack.id == 374 {
        c.stamp(
            [2, 2],
            &[
                b"...332221...",
                b"...210001...",
                b"....2..1....",
                b"....3..1....",
                b"...32..21...",
                b"..32....21..",
                b".32......21.",
                b".32......10.",
                b".3......211.",
                b".21......30.",
                b"..22....110.",
                b"...3211210..",
                b"....11110...",
            ],
            &glass,
        );
        return;
    }
    let Some((f, form)) = Formula::read(stack) else {
        return;
    };
    let seal = match f.grade() {
        Grade::Base => [[98, 46, 38], [176, 98, 42], [243, 167, 80]],
        Grade::Strong => [[153, 79, 16], [255, 187, 25], [255, 254, 164]],
        Grade::Long => [[29, 83, 106], [36, 191, 161], [148, 255, 211]],
    };
    let splash = form == Delivery::Splash;
    if form == Delivery::Lingering {
        c.stamp([5, 1], &[b".2211.", b"221110", b"100000"], &seal);
        c.stamp(
            [1, 3],
            &[
                b"....332221....",
                b"....210001....",
                b".....3..1.....",
                b"....32..11....",
                b"..332....11...",
                b".322......11..",
                b"332........11.",
                b"321........11.",
                b"21.........31.",
                b".21........10.",
                b"..231....110..",
                b"...32111100...",
            ],
            &glass,
        );
        // Airborne sparkles frame the short vial.
        c.stamp([1, 1], &[b".2........31.", b"23.........1."], &glass);
    } else if splash {
        c.stamp(
            [7, 1],
            &[b"...22..", b"..2110.", b"...1100", b"....00."],
            &seal,
        );
        c.stamp(
            [1, 2],
            &[
                b".......32....",
                b"......2310...",
                b"......21210..",
                b"....233..11..",
                b"..232..2211..",
                b".3221111110..",
                b"332......121.",
                b"32.........1.",
                b"21.........1.",
                b"21........30.",
                b".21......10..",
                b"..22111100...",
                b"....1000.....",
            ],
            &glass,
        );
    } else {
        if open {
            c.stamp([5, 2], &[b".3221."], &glass);
        } else {
            c.stamp([6, 1], &[b"2211", b"1110", b"0000"], &seal);
        }
        c.stamp(
            [2, 3],
            &[
                b"...332221...",
                b"...100000...",
                b"....3..1....",
                b"...32..21...",
                b"..32....21..",
                b".32......21.",
                b"33........21",
                b"31........11",
                b"21........30",
                b"12........10",
                b".211....110.",
                b"..21112100..",
            ],
            &glass,
        );
        if open {
            c.stamp([5, 3], &[b"300001", b"233211"], &glass);
        }
    }
    // Reserve the central five columns for the effect. The pale reflection
    // breaks at the meniscus, leaving the glyph clear even on a cyan dose.
    let legacy = stack.id == 373 && stack.meta == 8192;
    let color = if legacy { [100, 161, 165] } else { solution(f) };
    let mark = if legacy {
        [b".....", b".....", b".0.0.", b"....."]
    } else {
        elixirs::badge(f.kind())
    };
    let fluid = [
        shade(color, 112),
        shade(color, 169),
        color,
        light(color, 83),
        glass[3],
        shade(color, 221),
        light(color, 174),
    ];
    c.stamp(
        [if splash { 2 } else { 3 }, 7],
        &[
            b"...6633...",
            b"..433323..",
            b".43222225.",
            b"3422222251",
            b"3225555510",
            b"1555555110",
            b"..115510..",
        ],
        &fluid,
    );
    let x = if splash { 5 } else { 6 };
    // Leave the palest formulas legible on monochrome displays.
    if color[0] as u16 * 3 + color[1] as u16 * 6 + color[2] as u16 >= 1790 {
        c.stamp([x, 9], &[b"00000"; 4], &[shade(color, 191)]);
    }
    c.stamp([x, 9], &mark, &[light(color, 218)]);
    match f.grade() {
        Grade::Strong if splash => {
            c.stamp([9, 1], &[b".221.", b"..210", b"1..11", b".10.."], &seal)
        }
        Grade::Strong if open => c.stamp([5, 5], &[b"221110"], &seal),
        Grade::Strong => c.stamp([5, 1], &[b"221221", b"100010", b".1..1."], &seal),
        Grade::Long => c.stamp(
            [if splash { 6 } else { 5 }, 4],
            &[b"221111", b"20..01"],
            &seal,
        ),
        Grade::Base => {}
    }
}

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
