//! Domestic animals, facing -Z. Parts use opposite corners on a 32-unit
//! block grid. The same local mesh feeds the game, Studio and scripted shots.
mod breeds;
mod classic;
mod coats;
mod pig;
mod scutes;
pub(super) use scutes::draw as wolf_armor;
#[cfg(test)]
mod tests;

use super::{
    paint::{
        self,
        Face::{self, *},
    },
    rig::{Vertex, cuboid},
};
use breeds::{wolf_fur, wolf_pattern};
use coats::Coat::{self, *};
use rustcraft_survival::life::{Creature, Point};

type Rgb = [u8; 3];
type Grid = [i16; 3];

// Animated wool has one mesh per shape. A negative red component marks
// the material for the instance shader, keeping each cuboid's face shade.
#[derive(Clone, Copy)]
enum Tint {
    Solid(Rgb),
    Plate(Rgb, u8, u8),
    Wool,
    WoolHighlight,
}

impl From<Rgb> for Tint {
    fn from(rgb: Rgb) -> Self {
        Self::Solid(rgb)
    }
}

impl Tint {
    fn channels(self) -> [f32; 3] {
        match self {
            Self::Solid(rgb) | Self::Plate(rgb, ..) => rgb.map(|c| f32::from(c) / 255.),
            Self::Wool => [-1., 0., 0.],
            Self::WoolHighlight => [-1., 12. / 255., 0.],
        }
    }
}

struct Animal<'a> {
    vertices: &'a mut Vec<Vertex>,
    at: Point,
    young: bool,
}

pub(super) fn draw(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,
    fleece: u8,
    young: bool,
    ornate: bool,
    collar: Rgb,
) {
    let mut animal = Animal {
        vertices,
        at,
        young,
    };
    if !ornate {
        return match kind {
            Creature::Chicken => animal.classic_chicken(fleece),
            Creature::Cow | Creature::Mooshroom => {
                animal.classic_cow(kind == Creature::Mooshroom, fleece)
            }
            Creature::Sheep => animal.classic_sheep(fleece),
            Creature::Pig => animal.classic_pig(fleece),
            Creature::Wolf => animal.classic_wolf(fleece, collar),
            _ => unreachable!("not a farm animal: {kind:?}"),
        };
    }
    match kind {
        Creature::Chicken => animal.chicken(fleece),
        Creature::Cow | Creature::Mooshroom => animal.cow(kind == Creature::Mooshroom, fleece),
        Creature::Sheep => animal.sheep(fleece),
        Creature::Pig => animal.pig(fleece),
        Creature::Wolf => animal.wolf(fleece, collar),
        _ => unreachable!("not a farm animal: {kind:?}"),
    }
}

pub(super) fn saddled_pig(vertices: &mut Vec<Vertex>, at: Point, ornate: bool, fleece: u8) {
    let mut animal = Animal {
        vertices,
        at,
        young: false,
    };
    if ornate {
        animal.pig(fleece);
    } else {
        animal.classic_pig(fleece);
    }
    let saddle = animal.vertices.len();
    animal.saddle(ornate);
    animal.joint(saddle, 93);
}

impl Animal<'_> {
    fn part(&mut self, lo: Grid, hi: Grid, color: impl Into<Tint>) -> &mut Self {
        debug_assert!((0..3).all(|i| hi[i] > lo[i]));
        let color = color.into();
        cuboid(
            self.vertices,
            self.at,
            0.,
            std::array::from_fn(|i| f32::from(lo[i] + hi[i]) / 64.),
            std::array::from_fn(|i| f32::from(hi[i] - lo[i]) / 64.),
            color.channels(),
        );
        if let Tint::Plate(_, factor, lift) = color {
            for v in self.vertices.iter_mut().rev().take(36) {
                v.pigment = super::rig::Pigment::Leather {
                    factor,
                    lift,
                    wash: false,
                };
            }
        }
        self
    }

    fn paint(&mut self, face: Face, coat: Coat) -> &mut Self {
        paint::coat(self.vertices, face, coat as usize);
        self
    }

    fn sides(&mut self, coat: Coat) -> &mut Self {
        self.paint(PosX, coat).paint(NegX, coat)
    }

    fn eyes(&mut self, front: Coat, temple: Coat) {
        // The larger Storybook eye wraps onto the side of the head.
        self.paint(Front, front).paint(PosX, temple);
        paint::coat_flipped(self.vertices, NegX, temple as usize);
    }

    fn pair(&mut self, [a, b, c]: Grid, [x, y, z]: Grid, color: impl Into<Tint> + Copy) {
        self.part([a, b, c], [x, y, z], color);
        self.part([-x, b, c], [-a, y, z], color);
    }

    // Tag entire limbs. The upper leg stays embedded in the body at the
    // shader's hip (0.47, ±0.32), and the toes swing with the ankle.
    fn legs(
        &mut self,
        spread: i16,
        knee: i16,
        coat: impl Into<Tint> + Copy,
        ankle: Rgb,
        foot: Rgb,
    ) {
        for x in [-spread, spread] {
            for z in [-10, 10] {
                let start = self.vertices.len();
                self.part([x - 3, knee, z - 3], [x + 3, 17, z + 3], coat);
                self.part([x - 2, 3, z - 2], [x + 2, knee, z + 2], ankle);
                self.part([x - 3, 0, z - 3], [x + 3, 3, z + 2], foot);
                for vertex in &mut self.vertices[start..] {
                    vertex.tile = u32::from(x * z > 0);
                }
            }
        }
    }

    fn chicken(&mut self, coat: u8) {
        let down = if self.young {
            [255, 218, 114]
        } else {
            [247, 227, 189]
        };
        let gold = [241, 155, 55];
        let (down, wing) = self.plumage(
            coat,
            down,
            if self.young {
                [240, 177, 62]
            } else {
                [193, 110, 60]
            },
        );
        self.hen_plumage(down, wing);
        if !self.young {
            self.part([-2, 12, -11], [2, 15, -9], [183, 55, 46]);
        }
        self.part([-5, 14, -10], [5, 23, -1], down)
            .eyes(HenFace, HenProfile);
        self.part([-3, 16, -13], [3, 18, -10], [255, 189, 61])
            .paint(Front, Bill);
        self.part([-2, 15, -12], [2, 16, -10], [213, 111, 37]);
        for x in [-3, 3] {
            let start = self.vertices.len();
            self.part([x - 1, 1, -1], [x + 1, 7, 1], [219, 132, 48]);
            self.part([x - 1, 0, -3], [x + 1, 1, 2], gold);
            self.part([x + 1, 0, -2], [x + 2, 1, 0], gold);
            self.part([x - 2, 0, -2], [x - 1, 1, 0], gold);
            for vertex in &mut self.vertices[start..] {
                vertex.tile = 12 + u32::from(x > 0);
            }
        }
    }

    fn hen_plumage(&mut self, down: Rgb, wing: Rgb) {
        self.part([-6, 8, -7], [6, 16, 8], down)
            .paint(Front, Hackles)
            .paint(Back, Hackles);
        self.part([-5, 6, -6], [5, 8, 6], [227, 184, 120]);
        self.part([-4, 9, -8], [4, 14, -7], down)
            .paint(Front, Hackles);
        if self.young {
            self.pair([6, 9, -4], [7, 15, 5], wing);
            self.part([-3, 11, 8], [3, 15, 10], [255, 234, 154]);
            self.part([-2, 23, -7], [1, 25, -3], [254, 189, 61]);
        } else {
            // Folded copper primaries and a double fan of teal tail feathers.
            self.part([6, 8, -5], [8, 16, 9], wing)
                .paint(PosX, Primaries);
            self.part([-8, 8, -5], [-6, 16, 9], wing);
            paint::coat_flipped(self.vertices, NegX, Primaries as usize);
            self.pair([1, 11, 8], [5, 17, 11], [67, 88, 89]);
            self.part([-2, 15, 7], [2, 20, 10], [45, 59, 68])
                .paint(Back, Plume);
            self.part([-1, 23, -9], [1, 25, -2], [189, 49, 42]);
            self.part([-1, 25, -8], [1, 26, -6], [221, 73, 52]);
            self.part([-1, 25, -5], [1, 26, -3], [221, 73, 52]);
        }
    }

    fn cow(&mut self, fungal: bool, coat: u8) {
        let hide = match (fungal, self.young) {
            (true, false) => [177, 67, 42],
            (true, true) => [215, 107, 55],
            (false, false) => [111, 67, 49],
            (false, true) => [170, 115, 80],
        };
        let hide = self.cow_hide(fungal, coat, hide);
        let shaggy = !fungal && coat == 2;
        let cream = [242, 221, 183];
        let ear = [245, 165, 134];
        let flank = if fungal {
            BracketHide
        } else if shaggy {
            Shag
        } else {
            Piebald
        };
        self.part([-11, 14, -14], [11, 29, 15], hide)
            .sides(flank)
            .paint(Front, Brisket)
            .paint(Back, Rump);
        self.part([-9, 29, -13], [9, 31, 13], hide)
            .paint(Top, Shoulder);
        self.part([-7, 15, -16], [7, 21, -14], cream)
            .paint(Front, Dewlap);
        self.part([-9, 12, -9], [9, 14, 10], cream);
        self.part([-1, 17, 15], [1, 28, 17], cream);
        self.part([-2, 10, 15], [2, 17, 18], [64, 40, 38]);
        self.legs(7, 8, hide, cream, [67, 48, 44]);

        self.part([-7, 21, -21], [7, 35, -11], hide);
        self.paint(Top, Forelock).eyes(Blaze, BovineProfile);
        self.part([-5, 21, -24], [5, 26, -21], [218, 151, 127])
            .paint(Front, BovineNose);
        self.pair([7, 30, -16], [12, 34, -13], hide);
        self.pair([7, 31, -17], [11, 33, -16], ear);
        self.part([-4, 20, -21], [4, 21, -16], cream);
        if self.young {
            self.pair([4, 35, -16], [6, 37, -13], cream);
        } else {
            self.pair([4, 35, -16], [7, 38, -13], [214, 185, 148]);
            self.pair([7, 37, -16], [9, 39, -13], cream);
            self.part([-4, 10, 4], [4, 12, 10], ear);
        }
        if shaggy {
            self.part([-8, 32, -22], [8, 36, -16], hide)
                .paint(Front, Shag);
            self.pair([7, 35, -16], [12, 37, -13], cream);
            self.pair([11, 37, -16], [13, 40, -13], cream);
        }
        if fungal {
            let brown = coat == 1;
            self.cap(4, 7, if self.young { 4 } else { 6 }, 39, brown);
            if !self.young {
                self.cap(-5, -4, 5, 37, brown);
            }
        }
    }

    fn cap(&mut self, x: i16, z: i16, radius: i16, top: i16, brown: bool) {
        self.part([x - 2, 31, z - 2], [x + 2, top - 3, z + 2], [237, 211, 142]);
        self.part(
            [x - radius, top - 3, z - radius],
            [x + radius, top - 1, z + radius],
            if brown { [123, 73, 46] } else { [190, 51, 30] },
        )
        .sides(Gills)
        .paint(Front, Gills)
        .paint(Back, Gills);
        let inner = radius - 1;
        self.part(
            [x - inner, top - 1, z - inner],
            [x + inner, top, z + inner],
            if brown { [185, 128, 81] } else { [233, 88, 38] },
        )
        .paint(Top, if brown { CapSpots } else { RussetCap });
    }

    // Thin tufts survive the shears on a dyed adult. White and lamb
    // skins stay clear. The same tufts follow the rainbow effect.
    fn stubble(&self, fleece: u8) -> Option<Tint> {
        if self.young {
            return None;
        }
        if fleece & 32 != 0 {
            return Some(Tint::Wool);
        }
        let dye = usize::from(fleece & 15);
        (dye != 0).then(|| Tint::Solid(crate::item_art::DYES[dye]))
    }

    fn sheep(&mut self, fleece: u8) {
        let face = if self.young {
            [196, 143, 108]
        } else {
            [147, 97, 76]
        };
        let wool = fleece & 16 == 0;
        let coat = if wool {
            crate::item_art::DYES[usize::from(fleece & 15)]
        } else {
            [196, 172, 149]
        };
        let rainbow = fleece & 32 != 0;
        let (coat, light) = if rainbow && wool {
            (Tint::Wool, Tint::WoolHighlight)
        } else {
            (
                Tint::Solid(coat),
                Tint::Solid(coat.map(|v| v.saturating_add(12))),
            )
        };
        if wool {
            self.part([-12, 14, -14], [12, 29, 14], coat)
                .sides(Curls)
                .paint(Back, Curls)
                .paint(Front, Curls);
            // Step in from all four sides to round the fleece. Several
            // individual locks hang below the edge of the blanket.
            self.part([-10, 29, -12], [10, 32, 12], light)
                .paint(Top, Curls);
            self.part([-10, 11, -11], [10, 14, 12], coat);
            self.part([-9, 17, 14], [9, 27, 16], coat)
                .paint(Back, Curls);
            self.part([-10, 16, -16], [10, 27, -14], coat)
                .paint(Front, Curls);
            self.pair([10, 12, 3], [12, 14, 9], coat);
            self.pair([10, 13, -11], [12, 14, -6], coat);
            self.part([-3, 17, 16], [3, 24, 20], light)
                .paint(Back, Locks);
        } else {
            self.part([-10, 14, -14], [10, 29, 14], coat)
                .sides(Clipped)
                .paint(Front, Clipped)
                .paint(Back, Clipped)
                .paint(Top, Clipped);
            self.part([-2, 18, 14], [2, 23, 17], light);
            if let Some(tuft) = self.stubble(fleece) {
                // Short patches of stubble leave the clipped hide exposed.
                self.pair([9, 22, -10], [11, 25, -5], tuft);
                self.pair([9, 19, 4], [11, 21, 9], tuft);
                self.part([-4, 28, 1], [5, 30, 6], tuft);
            }
        }
        self.legs(6, 8, coat, face, [66, 46, 43]);
        self.part([-7, 21, -20], [7, 34, -12], face)
            .eyes(EweFace, EweProfile);
        self.part([-4, 21, -24], [4, 26, -20], [235, 198, 159])
            .paint(Front, SheepNose);
        if self.young {
            self.pair([7, 27, -17], [11, 30, -15], face);
            self.pair([10, 25, -17], [12, 27, -15], face);
        } else {
            self.pair([7, 28, -17], [12, 31, -15], face);
            self.pair([8, 28, -18], [11, 30, -17], [216, 137, 105]);
        }
        if wool {
            self.part([-8, 32, -21], [8, 37, -11], coat);
            self.paint(Front, Locks).paint(Top, Curls);
            self.part([-5, 31, -22], [0, 34, -21], light);
            self.pair([7, 30, -20], [8, 32, -17], coat);
        } else {
            self.part([-4, 34, -18], [4, 35, -13], light);
        }
    }

    fn saddle(&mut self, ornate: bool) {
        // Both seats meet the rider's feet exactly one block above the ground.
        if !ornate {
            let leather = [144, 76, 43];
            self.part([-10, 28, -5], [10, 32, 12], leather);
            self.pair([10, 21, -5], [11, 30, 12], leather);
            self.pair([10, 15, 1], [11, 21, 6], [84, 50, 38]);
            self.pair([11, 17, 1], [12, 20, 6], [193, 173, 134]);
            return;
        }
        let leather = [168, 78, 37];
        let dark = [97, 49, 36];
        let rim = [216, 117, 55];
        self.part([-12, 29, -6], [12, 30, 8], dark);
        self.pair([10, 27, -6], [11, 29, 8], dark);
        self.part([-10, 30, -5], [10, 32, 7], leather)
            .paint(Top, Seat);
        self.part([-9, 32, -6], [9, 34, -4], rim);
        self.part([-10, 32, 6], [10, 34, 8], rim);
        self.part([11, 21, -6], [12, 29, 8], leather)
            .paint(PosX, Flap);
        self.part([-12, 21, -6], [-11, 29, 8], leather)
            .paint(NegX, Flap);
        self.pair([11, 15, -2], [12, 21, 2], dark);
        self.pair([12, 19, -1], [13, 22, 1], [250, 193, 74]);
        let iron = [177, 176, 154];
        self.pair([11, 14, -3], [12, 15, 3], iron);
        self.pair([11, 11, -3], [12, 14, -2], iron);
        self.pair([11, 11, 2], [12, 14, 3], iron);
        self.pair([11, 10, -3], [12, 11, 3], [208, 209, 187]);
    }

    fn wolf(&mut self, coat: u8, collar: Rgb) {
        let seated = coat & 32 != 0;
        let torso = self.vertices.len();
        let mantle = if self.young {
            [134, 127, 118]
        } else {
            [105, 111, 117]
        };
        let ash = [165, 165, 157];
        let cream = [235, 220, 190];
        let [mantle, ash, cream, coal] = wolf_fur(coat, [mantle, ash, cream, [56, 55, 62]]);
        if seated {
            self.part([-8, 9, -9], [8, 26, 4], mantle)
                .sides(wolf_pattern(coat, GuardHair))
                .paint(Back, GuardHair);
            self.part([-8, 3, 2], [8, 19, 12], mantle)
                .paint(Back, GuardHair);
            self.part([-6, 26, -6], [6, 28, 2], mantle)
                .paint(Top, Mantle);
        } else {
            self.part([-8, 15, -12], [8, 27, 14], mantle)
                .sides(wolf_pattern(coat, GuardHair))
                .paint(Back, GuardHair);
            self.part([-6, 27, -6], [6, 28, 11], mantle)
                .paint(Top, Mantle);
        }
        self.part([-9, 13, -15], [9, 26, -6], ash)
            .paint(Front, Ruff)
            .sides(Ruff);
        self.part([-6, 27, -10], [6, 30, -6], mantle);
        self.part([-5, 14, -16], [5, 20, -15], cream)
            .paint(Front, Ruff);
        if coat & 16 != 0 {
            self.part([-10, 12, -14], [10, 27, -11], collar);
            self.part([-2, 10, -15], [2, 14, -13], [245, 178, 54]);
        }
        self.joint(torso, 170);
        let legs = self.vertices.len();
        if seated {
            self.pair([2, 2, -12], [7, 17, -7], ash);
            self.pair([2, 0, -14], [7, 4, -7], cream);
            self.pair([4, 2, -1], [10, 15, 11], ash);
            self.pair([4, 0, -5], [10, 5, 8], cream);
            self.joint(legs, 170);
            let tail = self.vertices.len();
            self.part([-3, 3, 10], [3, 10, 18], mantle);
            self.part([-3, 1, 15], [3, 7, 24], cream);
            self.joint(tail, 181);
        } else {
            self.legs(4, 9, ash, cream, [192, 178, 155]);
            for v in &mut self.vertices[legs..] {
                v.tile += 172;
            }
            let tail = self.vertices.len();
            self.part([-3, 18, 14], [3, 25, 17], mantle);
            if self.young {
                self.part([-3, 23, 17], [3, 28, 20], cream);
            } else {
                self.part([-3, 13, 17], [3, 21, 21], ash);
                self.part([-2, 9, 17], [2, 13, 21], cream);
            }
            self.joint(tail, 171);
        }
        let head = self.vertices.len();
        self.part([-7, 21, -20], [7, 34, -10], ash)
            .paint(Top, Mantle)
            .eyes(if coat & 64 != 0 { Snarl } else { WolfFace }, WolfProfile);
        self.pair([7, 22, -18], [8, 26, -15], cream);
        self.pair([4, 34, -16], [6, 36, -15], [184, 125, 102]);
        self.part([-4, 21, -23], [4, 26, -20], cream)
            .paint(Front, WolfJaw);
        self.part([-2, 24, -24], [2, 26, -23], [39, 35, 41]);
        self.pair([3, 34, -15], [7, 37, -11], mantle);
        if self.young {
            self.pair([6, 33, -16], [8, 36, -13], coal);
        } else {
            self.pair([5, 37, -15], [7, 39, -12], coal);
        }
        self.joint(head, 169);
    }
}
