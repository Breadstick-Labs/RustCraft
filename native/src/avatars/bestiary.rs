//! Hinged creature models. Each design uses a local 24 by 32 by 24
//! grid, scaled once per mesh from its adult or juvenile envelope.
//! Keep the same hinge on every inset, trim and marking of a moving part.
mod alpine;
mod burrows;
mod deep;
pub(crate) use deep::AXOLOTLS;
mod forge;
mod graze;
mod halls;
mod high;
mod lantern_moth;
mod night;
mod plumage;
mod polar;

use super::rig::{Vertex, cuboid, joints};
use Creature::*;
use rustcraft_survival::life::{Creature, Point};

type Grid = [i16; 3];
type Dye = u32;

const COAL: Dye = 0x231f29;
const SHELL: Dye = 0xfff2d8;
const EARTH: Dye = 0x694331;
const COPPER: Dye = 0xcd663d;
const HONEY: Dye = 0xffbf45;
const REED: Dye = 0x479578;
const ROSE: Dye = 0xfb8c88;
const CYAN: Dye = 0x8beede;
const IRON: Dye = 0x9ca6af;
const RED: Dye = 0xc23941;
const WINE: Dye = 0x6a303b;
const NAVY: Dye = 0x223047;

fn shade(dye: Dye, value: i32) -> Dye {
    [16, 8, 0].into_iter().fold(0, |rgb, n| {
        let channel = ((dye >> n) & 255) as i32;
        rgb | (((channel + value).clamp(0, 255) as u32) << n)
    })
}

/// Coordinates are packed in the same word as the joint. X/Z are signed,
/// Y is above the sole. This avoids allocating another vertex stream.
#[derive(Clone, Copy)]
struct Joint(u8, Grid);
const BODY: Joint = Joint(joints::HINGE.id(0), [0; 3]);
fn head(pivot: Grid) -> Joint {
    Joint(joints::HINGE.id(1), pivot)
}
fn leg([x, y, z]: Grid) -> Joint {
    Joint(
        joints::HINGE.id(2) + u8::from((x < 0) == (z < 0)),
        [x, y, z],
    )
}
fn arm([x, y, z]: Grid) -> Joint {
    Joint(joints::HINGE.id(4) + u8::from(x < 0), [x, y, z])
}
// This vertex follows the same pivot as the right arm (100), but the
// enchantment sheen must not spill onto bare skin or sleeves.
fn blade(pivot: Grid) -> Joint {
    Joint(joints::BLADE.id(0), pivot)
}
fn wing([x, y, z]: Grid) -> Joint {
    Joint(joints::HINGE.id(6) + u8::from(x > 0), [x, y, z])
}
fn tail(pivot: Grid) -> Joint {
    Joint(joints::HINGE.id(8), pivot)
}

struct Model<'a> {
    vertices: &'a mut Vec<Vertex>,
    at: Point,
    unit: Point,
    kind: Creature,
    small: bool,

    skin: usize,
    bonded: bool,
    seated: bool,
    collar: Dye,
}

impl Model<'_> {
    fn part(&mut self, joint: Joint, at: Grid, size: Grid, dye: Dye) {
        debug_assert!(size.iter().all(|s| *s > 0));
        let scale = |grid: Grid| std::array::from_fn(|i| self.unit[i] * f32::from(grid[i]));
        let [x, y, z]: Point = scale(joint.1);
        let signed = |v: f32| (v * 32.).round().clamp(-128., 127.) as i8 as u8;
        // Reserve 111..119 for the armadillo. Keep the ordinary leg,
        // head and tail pivots for walking, before the limbs retract.
        let id = if self.kind == Armadillo {
            joint.0 + 15
        } else if matches!(self.kind, Cat | Ocelot) {
            // Separate the whiskers, paws and two-part tail from the fox rig.
            joint.0 + 86
        } else {
            joint.0
        };
        let tag = u32::from_le_bytes([id, signed(x), (y * 16.).round() as u8, signed(z)]);
        let [dyed, r, g, b] = dye.to_be_bytes();
        let color = [r, g, b].map(|v| f32::from(v) / 255.);

        let first = self.vertices.len();
        cuboid(
            self.vertices,
            self.at,
            0.,
            scale(at),
            scale(size).map(|v| v / 2.),
            color,
        );
        for vertex in &mut self.vertices[first..] {
            vertex.tile = tag;
            if dyed == 1 {
                vertex.pigment = super::rig::Pigment::Leather {
                    factor: 255,
                    lift: 0,
                };
            }
        }
    }

    /// Rotate a group around a point on the drawing grid, leaving the
    /// animation hinge fixed. Angles are in degrees in the rest pose.
    fn tilt(&mut self, first: usize, pivot: Grid, degrees: Grid) {
        let origin = glam::Vec3::from(self.at)
            + glam::Vec3::from(self.unit) * glam::Vec3::from(pivot.map(f32::from));
        let [pitch, yaw, roll] = degrees.map(|a| f32::from(a).to_radians());
        let turn = glam::Quat::from_euler(glam::EulerRot::XYZ, pitch, yaw, roll);
        for v in &mut self.vertices[first..] {
            v.pos = (origin + turn * (glam::Vec3::from(v.pos) - origin)).to_array();
        }
    }

    fn imported(&mut self, joint: Joint, parts: &'static [super::rig::imported::Imported]) {
        for part in parts {
            assert_eq!(
                (joint.0, joint.1),
                (part.key.joint, part.pivot),
                "{} attachment",
                part.name
            );
            let start = self.vertices.len();
            self.part(
                joint,
                part.key.center,
                part.key.extent.map(i16::from),
                0xffffff,
            );
            for v in &mut self.vertices[start..] {
                v.pos = part.place(v.pos, self.at, self.unit);
                v.imported = Some(part);
            }
        }
    }

    fn pair(&mut self, joint: Joint, [x, y, z]: Grid, size: Grid, dye: Dye) {
        for side in [-1, 1] {
            self.part(joint, [side * x, y, z], size, dye);
        }
    }

    fn eyes(&mut self, joint: Joint, p: Grid, iris: Dye) {
        let [x, y, z] = p;
        let start = self.vertices.len();
        self.pair(joint, p, [4, 3, 1], iris);
        self.pair(joint, [x + 1, y, z - 1], [2, 3, 1], COAL);
        if self.small {
            self.pair(joint, [x, y + 1, z - 2], [1, 1, 1], SHELL);
        }
        // Iris, pupil and glint are thin layers of the same moving eye.
        // Compress only the exposed layers. The inner half of the iris
        // still has to meet a head with odd depth on its half-cell boundary.
        let plane = self.at[2] + self.unit[2] * f32::from(z);
        for v in &mut self.vertices[start..] {
            if v.pos[2] < plane {
                v.pos[2] = plane + (v.pos[2] - plane) * 0.22;
            }
        }
    }

    fn paws(&mut self, [offset, height, span]: Grid, width: i16, coat: Dye, sole: Dye) {
        for x in [-offset, offset] {
            for z in [-span, span] {
                let j = leg([x, height, z]);
                self.part(j, [x, height / 2 + 1, z], [width, height - 1, width], coat);
                self.part(j, [x, 1, z - 1], [width, 2, width + 2], sole);
            }
        }
    }
}

pub(super) fn draw(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,
    code: u8,
    small: bool,

    collar: [u8; 3],
) {
    let mut m = rig(vertices, at, kind, code, small);
    let [r, g, b] = collar;
    m.collar = u32::from_be_bytes([0, r, g, b]);
    match kind {
        Cat | Ocelot | Fox => burrows::stalk(&mut m, code >> 5),
        Armadillo | Rabbit | Endermite => burrows::dig(&mut m),
        Panda => burrows::panda(&mut m),
        PolarBear => polar::bear(&mut m),
        Llama | TraderLlama | Camel | CamelHusk => graze::herd(&mut m),
        Goat => alpine::goat(&mut m),
        Donkey | Mule | ZombieHorse | SkeletonHorse => graze::steed(&mut m),
        Hoglin | Zoglin | Ravager => graze::charge(&mut m),
        Axolotl | Dolphin => deep::swim(&mut m),
        ElderGuardian | Guardian => deep::sentry(&mut m),
        Nautilus | ZombieNautilus => deep::spiral(&mut m),
        Allay | Vex => high::wisp(&mut m),
        Parrot => plumage::parrot(&mut m),
        Bat | Phantom => high::soar(&mut m),
        LanternMoth => lantern_moth::draw(&mut m),
        Wither => high::storm(&mut m),
        IronGolem => forge::watchman(&mut m),
        CopperGolem | Creaking | Warden => halls::sentinel(&mut m),
        Strider | SulfurCube => halls::mineral(&mut m),
        WanderingTrader | Witch | Vindicator | Pillager | Illusioner | Evoker => {
            night::cloak(&mut m)
        }
        Giant | Piglin | PiglinBrute => night::wander(&mut m),
        _ => unreachable!("specialized model"),
    }
}

fn rig(vertices: &mut Vec<Vertex>, at: Point, kind: Creature, code: u8, small: bool) -> Model<'_> {
    let [width, height, _] = kind.species().dimensions(small);
    Model {
        vertices,
        at,
        unit: [width / 24., height / 32., width / 24.],
        kind,
        small,

        skin: usize::from(code & 15),
        bonded: code & 16 != 0,
        seated: matches!(kind, Cat | Parrot) && code & 48 == 48,
        collar: RED,
    }
}

pub(super) fn trader_drink(vertices: &mut Vec<Vertex>, at: Point, milk: bool) {
    let mut m = rig(vertices, at, WanderingTrader, 0, false);
    night::drink(&mut m, milk);
}

pub(super) fn tack(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,

    layer: super::creatures::Harness,
) {
    let mut model = rig(vertices, at, kind, 0, false);
    if kind.nautilus() {
        deep::tack(&mut model, layer);
    } else {
        graze::tack(&mut model, layer);
    }
}
