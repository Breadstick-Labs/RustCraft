//! Stable plank metadata shared by inventory, building shapes and effects.
//! Natural logs, leaves and saplings retain their own narrower sets.
use super::Block;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Sound {
    Wood,
    Cherry,
    Nether,
    Bamboo,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind {
    pub meta: u8,
    pub name: &'static str,
    pub planks: Block,
    pub origin: Block,
    pub sound: Sound,
    pub ink: u8,
    combustible: bool,
}

macro_rules! kinds {
    ($($meta:literal => ($name:literal, $board:ident, $raw:ident, $group:ident, $ink:literal, $burns:literal)),+ $(,)?) => {
        pub const ALL: &[Kind] = &[$(Kind {
            meta: $meta, name: $name, planks: Block::$board,
            origin: Block::$raw, sound: Sound::$group, ink: $ink, combustible: $burns,
        }),+];
        pub(super) const PLANKS: [Block;ALL.len()] = [$(Block::$board),+];
        const _: () = {
            let mut i = 0;
            while i < ALL.len() {
                assert!(ALL[i].meta as usize == i);
                i += 1;
            }
        };
    }
}

kinds! {
    0 => ("Oak", Planks, Log, Wood, 163, true),
    1 => ("Spruce", SprucePlanks, SpruceLog, Wood, 164, true),
    2 => ("Birch", BirchPlanks, BirchLog, Wood, 165, true),
    3 => ("Jungle", JunglePlanks, JungleLog, Wood, 166, true),
    4 => ("Acacia", AcaciaPlanks, AcaciaLog, Wood, 167, true),
    5 => ("Dark Oak", DarkOakPlanks, DarkOakLog, Wood, 168, true),
    6 => ("Mangrove", MangrovePlanks, MangroveLog, Wood, 169, true),
    7 => ("Cherry", CherryPlanks, CherryLog, Cherry, 170, true),
    8 => ("Pale Oak", PaleOakPlanks, PaleOakLog, Wood, 171, true),
    9 => ("Poplar", PoplarPlanks, PoplarLog, Wood, 172, true),
    10 => ("Crimson", CrimsonPlanks, CrimsonStem, Nether, 173, false),
    11 => ("Warped", WarpedPlanks, WarpedStem, Nether, 174, false),
    12 => ("Bamboo", BambooPlanks, BambooBlock, Bamboo, 208, true),
}

pub fn get(meta: u64) -> Option<&'static Kind> {
    ALL.get(usize::try_from(meta).ok()?)
}

impl Kind {
    pub const fn burns(self) -> bool {
        self.combustible
    }

    pub(super) fn fixture(self, id: u16) -> Option<Block> {
        let kind = usize::from(self.meta);
        Some(match id {
            63 | 68 | 212 | 213 | 323 | 600 => return super::signs::plain(id, self.meta),
            64 | 324 => Block::wood_door(kind, 0, false, false, false),
            72 => Block::wood_plate(kind, false),
            85 => Block::wood_fence(kind, false),
            206 => Block::wood_button(kind, 0, false),
            96 if kind == 0 => Block::Trapdoor,
            96 => Block::hatch(kind, 0, false, false, false),
            107 => Block::gate(kind, 0, false),
            _ => return None,
        })
    }
}

impl Block {
    pub fn wood_kind(self) -> Option<&'static Kind> {
        let meta = match self.launch_id() {
            203..=205 => 12,
            id @ 4354..=4366 => (id - 4354) as u8,
            138 | 141 if self.variant() == 13 => 12, // Mosaic is not a plank.
            5
            | 17
            | 63
            | 64
            | 68
            | 72
            | 85
            | 96
            | 107
            | 138
            | 141
            | 151..=153
            | 206
            | 212
            | 213 => self.variant(),
            _ => return None,
        };
        get(u64::from(meta))
    }

    /// Saved forms introduced with bamboo and the new wooden devices.
    pub const fn is_joinery(self) -> bool {
        self.state_id() >= Self::Bamboo.state_id()
            && self.state_id() <= Self::WetUpperOpenBambooTrapdoorWest.state_id()
    }
}
