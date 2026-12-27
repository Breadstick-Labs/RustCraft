//! Resolve coat and voice independently at birth. Travelling to a different
//! habitat never repaints a resident or rerolls its voice.
use super::*;
use Creature::*;
use rustcraft_voxel::climate::Habitat::{self, *};

fn snow(h: Habitat) -> bool {
    matches!(
        h,
        SnowyPlains
            | IceSpikes
            | FrozenOcean
            | SnowyTaiga
            | FrozenRiver
            | SnowyBeach
            | FrozenPeaks
            | JaggedPeaks
            | SnowySlopes
            | Grove
            | IceCaves
    )
}

pub(in crate::life::wildlife) fn regional_coat(kind: Creature, h: Habitat, draw: u64) -> u8 {
    let choice = |n: u64| (draw % n) as u8;
    match kind {
        Pig | Cow | Chicken | Sheep | Frog => match h {
            Desert | WarmOcean | Jungle | SparseJungle | BambooJungle | Savanna
            | SavannaPlateau | WindsweptSavanna | NetherWastes | SoulSandValley | WarpedForest
            | CrimsonForest | BasaltDeltas | Badlands | ErodedBadlands | WoodedBadlands
            | MangroveSwamp => 1,
            DeepFrozenOcean | DeepDark | TheEnd | EndBarrens | EndMidlands | EndHighlands
            | SmallEndIslands => 2,
            _ if snow(h) => 2,
            _ if kind == Frog => 0,
            LukewarmOcean | DeepLukewarmOcean => 1,
            ColdOcean
            | DeepColdOcean
            | OldGrowthPineTaiga
            | OldGrowthSpruceTaiga
            | Taiga
            | WindsweptForest
            | WindsweptGravellyHills
            | WindsweptHills
            | StonyPeaks
            | DappledForest => 2,
            _ => 0,
        },
        Wolf => match h {
            SnowyTaiga => 1,
            OldGrowthPineTaiga => 2,
            OldGrowthSpruceTaiga => 3,
            Jungle | SparseJungle | BambooJungle => 4,
            Grove => 5,
            Savanna | SavannaPlateau | WindsweptSavanna => 6,
            Badlands | WoodedBadlands | ErodedBadlands => 7,
            Forest => 8,
            _ => 0,
        },
        Fox => u8::from(snow(h)),
        Rabbit if snow(h) => {
            if choice(5) < 4 {
                1
            } else {
                3
            }
        }
        Rabbit if h == Desert => 4,
        Rabbit => match choice(10) {
            0..=4 => 0,
            5..=8 => 5,
            _ => 2,
        },
        // A blue axolotl is a rare breeding outcome only.
        Axolotl | Llama | TraderLlama => choice(4),
        Parrot => choice(5),
        ZombieNautilus => u8::from(h == WarmOcean),
        _ => 0,
    }
}

pub(super) fn wool(h: Habitat, draw: u64) -> u8 {
    // The common color varies with the same climate as farm animal coats.
    let (common, uncommon, rare) = match regional_coat(Sheep, h, draw) {
        1 => (12, 0, 15), // warm
        2 => (15, 0, 12), // cold
        _ => (0, 15, 12),
    };
    match draw % 100 {
        0..=4 => 7, // gray
        5..=9 => 8, // light gray
        10..=14 => uncommon,
        15..=17 => rare,
        // One in 500 of the remaining 82% are pink.
        _ if (draw / 100).is_multiple_of(500) => 6,
        _ => common,
    }
}

pub(super) fn paint(e: &mut Entity, kind: Creature, h: Habitat, draw: u64) {
    // Only a wild herd rolls juvenile goats. Egg and cage arrivals
    // use the same voice and horn rolls but always start as adults.
    if kind == Goat && mix(draw ^ 0x54f7).is_multiple_of(20) {
        e.body = Body::Young(Goat);
    }
    paint_coat(e, kind, h, draw);
}

pub(super) fn paint_coat(e: &mut Entity, kind: Creature, h: Habitat, draw: u64) {
    if !matches!(
        kind,
        Pig | Cow
            | Chicken
            | Frog
            | Goat
            | Wolf
            | Fox
            | Rabbit
            | Axolotl
            | Llama
            | TraderLlama
            | Parrot
            | ZombieNautilus
    ) {
        return;
    }
    let voices = kind.voices().len() as u64;
    let sound = mix(draw ^ 0x8ff2_4d6b);
    let voice = match kind {
        Goat => u8::from(sound.is_multiple_of(50)),
        _ if voices > 1 => (sound % voices) as u8,
        _ => 0,
    };
    e.form = Form::breed(kind, regional_coat(kind, h, draw), voice);
    if kind == Goat && !matches!(e.body, Body::Young(_)) {
        let horns = mix(draw ^ 0xa915);
        if horns.is_multiple_of(10) {
            e.set_horns(if (horns >> 32) & 1 == 0 {
                form::Horns::Left
            } else {
                form::Horns::Right
            });
        }
    }
}
