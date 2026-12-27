//! Horses face -Z on a 32-unit block grid. Tack is separate from the
//! animal so changing a saddle or dye never duplicates all 35 coats.
use super::rig::{Vertex, cuboid};
use glam::{Quat, Vec3};
use rustcraft_survival::life::{
    Point,
    horses::{Armor, Coat, Color, Marking},
};

mod tack;
pub(super) use tack::{colors, equipment};
#[cfg(test)]
mod tests;

type Rgb = u32;
const POLL: Point = [0., 46., -21.];
const NOD: f32 = -0.4;
const HOOF: Rgb = 0x362d32;
const WHITE: Rgb = 0xfffbee;
const DOT: Rgb = 0x180f18;

struct Palette {
    hair: Rgb,
    body: Rgb,
    muzzle: Rgb,
    leg: Rgb,
}

impl Palette {
    fn for_color(color: Color) -> Self {
        let (body, hair, muzzle, leg) = match color {
            Color::White => (0xd5dce4, 0x98a3b6, 0x726f76, 0xb7becb),
            Color::Creamy => (0xcb9758, 0x492f2c, 0x56433b, 0x784b36),
            Color::Chestnut => (0xc3673b, 0xffd28a, 0x624039, 0x96462b),
            Color::Brown => (0x874328, 0x351d1d, 0x49332e, 0x603625),
            Color::Black => (0x363444, 0x191823, 0x514b50, 0x272737),
            Color::Gray => (0x717987, 0x343644, 0x4f515a, 0x494f5d),
            Color::DarkBrown => (0x624035, 0x2e1e23, 0x53413c, 0x432b27),
        };
        Self {
            hair,
            body,
            muzzle,
            leg,
        }
    }
}

struct Horse<'a> {
    mesh: &'a mut Vec<Vertex>,
    ornate: bool,
    young: bool,
}

pub(super) fn draw(mesh: &mut Vec<Vertex>, at: Point, coat: Coat, young: bool, ornate: bool) {
    let start = mesh.len();
    let mut animal = Horse {
        mesh,
        young,
        ornate,
    };
    let palette = Palette::for_color(coat.color);
    animal.body(coat.marking, &palette);
    animal.legs(coat, &palette);
    animal.head(coat, &palette);
    let scale = if young { 0.7 } else { 1. };
    place(&mut mesh[start..], at, scale);
}

fn place(vertices: &mut [Vertex], at: Point, scale: f32) {
    for v in vertices {
        v.pos = (Vec3::from(at) + Vec3::from(v.pos) * (scale / 32.)).into();
    }
}

impl Horse<'_> {
    fn part(&mut self, center: Point, size: Point, rgb: Rgb) {
        debug_assert!(size.iter().all(|v| *v > 0.));
        let [dyed, r, g, b] = rgb.to_be_bytes();
        cuboid(
            self.mesh,
            [0.; 3],
            0.,
            center,
            size.map(|v| v * 0.5),
            [r, g, b].map(|v| f32::from(v) / 255.),
        );
        if dyed == 1 {
            for v in self.mesh.iter_mut().rev().take(36) {
                v.pigment = super::rig::Pigment::Leather {
                    factor: 255,
                    lift: 0,
                    wash: false,
                };
            }
        }
    }

    fn pair(&mut self, [x, y, z]: Point, size: Point, rgb: Rgb) {
        for sign in [-1., 1.] {
            self.part([x * sign, y, z], size, rgb);
        }
    }

    // 26..29 are paired legs, 30 the head, 31 the neck, 32 the tail.
    fn tilt(&mut self, start: usize, pivot: Point, angle: f32, joint: u32) {
        let turn = Quat::from_rotation_x(angle);
        let pivot = Vec3::from(pivot);
        for v in &mut self.mesh[start..] {
            v.tile = joint;
            v.pos = (pivot + turn * (Vec3::from(v.pos) - pivot)).into();
        }
    }

    fn body(&mut self, pattern: Marking, p: &Palette) {
        let depth = if self.young { 31. } else { 36. };
        let width = if self.young { 17. } else { 20. };
        let height = if self.young { 16. } else { 17. };
        self.part([0., 37. - height / 2., 0.], [width, height, depth], p.body);
        if self.ornate {
            self.part(
                [0., 38., -9.],
                [width - 4., 2., 10.],
                if pattern == Marking::Field {
                    WHITE
                } else {
                    p.body
                },
            );
            self.part([0., 36.7, 10.], [width - 3., 1., 9.], p.body);
            self.part([0., 37.2, 0.], [3., 0.8, depth - 3.], p.leg);
            self.part([0., 36. - height, 1.], [width - 4., 2., depth - 12.], p.leg);
        }
        let x = width / 2.;
        match pattern {
            Marking::Plain | Marking::Stockings => {}
            Marking::Field => {
                self.pair([x, 32., -10.], [0.6, 10., 6.], WHITE);
                self.pair([x, 34., -4.], [0.6, 6., 6.], WHITE);
                self.pair([x, 27., 4.], [0.6, 4., 6.], WHITE);
                self.pair([x, 29., 10.], [0.6, 6., 6.], WHITE);
                self.part([0., 37.15, -7.], [width, 0.7, 12.], WHITE);
                self.part([0., 37.15, 9.], [11., 0.7, 8.], WHITE);
                self.part([0., 30., depth / 2.], [width - 6., 8., 0.6], WHITE);
            }
            Marking::Spots | Marking::Dots => {
                let mark = if pattern == Marking::Spots {
                    WHITE
                } else {
                    DOT
                };
                for [y, z, d] in [
                    [34., -12., 3.],
                    [23., -12., 3.],
                    [32., -5., 3.5],
                    [35., 0., 2.],
                    [26., 1., 2.5],
                    [29., 7., 3.],
                    [35., 9., 3.5],
                    [25., 13., 2.],
                ] {
                    self.pair([x, y, z], [0.6, d, d], mark);
                }
                for [x, z] in [[-5., -4.], [5., -11.], [5., 2.]] {
                    self.part([x, 37., z], [3., 0.7, 3.], mark);
                }
                self.pair([5., 31., depth / 2.], [3., 3., 0.6], mark);
                if pattern == Marking::Dots {
                    self.pair([x, 30., 12.], [0.6, 2., 2.], mark);
                    self.pair([x, 26., -4.], [0.6, 2., 2.], mark);
                }
            }
        }

        let start = self.mesh.len();
        let length = if self.young { 14. } else { 22. };
        self.part(
            [0., 34. - length / 2., depth / 2. + 2.],
            [4., length, 5.],
            p.hair,
        );
        if self.ornate {
            self.part(
                [0., 29. - length / 2., depth / 2. + 4.],
                [2., length - 4., 2.],
                p.leg,
            );
        }
        self.tilt(start, [0., 34., depth / 2.], -0.22, 32);
    }

    fn legs(&mut self, coat: Coat, p: &Palette) {
        let spread = if self.young { 5.5 } else { 6.5 };
        let length = if self.young { 9. } else { 11. };
        let sock = if coat.marking == Marking::Stockings {
            WHITE
        } else {
            p.leg
        };
        for x in [-spread, spread] {
            for z in [-length, length] {
                let start = self.mesh.len();
                let girth = if self.young { 5. } else { 6. };
                let knee = if self.young { 14. } else { 12. };
                let thigh = 28. - knee;
                self.part(
                    [x, knee + thigh / 2., z],
                    [girth, thigh, girth + 1.],
                    p.body,
                );
                self.part(
                    [x, (knee + 3.) / 2., z],
                    [girth - 1., knee - 3., girth - 1.],
                    sock,
                );
                self.part([x, 1.5, z - 0.5], [girth, 3., girth + 0.5], HOOF);
                if self.ornate {
                    self.part([x, knee + 1., z], [girth + 0.4, 2., girth + 1.25], p.leg);
                }
                if self.ornate || coat.color == Color::Creamy {
                    self.part(
                        [x, 3.5, z],
                        [girth - 0.6, 1., girth],
                        if sock == WHITE || coat.color == Color::Creamy {
                            WHITE
                        } else {
                            p.muzzle
                        },
                    );
                }
                if matches!(coat.marking, Marking::Spots | Marking::Dots) {
                    let mark = if coat.marking == Marking::Spots {
                        WHITE
                    } else {
                        DOT
                    };
                    let outside = x + x.signum() * girth * 0.5;
                    let front = if z < 0. { 1. } else { -1. };
                    self.part(
                        [outside, knee + 4.5 + front, z + front],
                        [0.6, 2.5, 2.],
                        mark,
                    );
                }
                for cube in self.mesh[start..].as_chunks_mut::<36>().0 {
                    let lower = cube.iter().map(|v| v.pos[1]).sum::<f32>() < knee * 36.;
                    let joint = 26 + 2 * u32::from(lower) + u32::from(x * z > 0.);
                    for v in cube {
                        v.tile = joint;
                    }
                }
            }
        }
    }

    fn head(&mut self, coat: Coat, p: &Palette) {
        let start = self.mesh.len();
        self.part([0., 38., -12.], [10., 19., 11.], p.body);
        self.part(
            [0., 40., -5.5],
            [4., if self.young { 12. } else { 17. }, 4.],
            p.hair,
        );
        if self.ornate {
            self.part([1.8, 39., -6.5], [1.6, 15., 5.], p.hair);
            self.part([0., 40., -17.5], [6., 14., 1.], p.leg);
        }
        self.tilt(start, [0., 29., -12.], -0.43, 31);

        let start = self.mesh.len();
        let end = if self.young { -30. } else { -33. };
        self.part([0., 46., -21.], [12., 11., 12.], p.body);
        self.part([0., 44., (-26. + end) / 2.], [10., 8., -26. - end], p.body);
        self.part([0., 43.3, end], [9.6, 7., 4.6], p.muzzle);
        if coat.marking == Marking::Spots {
            self.part([0., 49., -27.], [3., 3., 0.7], WHITE);
            self.part([0., 48., end + 1.5], [2.5, 0.7, 2.5], WHITE);
        }
        let light = matches!(coat.marking, Marking::Stockings | Marking::Field);
        if light || (coat.color == Color::Creamy && coat.marking != Marking::Spots) {
            let width = if light { 4. } else { 2. };
            self.part([0., 48., -27.], [width, 7., 0.75], WHITE);
            self.part(
                [0., 48., (-27. + end) / 2.],
                [width, 0.75, -27. - end],
                WHITE,
            );
            self.part([0., 46.5, end], [width, 0.75, 4.5], WHITE);
        }
        self.pair([3.4, 44., end - 2.3], [1.5, 1.2, 0.6], HOOF);
        self.part([0., 41.2, end - 2.3], [7., 0.6, 0.6], HOOF);
        self.pair([6., 47., -24.], [0.7, 2.5, 2.5], 0x211a21);
        if self.ornate {
            self.pair([6.4, 47.6, -24.5], [0.4, 1., 1.], WHITE);
            self.pair([6., 49., -23.5], [0.6, 1., 4.], p.leg);
            self.pair([5., 46., -27.], [1.5, 2., 0.7], p.muzzle);
        }
        let ear = if self.young { 6. } else { 5. };
        self.pair([4., 51. + ear / 2., -18.], [3., ear, 3.], p.body);
        self.pair([4., 51. + ear / 2., -19.5], [1.7, ear - 1.5, 0.6], p.muzzle);
        self.part(
            [0., 51.9, -21.],
            [4., 2., if self.young { 6. } else { 10. }],
            p.hair,
        );
        self.tilt(start, POLL, NOD, 30);
    }
}
