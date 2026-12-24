//! Extra ingredients act on the same formula regardless of delivery.
//! The old stand also accepted preparations that cannot be started with
//! newer ingredients. Keep those exact transformations for old inventories.
use super::formula::*;
use crate::Stack;

fn modify(formula: Formula, ingredient: u16) -> Option<Formula> {
    use Grade::*;
    use Kind::*;
    let kind = formula.kind();
    let grade = formula.grade();
    let (target, quality) = match (kind, ingredient) {
        (Water, 372) => (Awkward, Base),
        (Water, 348) => (Thick, Base),
        (Water, 1 | 30 | 181 | 331 | 353 | 370 | 375 | 377 | 378 | 382 | FOOT | BREEZE_ROD) => {
            (Mundane, Base)
        }
        (Water, 376) => (Weakness, Base),
        (Awkward, GOLDEN_CARROT) => (NightVision, Base),
        (Awkward, FOOT) => (Leaping, Base),
        (Awkward, 378) => (FireResistance, Base),
        (Awkward, 353) => (Swiftness, Base),
        (Awkward, crate::fish::PUFFER) => (WaterBreathing, Base),
        (Awkward, 382) => (Healing, Base),
        (Awkward, 375) => (Poison, Base),
        (Awkward, 370) => (Regeneration, Base),
        (Awkward, 377) => (Strength, Base),
        (Awkward, SHELL) => (TurtleMaster, Base),
        (Awkward, MEMBRANE) => (SlowFalling, Base),
        (Awkward, 1) => (Infestation, Base),
        (Awkward, 181) => (Oozing, Base),
        (Awkward, 30) => (Weaving, Base),
        (Awkward, BREEZE_ROD) => (WindCharging, Base),
        (Awkward, ICE_BALL) => (Freezing, Base),
        (NightVision, 376) => (Invisibility, grade),
        (Swiftness | Leaping, 376) if grade != Strong => (Slowness, grade),
        (Healing | Poison, 376) => (Harming, if grade == Long { Base } else { grade }),
        (_, 331) if grade == Base => (kind, Long),
        (_, 348) if grade == Base => (kind, Strong),
        _ => return None,
    };
    Formula::find(target, quality)
}

/// Convert a single bottle. The recipe owns the resulting delivery type,
/// so a puff of breath can replace a splash with a lingering bottle.
pub fn brew(source: Stack, ingredient: u16) -> Option<Stack> {
    if source.count != 1 {
        return None;
    }
    let (formula, form) = Formula::read(source)?;
    if source.id == 373
        && let Some(meta) = super::mix(source.meta as u16, ingredient)
    {
        return Some(Stack {
            meta: meta.into(),
            ..source
        });
    }
    modern(formula, form, ingredient)
}

fn modern(formula: Formula, form: Delivery, ingredient: u16) -> Option<Stack> {
    use Delivery::*;
    // The Java 26.3 recipe list has no container conversions for Luck,
    // even when the player already has a bottle from Creative.
    if matches!(formula.kind(), Kind::Uncraftable | Kind::Luck) {
        return None;
    }
    Some(match (form, ingredient) {
        (Tipped, _) => return None,
        (Drink, 289) => formula.stack(Splash),
        (Splash, BREATH) => formula.stack(Lingering),
        _ => modify(formula, ingredient)?.stack(form),
    })
}
