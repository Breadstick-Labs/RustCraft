//! Domestic animals, facing -Z. Parts use opposite corners on a 32-unit
//! block grid. The same local mesh feeds the game, Studio and scripted shots.
mod coats;
#[cfg(test)]
mod tests;

use super::{
    Vertex, cuboid,
    paint::{
        self,
        Face::{self, *},
    },
};
pub(in crate::avatars) use coats::COATS;
use coats::Coat::{self, *};
use rustcraft_survival::life::{Creature, Point};

type Rgb = [u8; 3];
type Grid = [i16; 3];

struct Animal<'a> {
    vertices: &'a mut Vec<Vertex>,
    at: Point,
    young: bool,
    ornate: bool,
}

pub(super) fn draw(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,
    fleece: u8,
    young: bool,
    ornate: bool,
) {
    let mut animal = Animal {
        vertices,
        at,
        young,
        ornate,
    };
    match kind {
        Creature::Chicken => animal.chicken(),
        Creature::Cow | Creature::Mooshroom => animal.cow(kind == Creature::Mooshroom),
        Creature::Sheep => animal.sheep(fleece),
        Creature::Pig => animal.pig(),
        Creature::Wolf => animal.wolf(),
        _ => unreachable!("not a farm animal: {kind:?}"),
    }
}

pub(super) fn saddled_pig(vertices: &mut Vec<Vertex>, at: Point, ornate: bool) {
    let mut animal = Animal {
        vertices,
        at,
        young: false,
        ornate,
    };
    animal.pig();
    animal.saddle();
}

impl Animal<'_> {
    fn part(&mut self, lo: Grid, hi: Grid, color: Rgb) -> &mut Self {
        debug_assert!((0..3).all(|i| hi[i] > lo[i]));
        cuboid(
            self.vertices,
            self.at,
            0.,
            std::array::from_fn(|i| f32::from(lo[i] + hi[i]) / 64.),
            std::array::from_fn(|i| f32::from(hi[i] - lo[i]) / 64.),
            color.map(|channel| f32::from(channel) / 255.),
        );
        self
    }

    fn paint(&mut self, face: Face, coat: Coat) -> &mut Self {
        paint::coat(self.vertices, face, coat as usize);
        self
    }

    fn sides(&mut self, coat: Coat) -> &mut Self {
        self.paint(PosX, coat).paint(NegX, coat)
    }

    fn design(&mut self, face: Face, detailed: Coat, plain: Coat) -> &mut Self {
        self.paint(face, if self.ornate { detailed } else { plain })
    }

    fn eyes(&mut self, front: Coat, temple: Coat) {
        if !self.ornate {
            self.paint(Front, Eyes);
            return;
        }
        // The larger Storybook eye wraps onto the side of the head.
        self.paint(Front, front).paint(PosX, temple);
        paint::coat_flipped(self.vertices, NegX, temple as usize);
    }

    fn pair(&mut self, [a, b, c]: Grid, [x, y, z]: Grid, color: Rgb) {
        self.part([a, b, c], [x, y, z], color);
        self.part([-x, b, c], [-a, y, z], color);
    }

    // Tag entire limbs. The upper leg stays embedded in the body at the
    // shader's hip (0.47, ±0.32), and the toes swing with the ankle.
    fn legs(&mut self, spread: i16, knee: i16, coat: Rgb, ankle: Rgb, foot: Rgb, plain: Rgb) {
        let paws = spread < 6;
        for x in [-spread, spread] {
            for z in [-10, 10] {
                let start = self.vertices.len();
                if self.ornate {
                    self.part([x - 3, knee, z - 3], [x + 3, 17, z + 3], coat);
                    self.part([x - 2, 3, z - 2], [x + 2, knee, z + 2], ankle);
                    self.part([x - 3, 0, z - 3], [x + 3, 3, z + 2], foot);
                } else {
                    let width = if paws { 2 } else { 3 };
                    self.part([x - width, 0, z - 3], [x + width, 17, z + 3], plain);
                }
                for vertex in &mut self.vertices[start..] {
                    vertex.tile = u32::from(x * z > 0);
                }
                if !self.ornate && !paws {
                    // A single dark row on each side of the same leg.
                    self.sides(Hoof)
                        .paint(Front, Hoof)
                        .paint(Back, Hoof)
                        .paint(Bottom, Sole);
                }
            }
        }
    }

    fn chicken(&mut self) {
        let down = match (self.young, self.ornate) {
            (true, _) => [255, 218, 114],
            (false, true) => [247, 227, 189],
            (false, false) => [236, 228, 202],
        };
        let gold = [241, 155, 55];
        if self.ornate {
            self.hen_plumage(down);
        } else {
            let wing = if self.young {
                [243, 193, 82]
            } else {
                [219, 209, 181]
            };
            self.part([-6, 6, -8], [6, 16, 8], down);
            self.part([-8, 8, -5], [8, 15, 7], wing);
            if !self.young {
                self.part([-1, 23, -8], [1, 26, -3], [196, 62, 45]);
            }
        }
        if !self.young {
            self.part([-2, 12, -11], [2, 15, -9], [183, 55, 46]);
        }
        self.part([-5, 14, -10], [5, 23, -1], down)
            .eyes(HenFace, HenProfile);
        if self.ornate {
            self.part([-3, 16, -13], [3, 18, -10], [255, 189, 61])
                .paint(Front, Bill);
            self.part([-2, 15, -12], [2, 16, -10], [213, 111, 37]);
        } else {
            self.part([-3, 15, -13], [3, 18, -10], gold);
        }
        for x in [-3, 3] {
            let start = self.vertices.len();
            let leg = if self.ornate { [219, 132, 48] } else { gold };
            self.part([x - 1, 1, -1], [x + 1, 7, 1], leg);
            if self.ornate {
                self.part([x - 1, 0, -3], [x + 1, 1, 2], gold);
                self.part([x + 1, 0, -2], [x + 2, 1, 0], gold);
                self.part([x - 2, 0, -2], [x - 1, 1, 0], gold);
            } else {
                self.part([x - 2, 0, -2], [x + 2, 1, 1], gold);
            }
            for vertex in &mut self.vertices[start..] {
                vertex.tile = 12 + u32::from(x > 0);
            }
        }
    }

    fn hen_plumage(&mut self, down: Rgb) {
        self.part([-6, 8, -7], [6, 16, 8], down)
            .paint(Front, Hackles)
            .paint(Back, Hackles);
        self.part([-5, 6, -6], [5, 8, 6], [227, 184, 120]);
        self.part([-4, 9, -8], [4, 14, -7], down)
            .paint(Front, Hackles);
        if self.young {
            self.pair([6, 9, -4], [7, 15, 5], [240, 177, 62]);
            self.part([-3, 11, 8], [3, 15, 10], [255, 234, 154]);
            self.part([-2, 23, -7], [1, 25, -3], [254, 189, 61]);
        } else {
            // Folded copper primaries and a double fan of teal tail feathers.
            let wing = [193, 110, 60];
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

    fn cow(&mut self, fungal: bool) {
        let hide = match (fungal, self.young, self.ornate) {
            (true, false, true) => [177, 67, 42],
            (true, false, false) => [183, 49, 36],
            (true, true, _) => [215, 107, 55],
            (false, false, true) => [111, 67, 49],
            (false, false, false) => [119, 80, 58],
            (false, true, _) => [170, 115, 80],
        };
        let cream = [242, 221, 183];
        let ear = [245, 165, 134];
        if self.ornate {
            let flank = if fungal { BracketHide } else { Piebald };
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
        } else {
            self.part([-11, 13, -15], [11, 31, 15], hide)
                .sides(Saddleback);
        }
        self.legs(7, 8, hide, cream, [67, 48, 44], [90, 66, 50]);

        self.part([-7, 21, -21], [7, 35, -11], hide);
        if self.ornate {
            self.paint(Top, Forelock);
        }
        self.eyes(Blaze, BovineProfile);
        if self.ornate {
            self.part([-5, 21, -24], [5, 26, -21], [218, 151, 127])
                .paint(Front, BovineNose);
            self.pair([7, 30, -16], [12, 34, -13], hide);
            self.pair([7, 31, -17], [11, 33, -16], ear);
            self.part([-4, 20, -21], [4, 21, -16], cream);
        } else {
            self.part([-6, 21, -24], [6, 26, -21], [202, 161, 150])
                .paint(Front, Muzzle)
                .paint(Bottom, Chin);
            self.pair([7, 30, -17], [10, 33, -14], hide);
        }
        if self.young {
            self.pair([4, 35, -16], [6, 37, -13], cream);
        } else if self.ornate {
            self.pair([4, 35, -16], [7, 38, -13], [214, 185, 148]);
            self.pair([7, 37, -16], [9, 39, -13], cream);
            self.part([-4, 10, 4], [4, 12, 10], ear);
        } else {
            self.pair([4, 35, -16], [7, 39, -13], cream);
        }
        if fungal {
            self.cap(4, 7, if self.young { 4 } else { 6 }, 39);
            if self.ornate && !self.young {
                self.cap(-5, -4, 5, 37);
            }
        }
    }

    fn cap(&mut self, x: i16, z: i16, radius: i16, top: i16) {
        self.part([x - 2, 31, z - 2], [x + 2, top - 3, z + 2], [237, 211, 142]);
        if !self.ornate {
            self.part(
                [x - radius, top - 3, z - radius],
                [x + radius, top, z + radius],
                [183, 66, 43],
            )
            .paint(Top, CapSpots);
            return;
        }
        self.part(
            [x - radius, top - 3, z - radius],
            [x + radius, top - 1, z + radius],
            [190, 51, 30],
        )
        .sides(Gills)
        .paint(Front, Gills)
        .paint(Back, Gills);
        let inner = radius - 1;
        self.part(
            [x - inner, top - 1, z - inner],
            [x + inner, top, z + inner],
            [233, 88, 38],
        )
        .paint(Top, RussetCap);
    }

    fn sheep(&mut self, fleece: u8) {
        let face = match (self.young, self.ornate) {
            (true, _) => [196, 143, 108],
            (false, true) => [147, 97, 76],
            (false, false) => [165, 127, 98],
        };
        let wool = fleece & 16 == 0;
        let coat = if wool {
            crate::item_art::DYES[usize::from(fleece & 15)]
        } else {
            [196, 172, 149]
        };
        let light = coat.map(|v| v.saturating_add(12));
        if !self.ornate {
            if wool {
                self.part([-12, 12, -15], [12, 31, 15], coat);
            } else {
                self.part([-10, 14, -14], [10, 29, 14], coat);
            }
        } else if wool {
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
        }
        self.legs(6, 8, coat, face, [66, 46, 43], [106, 81, 61]);
        self.part([-7, 21, -20], [7, 34, -12], face)
            .eyes(EweFace, EweProfile);
        self.part([-4, 21, -24], [4, 26, -20], [235, 198, 159])
            .design(Front, SheepNose, SoftNose);
        if !self.ornate {
            self.pair([7, 28, -18], [10, 31, -15], face);
        } else if self.young {
            self.pair([7, 27, -17], [11, 30, -15], face);
            self.pair([10, 25, -17], [12, 27, -15], face);
        } else {
            self.pair([7, 28, -17], [12, 31, -15], face);
            self.pair([8, 28, -18], [11, 30, -17], [216, 137, 105]);
        }
        if wool {
            self.part([-8, 32, -21], [8, 37, -11], coat);
            if self.ornate {
                self.paint(Front, Locks).paint(Top, Curls);
                self.part([-5, 31, -22], [0, 34, -21], light);
                self.pair([7, 30, -20], [8, 32, -17], coat);
            }
        } else if self.ornate {
            self.part([-4, 34, -18], [4, 35, -13], light);
        }
    }

    fn pig(&mut self) {
        let skin = match (self.young, self.ornate) {
            (true, true) => [243, 165, 119],
            (true, false) => [247, 177, 161],
            (false, true) => [235, 151, 135],
            (false, false) => [235, 149, 142],
        };
        let back = if self.young { PigletSpine } else { Freckles };
        if self.ornate {
            let flank = if self.young { Piglet } else { Freckles };
            self.part([-11, 10, -14], [11, 27, 14], skin)
                .sides(flank)
                .paint(Back, Freckles)
                .paint(Front, Jowls);
            self.part([-10, 27, -12], [10, 29, 12], skin)
                .paint(Top, back);
            self.part([-9, 8, -10], [9, 10, 10], [245, 181, 149]);
        } else {
            self.part([-11, 11, -15], [11, 29, 15], skin);
        }
        self.legs(7, 6, skin, [211, 124, 111], [106, 65, 58], skin);
        self.part([-8, 19, -20], [8, 32, -10], skin)
            .eyes(PigFace, PigProfile);
        self.part([-5, 21, -24], [5, 25, -20], [216, 109, 104])
            .design(Front, PigNose, Nostrils);
        if !self.ornate {
            self.pair([5, 32, -17], [8, 34, -14], skin);
            self.part([-1, 20, 15], [2, 23, 18], [216, 123, 118]);
            return;
        }
        self.pair([4, 32, -17], [8, 35, -12], skin);
        self.pair([5, 32, -18], [8, 34, -17], [204, 99, 92]);
        self.part([-4, 20, -21], [4, 21, -20], [174, 82, 76]);
        self.pair([8, 30, -18], [10, 34, -15], [177, 78, 82]);
        // Curled tail, open below the tip.
        self.part([-2, 18, 14], [0, 23, 18], [173, 83, 84]);
        self.part([-2, 23, 16], [4, 25, 18], [255, 192, 152]);
        self.part([2, 20, 16], [4, 23, 18], [225, 118, 101]);
    }

    fn saddle(&mut self) {
        // Both seats meet the rider's feet exactly one block above the ground.
        if !self.ornate {
            self.part([-10, 29, -6], [10, 32, 8], [117, 65, 39]);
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

    fn wolf(&mut self) {
        let mantle = if self.young {
            [134, 127, 118]
        } else {
            [105, 111, 117]
        };
        let ash = if self.young && !self.ornate {
            [188, 180, 165]
        } else {
            [165, 165, 157]
        };
        let cream = [235, 220, 190];
        let coal = [56, 55, 62];
        if self.ornate {
            self.part([-8, 15, -12], [8, 27, 14], mantle)
                .sides(GuardHair)
                .paint(Back, GuardHair);
            self.part([-6, 27, -6], [6, 28, 11], mantle)
                .paint(Top, Mantle);
            self.part([-9, 13, -15], [9, 26, -6], ash)
                .paint(Front, Ruff)
                .sides(Ruff);
            self.part([-6, 27, -10], [6, 30, -6], mantle);
            self.part([-5, 14, -16], [5, 20, -15], cream)
                .paint(Front, Ruff);
        } else {
            self.part([-8, 14, -14], [8, 27, 14], ash);
        }
        self.legs(4, 9, ash, cream, [192, 178, 155], [130, 123, 112]);
        if !self.ornate {
            self.part([-2, 12, 14], [2, 23, 18], ash);
            self.part([-7, 21, -20], [7, 34, -10], ash)
                .paint(Front, Eyes);
            self.part([-4, 21, -24], [4, 26, -20], [217, 209, 190])
                .paint(Front, Nose);
            self.pair([3, 34, -16], [7, 38, -12], coal);
            return;
        }
        self.part([-3, 18, 14], [3, 25, 17], mantle);
        if self.young {
            self.part([-3, 23, 17], [3, 28, 20], cream);
        } else {
            self.part([-3, 13, 17], [3, 21, 21], ash);
            self.part([-2, 9, 17], [2, 13, 21], cream);
        }
        self.part([-7, 21, -20], [7, 34, -10], ash)
            .paint(Top, Mantle)
            .eyes(WolfFace, WolfProfile);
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
    }
}
