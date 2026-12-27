//! Original swimmer meshes. One block is 32 units. The body faces -Z.
//! Joints 40–43 identify the body, flexible tail and two pectoral fins.
use super::rig::{Vertex, cuboid};
use glam::{Quat, Vec3};
use rustcraft_survival::{
    fish::{Fish, Pattern, Puff, Tropical},
    life::Point,
};

type Ink = u32;
const EYE: Ink = 0x100f19;
const PEARL: Ink = 0xf8f1ce;
use super::reef::INKS;

// Keep the authoring palette in RGB. A reef pigment carries the
// swatch (base/accent) and gain separately to the final vertex.
const REEF_BASE: u32 = 64 << 24;
const REEF_ACCENT: u32 = 192 << 24;
fn shade(c: Ink, level: f32) -> Ink {
    let [slot, r, g, b] = c.to_be_bytes();
    let [red, green, blue] = [r, g, b].map(|v| (f32::from(v) * level) as u8);
    let gain = if slot == 0 {
        0
    } else {
        (slot & 128) | ((level * 64.).round() as u8).min(127)
    };
    u32::from_be_bytes([gain, red, green, blue])
}

pub(super) fn draw(vertices: &mut Vec<Vertex>, at: Point, fish: Fish, ornate: bool) {
    let start = vertices.len();
    let mut model = Model {
        vertices,
        ornate,
        hinge: 0.,
    };
    let mut scale = 1.;
    match fish {
        Fish::Cod => model.cod(),
        Fish::Salmon(size) => {
            model.salmon();
            scale = size.scale();
        }
        Fish::Pufferfish(puff) => model.puffer(puff),
        Fish::Tropical(t) => model.reef(t),
    }
    // The upper bits of the tail joint hold its species and size
    // specific pivot, in 1/1024 block units.
    let hinge = (model.hinge * scale * 32.).round() as u32;
    for v in &mut vertices[start..] {
        if v.tile == 41 {
            v.tile |= hinge << 8;
        }
        v.pos = (Vec3::from(at) + Vec3::from(v.pos) * (scale / 32.)).into();
    }
}

struct Model<'a> {
    vertices: &'a mut Vec<Vertex>,
    ornate: bool,
    hinge: f32,
}

impl Model<'_> {
    fn piece(&mut self, center: Point, size: Point, ink: Ink, joint: u32) {
        let [swatch, r, g, b] = ink.to_be_bytes();
        let start = self.vertices.len();
        cuboid(
            self.vertices,
            [0.; 3],
            0.,
            center,
            size.map(|n| n * 0.5),
            [r, g, b].map(|n| f32::from(n) / 255.),
        );
        for v in &mut self.vertices[start..] {
            v.tile = joint;
            if swatch != 0 {
                v.pigment = super::rig::Pigment::Reef {
                    accent: swatch >= 128,
                    factor: (swatch & 127) * 2,
                };
            }
        }
    }

    fn body(&mut self, center: Point, size: Point, ink: Ink) {
        self.piece(center, size, ink, 40);
    }

    fn both(&mut self, [x, y, z]: Point, size: Point, ink: Ink) {
        for side in [-1., 1.] {
            self.body([side * x, y, z], size, ink);
        }
    }

    fn eyes(&mut self, [x, y, z]: Point, unit: f32) {
        let rim = if self.ornate { 1.4 } else { 1.2 };
        self.both([x, y, z], [0.23, unit * rim, unit * rim], PEARL);
        self.both([x + 0.1, y, z], [0.25, unit, unit], EYE);
        if self.ornate {
            self.both(
                [x + 0.22, y + unit * 0.24, z - unit * 0.22],
                [0.1, unit * 0.25, unit * 0.25],
                0xfffbe7,
            );
        }
    }

    fn fins(&mut self, [x, y, z]: Point, length: f32, ink: Ink) {
        for side in [-1., 1.] {
            let start = self.vertices.len();
            let root = Vec3::new(x * side, y, z);
            self.piece(
                [side * (x + length * 0.5), y, z],
                [length, 0.72, length * 0.65],
                ink,
                if side < 0. { 42 } else { 43 },
            );
            let tilt = Quat::from_rotation_y(-side * 0.5) * Quat::from_rotation_z(-0.44 * side);
            for v in &mut self.vertices[start..] {
                v.pos = (root + tilt * (Vec3::from(v.pos) - root)).into();
            }
        }
    }

    fn fork(&mut self, y: f32, hinge: f32, len: f32, h: f32, ink: Ink) {
        self.hinge = hinge;
        self.piece(
            [0., y, hinge + len * 0.25],
            [0.85, h * 0.67, len * 0.53],
            ink,
            41,
        );
        for side in [-1., 1.] {
            self.piece(
                [0., y + side * h * 0.317, hinge + len * 0.75],
                [0.69, h * 0.36, len * 0.5],
                shade(ink, 1.08),
                41,
            );
            if self.ornate {
                self.piece(
                    [0., y + side * h * 0.42, hinge + len * 0.89],
                    [0.72, h * 0.14, len * 0.22],
                    shade(ink, 1.24),
                    41,
                );
            }
        }
    }

    fn cod(&mut self) {
        self.body([0., 4.7, -1.], [5., 7.4, 16.], 0xbc9a72);
        self.body([0., 4.3, -10.], [4.6, 6.5, 3.], 0xb59470);
        self.body([0., 2., -1.], [5.16, 2.2, 15.7], 0xf0d7ab);
        self.body([0., 2.5, -11.], [4.7, 1.75, 2.8], 0xe6cca7);
        self.both([2.52, 6., -0.75], [0.2, 1.4, 15.3], 0x77604d);
        self.body([0., 8.3, 0.3], [0.72, 2.6, 7.], 0xa18359);
        self.body([0., 4.6, 8.], [3., 4.2, 2.2], 0x94805c);
        self.fork(4.6, 9., 6., 9., 0x9d8867);
        self.eyes([2.32, 5., -10.2], 1.65);
        self.fins([2.35, 3.7, -5.], 4., 0xc7a375);
        self.body([0., 1.5, -11.8], [0.72, 2.8, 0.64], 0xf5dea9);
        self.both([2.58, 4.4, -6.2], [0.25, 3., 0.72], 0x87674c);
        if self.ornate {
            for (y, z) in [(7.1, -4.), (4.7, -1.5), (5.4, 2.), (7.15, 3.7)] {
                self.both([2.61, y, z], [0.25, 0.8, 0.9], 0x805c45);
            }
        }
    }

    fn salmon(&mut self) {
        self.body([0., 6.2, -1.5], [6., 10., 24.], 0xb53840);
        self.body([0., 6., -16.], [5.8, 8.6, 6.], 0x557357);
        self.body([0., 2.3, -4.2], [6.12, 2.6, 29.5], 0xedd7ba);
        self.body([0., 6.2, 12.3], [4., 6.8, 4.3], 0x9c393b);
        self.body([0., 10.55, -1.5], [6.1, 1.45, 23.92], 0x87393a);
        self.body([0., 12.6, -1.3], [0.78, 3.2, 8.], 0x764937);
        self.body([0., 11.8, 9.5], [0.83, 2.1, 2.5], 0x8b4935);
        self.fork(6.2, 14., 8., 12., 0x855135);
        self.fins([2.7, 4.3, -10.5], 5.2, 0xb27c53);
        self.eyes([2.95, 6.7, -17.4], 1.9);
        self.both([3., 6.35, -13.5], [0.32, 6.1, 1.36], 0x99783a);
        for i in 0..6 {
            let z = i as f32 * 3.6 - 9.4;
            if self.ornate {
                self.both([3.04, 8.5 - (i % 2) as f32, z], [0.18, 1.6, 2.8], 0xdb5050);
            }
            self.both([3.1, 9.6, z + 0.69], [0.22, 0.92, 0.85], 0x623d3a);
        }
        if self.ornate {
            self.body([0., 5.3, -19.], [5.3, 0.53, 0.33], 0x49342e);
        }
    }

    fn puffer(&mut self, puff: Puff) {
        let body = match puff {
            Puff::Calm => 7.,
            Puff::Warning => 11.,
            Puff::Full => 16.,
        };
        let r = body * 0.5;
        let y = puff.width() * 16.;
        self.body([0., y, 0.], [body; 3], 0xefa324);
        self.body(
            [0., y - r * 0.63, 0.],
            [body + 0.12, r * 0.81, body + 0.12],
            0xffdf97,
        );
        self.body(
            [0., y + r * 0.82, 0.],
            [body + 0.08, r * 0.4, body + 0.08],
            0xffc126,
        );
        self.fins([r - 0.18, y + 0.7, 0.], 3.45, 0x60b8c8);
        if puff != Puff::Full {
            self.fork(y, r - 0.2, 3.1, body * 0.69, 0xc8812e);
        }
        let eye = if puff == Puff::Calm { 2.45 } else { 3.1 };
        self.both([r * 0.62, y + r * 0.15, -r], [eye, eye, 0.46], PEARL);
        self.both(
            [r * 0.62, y + r * 0.15, -r - 0.24],
            [eye * 0.67, eye * 0.76, 0.3],
            EYE,
        );
        self.body([0., y - r * 0.33, -r - 0.36], [2.75, 1.85, 1.3], 0x87532d);
        self.body([0., y - r * 0.33, -r - 1.], [1.75, 0.79, 0.21], 0x412a22);
        if self.ornate {
            // Face and cheek accents remain visible when the spines lie flat.
            self.both(
                [r * 0.62 - eye * 0.13, y + r * 0.15 + eye * 0.15, -r - 0.41],
                [eye * 0.21, eye * 0.21, 0.12],
                0xfffbe7,
            );
            self.both(
                [r, y + r * 0.26, -r * 0.64],
                [0.24, r * 0.42, r * 0.43],
                0xd27b26,
            );
            self.body([0., y + r * 0.72, -r], [r * 0.68, r * 0.18, 0.23], 0xffce56);
        }
        if puff == Puff::Calm {
            return;
        }
        let spine = if puff == Puff::Full { 3. } else { 1.9 };
        for z in [-0.74, 0., 0.74] {
            for x in [-0.68, 0.68] {
                self.body(
                    [r * x, y + r + spine * 0.45, r * z],
                    [1.5, spine, 1.7],
                    0xbc802e,
                );
                self.body(
                    [r * x, y - r - spine * 0.45, r * z],
                    [1.4, spine, 1.6],
                    0xfde8be,
                );
            }
        }
        for h in [-0.56, 0.55] {
            self.both(
                [r + spine * 0.41, y + h * r, r * 0.59],
                [spine, 1.54, 1.49],
                0xc98430,
            );
        }
        if self.ornate {
            for z in [-0.57, 0., 0.57] {
                self.both([r, y + r * 0.72, z * r], [0.32, 1.45, 1.73], 0x905327);
            }
        }
    }

    fn reef(&mut self, t: Tropical) {
        let large = t.pattern.large();
        let base = INKS[usize::from(t.base())] | REEF_BASE;
        let detail = INKS[usize::from(t.detail())] | REEF_ACCENT;
        let half = if large { 5. } else { 3. };
        let y = 6.3;
        self.body([0., y, 0.], [4., 2. * half, 12.], base);
        self.body(
            [0., y + half + 1.1, 0.5],
            [0.8, 2.3, 7.],
            shade(detail, 0.85),
        );
        self.body(
            [0., y - half - 0.7, 1.],
            [0.72, 1.6, 5.],
            shade(detail, 0.79),
        );
        self.fork(y, 5.9, 5.5, half * 2.18, detail);
        self.fins([1.84, y - 0.73, -1.97], 3.4, detail);
        let mut patch = |along: f32, up: f32, len: f32, height: f32| {
            self.both([2., y + up, along], [0.21, height, len], detail);
            // Join the two sides over the ridge for full-height stripes.
            for sign in [-1., 1.] {
                if sign * up + height * 0.5 >= half - 0.01 {
                    self.body(
                        [0., y + sign * (half + 0.03), along],
                        [4.16, 0.1, len],
                        detail,
                    );
                }
            }
        };
        use Pattern::*;
        match t.pattern {
            Kob => {
                for z in [-2.6, 3.] {
                    patch(z, 0., 1.9, 6.);
                }
            }
            Sunstreak => patch(0., -1.8, 12., 2.4),
            Snooper => {
                patch(2.7, 1.35, 6.6, 3.3);
                patch(4.6, -1.65, 2.8, 2.7);
            }
            Dasher => {
                for z in [-1.5, 3.2] {
                    patch(z, 1., 2., 4.);
                    patch(z + 1., -2., 1.85, 2.);
                }
            }
            Brinely => {
                patch(0., 1.9, 12., 2.2);
                patch(-1.5, 0.1, 2., 1.6);
            }
            Spotty => {
                patch(-1., 0.3, 2.25, 2.6);
                patch(3., -1.45, 2., 3.1);
                patch(5., 2., 2., 2.);
            }
            Flopper => {
                patch(3., 0., 6., 2.3);
                patch(0., -3.3, 12., 3.4);
            }
            Stripey => {
                for z in [-2.9, 0.8, 4.4] {
                    patch(z, 0., 1.75, 10.);
                }
            }
            Glitter => {
                patch(1.5, 0., 9., 2.);
                patch(4.4, 3., 3.2, 4.);
                patch(-1.4, -3., 2., 4.);
            }
            Blockfish => {
                patch(0., -3., 12., 4.);
                patch(2., 0.45, 8., 2.9);
                patch(5., 3.4, 2., 3.2);
            }
            Betty => {
                patch(-0.1, 0., 11.8, 2.);
                patch(3., 3., 1.95, 4.);
                patch(-1., -3., 1.95, 4.);
            }
            Clayfish => {
                patch(-2., 0., 2., 10.);
                patch(4., 0., 2., 10.);
                patch(1., 1.5, 4., 2.);
            }
        }
        self.eyes([2.15, y + 0.8, -4.5], 1.98);
        if self.ornate {
            self.body(
                [0., y - half + 0.49, 0.],
                [4.34, 0.9, 11.9],
                shade(base, 1.3),
            );
            self.body([0., y - 1., -6.1], [2.4, 0.53, 0.38], shade(base, 0.46));
        }
    }
}
