//! RustCraft equipment shares each resident's stride, shudder and light.
//! Build individual layers to avoid caching a new body per loadout.
use super::{Design::*, Face::*, *};

pub(in crate::avatars) fn equipment(
    vertices: &mut Vec<Vertex>,
    at: Point,
    id: u16,
    young: bool,
    tall: bool,
    ornate: bool,
) {
    let start = vertices.len();
    let mut m = Model {
        vertices,
        seam: 0.18,
    };
    let (id, trim) = rustcraft_survival::trim::worn_piece(id);
    if matches!(id, 298..=317 | rustcraft_survival::alchemy::SHELL | 668..=671 | 725..=728) {
        let (metal, slot) = match id {
            rustcraft_survival::alchemy::SHELL => (0x3d9e4d, 0),
            725..=728 => (0xcd724a, id - 725),
            668..=671 => (0x52475d, id - 668),
            _ => (
                [0x8b5039, 0x7e8995, 0xd1d7db, 0x44d6cd, 0xefbb36][usize::from((id - 298) / 4)],
                (id - 298) % 4,
            ),
        };
        let edge = if id >= 725 {
            0x558e81
        } else if ornate {
            0x404456
        } else {
            0x55585c
        };
        match slot {
            0 => {
                let w = if young { 24 } else { 22 };
                m.part([0, 54, -1], [w, 7, 22], metal);
                m.part([0, 51, -11], [w, 2, 3], edge);
                for side in [-1, 1] {
                    m.part([side * (w / 2 - 1), 47, -1], [3, 9, 15], metal);
                }
            }
            1 => {
                m.part([0, 31, 0], [20, 15, 18], metal);
                m.part([0, 36, -9], [12, 3, 2], edge);
                if ornate {
                    m.part([0, 31, -10], [5, 5, 2], metal).art(Front, Buckle);
                }
            }
            2 => {
                m.part([0, 19, 0], [20, 7, 14], metal);
                m.part([0, 22, 0], [21, 3, 15], edge).art(Front, Belt);
            }
            _ => {
                for (leg, x) in [(0, -4), (1, 4)] {
                    let mark = m.mark();
                    m.part([x, 5, -2], [8, 10, 14], metal);
                    m.part([x, 10, 0], [9, 3, 11], edge);
                    m.joint(mark, HIP + leg);
                }
            }
        }
        for v in &mut m.vertices[start..] {
            let joint = match slot {
                0 => 120,
                3 => 123 + (v.tile & 1),
                _ => 122,
            };
            v.tile = if v.tile == u32::MAX {
                joint
            } else {
                (v.tile & !255) | joint
            };
        }
        if let Some(style) = trim {
            use super::super::worn::Finish;
            match slot {
                0 => m.inlay(
                    style,
                    [0, 53, -1],
                    [if young { 13 } else { 12 }, 1, 12],
                    Finish::Cap,
                    120,
                ),
                1 => m.inlay(style, [0, 29, 0], [10, 7, 10], Finish::Torso, 122),
                2 => m.inlay(style, [0, 17, 0], [10, 3, 8], Finish::Leg, 122),
                _ => {
                    for (leg, x) in [(0, -4), (1, 4)] {
                        m.inlay(style, [x, 5, -2], [4, 5, 8], Finish::Boot, 123 + leg);
                    }
                }
            }
        }
    } else {
        let color = match id {
            268..=271 => 0xbc844a,
            272..=275 => 0x898882,
            276..=279 => 0x49e2e2,
            283..=286 => 0xf7c534,
            663..=667 => 0x53465c,
            _ => 0xced4df,
        };
        let x = 11;
        if id == 0 {
            m.part([x, 33, -22], [9, 8, 8], 0xa16a40);
            m.part([x, 33, -22], [2, 9, 9], 0xf4d985);
        } else {
            m.part([x, 36, -19], [2, 14, 2], 0x6d4330);
            match id {
                267 | 268 | 272 | 276 | 283 | 663 => {
                    m.part([x, 41, -19], [2, 2, 10], 0xe7a94f);
                    m.part([x, 49, -19], [2, 14, 4], color);
                    m.part([x, 57, -19], [2, 2, 2], color);
                }
                256 | 269 | 273 | 277 | 284 | 665 => {
                    m.part([x, 47, -19], [2, 9, 7], color);
                }
                257 | 270 | 274 | 278 | 285 | 664 => {
                    m.part([x, 45, -19], [3, 4, 15], color);
                }
                667 => {
                    m.part([x, 44, -22], [2, 3, 9], color);
                    m.part([x, 42, -26], [2, 5, 2], color);
                }
                678 => {
                    m.part([x, 46, -19], [9, 9, 9], 0x455777);
                    m.part([x, 46, -19], [11, 4, 11], 0x8cb2cb);
                    m.part([x, 40, -19], [4, 3, 4], 0x78939f);
                }
                _ => {
                    m.part([x, 45, -21], [3, 8, 9], color);
                }
            }
        }
        // Map the former static raised-hand pose back into the
        // combat grip. The wrist and tool now share every attack.
        m.pose(start, [x, 32, -19], [-90, 0, 0]);
        m.joint(start, combat::GRIP);
        for v in &mut m.vertices[start..] {
            v.pos = (Vec3::from(v.pos) + Vec3::new(-22., -12., 19.)).into();
        }
    }
    let scale = if tall { 1.25 } else { 1. } / if young { 64. } else { 32. };
    for v in &mut vertices[start..] {
        v.pos = (Vec3::from(at) + Vec3::from(v.pos) * scale).to_array();
        v.pos[1] = v.pos[1].max(at[1]);
    }
}
