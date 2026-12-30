//! Seat upholstery and six-face displays use the same world-space basis
//! as the attachment checks. A glow frame lights itself and its contents.
use super::{ActorFrame, Columns, Vertex, avatars};
use glam::Vec3;
use rustcraft_survival::furnishings::{Cushion, ItemFrame};

fn cushion(out: &mut Vec<Vertex>, p: [i32; 3], seat: Cushion) {
    let anchor = seat.base(p);
    let wool = crate::item_art::DYES[usize::from(seat.color)].map(|c| f32::from(c) / 255.);
    let shade = |n: f32| wool.map(|c| c * n);
    let seam = wool.map(|c| c * 0.82 + 0.18);
    // A broad lower gusset, rolled piping, a raised pad and four little tufts.
    avatars::cuboid(
        out,
        anchor,
        0.,
        [0., 0.047, 0.],
        [0.416, 0.047, 0.416],
        shade(0.74),
    );
    avatars::cuboid(
        out,
        anchor,
        0.,
        [0., 0.097, 0.],
        [0.432, 0.016, 0.432],
        seam,
    );
    avatars::cuboid(
        out,
        anchor,
        0.,
        [0., 0.126, 0.],
        [0.411, 0.031, 0.411],
        wool,
    );
    avatars::cuboid(
        out,
        anchor,
        0.,
        [0., 0.169, 0.],
        [0.356, 0.0185, 0.356],
        wool,
    );
    for x in [-0.174, 0.174] {
        for z in [-0.174, 0.174] {
            avatars::cuboid(
                out,
                anchor,
                0.,
                [x, 0.19, z],
                [0.028, 0.004, 0.028],
                shade(0.60),
            );
        }
    }
}

fn frame(out: &mut Vec<Vertex>, p: [i32; 3], f: ItemFrame) {
    let front = Vec3::from(f.normal.map(f32::from));
    let right = if front.y == 0. {
        Vec3::Y.cross(front)
    } else {
        Vec3::X
    };
    let up = front.cross(right);
    let back = Vec3::from(p.map(|x| x as f32 + 0.5)) - front * 0.498;
    let start = out.len();
    let edge = if f.glow {
        [0.98, 0.71, 0.23]
    } else {
        [0.59, 0.316, 0.122]
    };
    let cloth = if f.glow {
        [0.14, 0.40, 0.34]
    } else {
        [0.35, 0.137, 0.093]
    };
    avatars::cuboid(
        out,
        [0.; 3],
        0.,
        [0., 0., 0.023],
        [0.362, 0.362, 0.023],
        cloth,
    );
    for s in [-1., 1.] {
        avatars::cuboid(
            out,
            [0.; 3],
            0.,
            [0., s * 0.344, 0.038],
            [0.375, 0.031, 0.038],
            edge,
        );
        avatars::cuboid(
            out,
            [0.; 3],
            0.,
            [s * 0.344, 0., 0.038],
            [0.031, 0.313, 0.038],
            edge,
        );
        if f.glow {
            for y in [-0.34, 0.34] {
                avatars::cuboid(
                    out,
                    [0.; 3],
                    0.,
                    [s * 0.34, y, 0.078],
                    [0.019, 0.019, 0.004],
                    [0.53, 1., 0.87],
                );
            }
        }
    }
    for v in &mut out[start..] {
        let [x, y, z] = v.pos;
        v.pos = (back + right * x + up * y + front * z).into();
    }
    let Some(item) = f.item else { return };
    let start = out.len();
    avatars::miniature(out, [0.; 3], 0., item);
    let model = &mut out[start..];
    if model.is_empty() {
        return;
    }
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for v in &*model {
        let point = Vec3::from(v.pos);
        lo = lo.min(point);
        hi = hi.max(point);
    }
    let (s, c) = (f32::from(f.rotation) * std::f32::consts::FRAC_PI_4).sin_cos();
    let span = hi - lo;
    let scale = 0.58
        / ((span.x * c.abs() + span.y * s.abs())
            .max(span.x * s.abs() + span.y * c.abs())
            .max(0.001));
    let depth = scale.min(0.12 / span.z.max(0.001));
    for v in model {
        let point = Vec3::from(v.pos) - (lo + hi) * 0.5;
        let x = point.x * c + point.y * s;
        let y = point.y * c - point.x * s;
        v.pos = (back + (right * x + up * y) * scale + front * (0.115 + point.z * depth)).into();
    }
}

pub(super) fn append(out: &mut Vec<Vertex>, columns: &Columns, scene: &ActorFrame<'_>) {
    for (&p, &seat) in &scene.furnishings.cushions {
        let start = out.len();
        cushion(out, p, seat);
        columns.illuminate_at(&mut out[start..], seat.seated(p));
    }
    for (&p, &f) in &scene.furnishings.frames {
        let start = out.len();
        frame(out, p, f);
        if !f.glow {
            columns.illuminate_at(&mut out[start..], p.map(|x| x as f32 + 0.5));
        }
    }
}

#[test]
fn dyed_and_trimmed_gear_keeps_its_inventory_colors_on_the_ground_and_in_frames() {
    use rustcraft_survival::{
        Stack,
        life::{Explorer, Station},
        workshop::Kind,
    };
    let mut actor = Explorer::default();
    actor.station = Station::Workshop([0; 3], Kind::Smithing);
    let dyed = Stack::one(299).with_armor_tint([9, 73, 233]).unwrap();
    actor.pack.grid.slots[..3].copy_from_slice(&[
        Some(Stack::one(760)),
        Some(dyed),
        Some(Stack::one(266)),
    ]);
    let trimmed = actor.workshop().unwrap().result;
    for item in [dyed, trimmed] {
        let visible = item.public_cargo();
        let icon = crate::item_art::painted_armor(item).unwrap();
        let mut dropped = Vec::new();
        avatars::miniature(&mut dropped, [0.; 3], 0.35, visible);
        let mut framed = Vec::new();
        frame(
            &mut framed,
            [0; 3],
            ItemFrame {
                normal: [0, 0, 1],
                glow: false,
                rotation: 3,
                item: Some(visible),
            },
        );
        for [r, g, b, alpha] in icon.pixels().map(|p| p.0) {
            if alpha != 0 {
                let rgb = [r, g, b].map(|n| f32::from(n) / 255.);
                assert!(dropped.iter().any(|v| v.color == rgb));
                assert!(framed.iter().any(|v| v.color == rgb));
            }
        }
    }
    let mut plain = Vec::new();
    avatars::miniature(&mut plain, [0.; 3], 0., Stack::one(299));
    assert_eq!(plain.len(), 12);
}

#[test]
fn mounted_tools_and_blocks_stay_in_front_of_all_six_faces_at_every_turn() {
    use rustcraft_survival::Stack;
    let mut out = Vec::new();
    for normal in [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
        [0, 1, 0],
        [0, -1, 0],
    ] {
        let front = Vec3::from(normal.map(f32::from));
        for id in [4, 278, 265, 819, 780] {
            for rotation in 0..8 {
                let mut f = ItemFrame {
                    normal,
                    glow: rotation % 2 == 0,
                    rotation,
                    item: None,
                };
                out.clear();
                frame(&mut out, [0; 3], f);
                let border = out.len();
                f.item = Some(Stack::one(id));
                out.clear();
                frame(&mut out, [0; 3], f);
                assert!(out.len() > border);
                for v in &out[border..] {
                    let point = Vec3::from(v.pos) - Vec3::splat(0.5);
                    let inset = point.dot(front);
                    assert!((-0.45..-0.30).contains(&inset), "{inset}");
                    assert!((point - front * inset).abs().max_element() <= 0.291);
                }
            }
        }
    }
}
