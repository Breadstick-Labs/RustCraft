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
    Wool(u8),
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
            Self::Wool(lift) => [-1., f32::from(lift) / 255., 0.],
        }
    }
}

// White flecks in a shorn coat show the artist's original paint.
pub(super) fn wool_rgb(fleece: u8) -> Rgb {
    match fleece & 15 {
        0 if fleece & 16 != 0 => [255; 3],
        0 => [248; 3],
        dye => crate::item_art::DYES[usize::from(dye)],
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
    coat: u8,
    young: bool,

    collar: Rgb,
) {
    let mut animal = Animal {
        vertices,
        at,
        young,
    };

    match kind {
        Creature::Chicken => animal.classic_chicken(coat),
        Creature::Cow | Creature::Mooshroom => {
            animal.classic_cow(kind == Creature::Mooshroom, coat)
        }
        Creature::Sheep => animal.classic_sheep(coat),
        Creature::Pig => animal.classic_pig(coat),
        Creature::Wolf => animal.classic_wolf(coat, collar),
        _ => unreachable!("not a farm animal: {kind:?}"),
    }
}

pub(super) fn saddled_pig(vertices: &mut Vec<Vertex>, at: Point, coat: u8) {
    let mut animal = Animal {
        vertices,
        at,
        young: false,
    };

    animal.classic_pig(coat);

    let saddle = animal.vertices.len();
    animal.saddle();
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
                v.pigment = super::rig::Pigment::Leather { factor, lift };
            }
        }
        self
    }

    fn paint(&mut self, face: Face, coat: Coat) -> &mut Self {
        paint::coat(self.vertices, face, coat as u8);
        self
    }

    fn sides(&mut self, coat: Coat) -> &mut Self {
        self.paint(PosX, coat).paint(NegX, coat)
    }

    fn pair(&mut self, [a, b, c]: Grid, [x, y, z]: Grid, color: impl Into<Tint> + Copy) {
        self.part([a, b, c], [x, y, z], color);
        self.part([-x, b, c], [-a, y, z], color);
    }

    fn wool_tint(&self, fleece: u8) -> Tint {
        let clipped = fleece & 16 != 0;
        if self.young && clipped {
            return Tint::Solid([255; 3]);
        }
        // The last few fibers take less color than a full coat.
        let lift = if clipped { 48 } else { 0 };
        if fleece & 32 != 0 {
            Tint::Wool(lift)
        } else {
            Tint::Solid(wool_rgb(fleece).map(|v| v.saturating_add(lift)))
        }
    }

    fn saddle(&mut self) {
        // Both seats meet the rider's feet exactly one block above the ground.

        let leather = [144, 76, 43];
        // Thin skirt over the flanks, raised seat and a continuous girth.
        self.part([-10, 28, -5], [10, 30, 12], leather);
        self.part([-7, 30, -3], [7, 32, 11], [104, 53, 39]);
        self.pair([10, 22, -5], [11, 30, 12], leather);
        self.pair([10, 11, 2], [11, 22, 6], [84, 50, 38]);
        self.part([-10, 11, 2], [10, 12, 6], [84, 50, 38]);
        self.pair([11, 17, 1], [12, 21, 7], [193, 151, 82]);
    }
}
