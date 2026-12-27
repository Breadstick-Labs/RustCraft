//! Keep the authored cloth on its limb when the same model equips a
//! different weapon. The two packs share a shoulder and hand in a 32-unit
//! grid. Only the tall guard and young actors scale that entire frame.
use super::*;
use rustcraft_survival::life::{ArmorMaterial, Weapon};

const HEAD: u32 = 120;
const GLOW: u32 = 121;
const TORSO: u32 = 122;
const LEG: u32 = 123;
const ARM: u32 = 125;
pub(super) const GRIP: u32 = 127;

// An atlas coordinate lives above the joint byte. Plain cuboids use the
// max-value sentinel, so they must lose those upper bits when articulated.
fn attach(v: &mut Vertex, joint: u32) {
    v.tile = if v.tile == u32::MAX {
        joint
    } else {
        (v.tile & !255) | joint
    };
}

pub(super) fn reaching(vertices: &mut [Vertex], scale: f32, infected: bool, boar: bool) {
    let pixel = scale * 32.;
    let (cubes, remainder) = vertices.as_chunks_mut::<36>();
    debug_assert!(remainder.is_empty());
    for cube in cubes {
        let old = cube[0].tile & 255;
        let center = cube.iter().map(|v| Vec3::from(v.pos)).sum::<Vec3>() * (pixel / 36.);
        let leg = matches!(old, 2 | 3 | 14 | 15);
        let arm = matches!(old, 6 | 7 | 10 | 11 | 16..=19);
        let joint = if leg {
            LEG + (old & 1)
        } else if arm {
            ARM + u32::from(center.x > 0.)
        } else if old == paint::GLOW {
            GLOW
        } else if center.y > 40. || (infected && center.y > 39.) {
            HEAD
        } else {
            TORSO
        };
        // The two existing village sizes retain the height of their
        // hats and legacy helmets. Only the ordinary undead gain shin.
        for v in cube {
            attach(v, joint);
            let y = &mut v.pos[1];
            if !infected && !boar {
                if pixel > 1. {
                    *y *= 61. / (32. * pixel);
                } else if leg {
                    *y *= 1.24;
                } else {
                    *y += 5.;
                }
            }
            // Classic has twelve-pixel arms, shorter than the common
            // grip frame. Lengthen from the shoulder without displacing it.
            if arm && pixel > 1. {
                let height = if boar { 32. * pixel } else { 61. };
                let top = height * 0.75;
                let bottom = height * 0.375;
                *y = (top + (pixel * *y - top) * (top - 18.) / (top - bottom)) / pixel;
            }
        }
    }
}

pub(super) fn swordsman(m: &mut Model<'_>, start: usize, tall: bool) {
    for v in &mut m.vertices[start..] {
        let joint = match v.tile & 255 {
            65 => HEAD,
            66 => GLOW,
            67 => TORSO,
            74 | 75 => ARM + 1,
            76 | 77 => ARM,
            78 => LEG,
            79 => LEG + 1,
            _ => unreachable!("unexpected archer joint"),
        };
        attach(v, joint);
        if tall {
            v.pos = v.pos.map(|x| x * 1.25);
        }
    }
}

fn finish(mesh: &mut [Vertex], at: Point, young: bool, tall: bool) {
    let scale = if tall { 1.25 } else { 1. } / if young { 64. } else { 32. };
    for v in mesh {
        v.pos = (Vec3::from(at) + Vec3::from(v.pos) * scale).into();
        v.pos[1] = v.pos[1].max(at[1]);
    }
}

pub(in crate::avatars) fn guard(
    vertices: &mut Vec<Vertex>,
    at: Point,
    (slot, metal, trim): (u8, ArmorMaterial, Option<rustcraft_survival::trim::Trim>),
    young: bool,
    archer: bool,
    tall: bool,
    ornate: bool,
) {
    use ArmorMaterial::*;
    let (base, rim) = match metal {
        None => return,
        Leather => (0x995635, 0x572e2a),
        Chain => (0x798598, 0xb3c4cc),
        Iron => (0xc8d3d7, 0x65788a),
        Gold => (0xf1bf3e, 0xb16831),
        Diamond => (0x48d6cb, 0xc2fff4),
        Netherite => (0x514451, 0x917480),
        Copper => (0xcd724a, 0x558e81),
    };
    let start = vertices.len();
    let mut m = Model {
        vertices,
        seam: 0.18,
    };
    let mut plate = |p: Grid, size: Grid, color, tag| {
        let begin = m.mark();
        m.part(p, size, color);
        if ornate && metal == Chain {
            m.art(Face::Front, Design::Wrap);
        }
        m.joint(begin, tag);
    };
    match slot {
        0 => {
            let tag = if archer { archer::HEAD } else { HEAD };
            plate([0, 60, -1], [22, 8, 23], base, tag);
            plate([0, 56, -12], [22, 2, 3], rim, tag);
            plate([0, 53, 9], [21, 9, 3], base, tag);
            for side in [-1, 1] {
                plate([side * 10, 51, -1], [3, 11, 17], base, tag);
                if ornate {
                    plate([side * 10, 49, -9], [4, 5, 3], rim, tag);
                }
            }
            if ornate {
                plate([0, 60, -13], [3, 6, 2], rim, tag);
            }
        }
        1 => {
            let tag = if archer { archer::CHEST } else { TORSO };
            plate([0, 35, 0], [18, 17, 14], base, tag);
            plate([0, 28, 0], [19, 3, 15], rim, tag);
            for (arm, side) in [(0, -1), (1, 1)] {
                let tag = if archer { 76 - arm * 2 } else { ARM + arm };
                plate([side * 11, 40, 0], [10, 8, 12], base, tag);
                plate([side * 11, 37, 0], [10, 2, 13], rim, tag);
            }
            if ornate {
                plate([0, 38, -7], [5, 6, 2], rim, tag);
            }
        }
        2 | 3 => {
            if slot == 2 {
                plate(
                    [0, 25, 0],
                    [19, 4, 14],
                    rim,
                    if archer { 67 } else { TORSO },
                );
            }
            for (leg, x) in [(0, -4), (1, 4)] {
                let tag = if archer { 78 + leg } else { LEG + leg };
                if slot == 2 {
                    plate([x, 17, 0], [8, 13, 11], base, tag);
                    plate([x, 13, -5], [6, 5, 3], rim, tag);
                } else {
                    plate([x, 5, -1], [8, 10, 13], base, tag);
                    plate([x, 1, -1], [8, 2, 14], rim, tag);
                    if ornate {
                        plate([x, 4, -7], [7, 3, 3], rim, tag);
                    }
                }
            }
        }
        _ => unreachable!("armor slot"),
    }
    if let Some(style) = trim {
        use super::super::worn::Finish;
        match slot {
            0 => m.inlay(
                style,
                [0, 59, -1],
                [12, 1, 13],
                Finish::Cap,
                if archer { archer::HEAD } else { HEAD },
            ),
            1 => m.inlay(
                style,
                [0, 33, 0],
                [9, 8, 8],
                Finish::Torso,
                if archer { archer::CHEST } else { TORSO },
            ),
            _ => {
                for (leg, x) in [(0, -4), (1, 4)] {
                    let tag = if archer { 78 + leg } else { LEG + leg };
                    if slot == 2 {
                        m.inlay(style, [x, 16, 0], [4, 5, 6], Finish::Leg, tag);
                    } else {
                        m.inlay(style, [x, 6, -1], [4, 5, 8], Finish::Boot, tag);
                    }
                }
            }
        }
    }
    finish(&mut vertices[start..], at, young, tall);
}

// The caller scales the complete young boar around its feet.
pub(super) fn ingot(vertices: &mut Vec<Vertex>, at: Point, left: bool, ornate: bool) {
    let start = vertices.len();
    let mut m = Model {
        vertices,
        seam: 0.018,
    };
    let x = if left { 11 } else { -11 };
    m.part([x, 18, -4], [10, 3, 6], 0xf5ad24)
        .part([x, 20, -4], [8, 1, 4], 0xffed77)
        .part([x, 18, -7], [8, 2, 1], 0xffcf38);
    if ornate {
        m.part([x - 2, 19, -7], [3, 1, 2], 0xfffaad);
    }
    m.joint(start, ARM + u32::from(left));
    finish(&mut vertices[start..], at, false, false);
}

/// The offhand stays on its arm throughout a throw. Only the main grip
/// disappears when the spear leaves the hand.
pub(in crate::avatars) fn shell(
    vertices: &mut Vec<Vertex>,
    at: Point,
    left_handed: bool,
    young: bool,
    ornate: bool,
) {
    let start = vertices.len();
    let mut m = Model {
        vertices,
        seam: 0.018,
    };
    let x = if left_handed { -11 } else { 11 };
    let (ivory, band, lip) = if ornate {
        (0xffdfa9, 0x9d492f, 0xef9374)
    } else {
        (0xffedcb, 0xad5c44, 0xe5a686)
    };
    m.part([x, 20, -5], [10, 8, 6], ivory)
        .part([x, 20, -5], [8, 10, 5], ivory)
        .part([x + 3, 17, -6], [6, 5, 6], lip)
        .part([x + 3, 17, -9], [4, 3, 1], 0x673f36)
        .part([x + 3, 21, -8], [2, 4, 1], band)
        .part([x, 23, -8], [6, 2, 1], band)
        .part([x - 3, 20, -8], [2, 6, 1], band)
        .part([x - 1, 18, -8], [4, 2, 1], band)
        .part([x, 20, -8], [2, 2, 1], band);
    if ornate {
        m.part([x - 1, 24, -5], [2, 2, 5], lip)
            .part([x - 4, 22, -5], [2, 2, 6], lip);
    }
    m.joint(start, ARM + u32::from(!left_handed));
    finish(&mut vertices[start..], at, young, false);
}

pub(in crate::avatars) fn grip(
    vertices: &mut Vec<Vertex>,
    at: Point,
    weapon: Weapon,
    young: bool,
    tall: bool,
    ornate: bool,
) {
    use Weapon::*;
    let start = vertices.len();
    let mut m = Model {
        vertices,
        seam: 0.018,
    };
    let metal = match weapon {
        StoneSword | StoneSpear => 0x91909c,
        WoodenSword | WoodenSpear => 0xc28b48,
        CopperSpear => 0xbb643f,
        GoldenSword | GoldenSpear | GoldenAxe => 0xf1bf3e,
        DiamondSword | DiamondSpear => 0x48d6cb,
        NetheriteSpear => 0x60516b,
        _ => 0xc8d3d7,
    };
    // Grip coordinates are relative to the hand. -Z points along the
    // blade. A right/left swap changes only the shader's hand offset.
    let wood = if ornate { 0x734129 } else { 0x885737 };
    match weapon {
        Bare => return,
        Trident | IceBall => {
            super::super::projectiles::in_hand(m.vertices, weapon == Trident, ornate)
        }
        w if w.spear() => {
            m.part([0, 0, -10], [2, 2, 47], wood);
            m.part([0, 0, -34], [3, 3, 4], 0x49404b);
            m.part([0, 0, -39], [2, 4, 7], metal);
            m.part([0, 0, -44], [2, 2, 4], metal);
            if ornate {
                m.part([0, 0, 12], [3, 3, 3], metal);
            }
        }
        FishingRod | FungusRod => {
            m.part([0, 0, -12], [2, 2, 31], wood);
            m.part([0, -5, -27], [1, 10, 1], 0xe8decb);
            if weapon == FungusRod {
                m.part([0, -10, -27], [4, 2, 4], 0x199d96);
                m.part([0, -12, -27], [7, 2, 5], 0x086860);
                m.part([2, -11, -24], [2, 2, 1], 0xf6803c);
                m.part([0, -15, -27], [2, 4, 2], 0x926380);
            } else {
                m.part([0, -2, -5], [4, 4, 4], metal);
                m.part([0, -10, -27], [3, 3, 3], 0xc43c43);
            }
        }
        Bow | Crossbow => {
            m.part([0, 0, -3], [4, 3, 16], wood);
            for s in [-1, 1] {
                let d = if weapon == Bow {
                    [0, s * 7, -9]
                } else {
                    [s * 7, 0, -9]
                };
                let size = if weapon == Bow {
                    [2, 14, 3]
                } else {
                    [14, 2, 3]
                };
                m.part(d, size, wood);
                m.part([d[0] * 2, d[1] * 2, -7], [2, 2, 5], 0xb88739);
            }
            m.part(
                [0, 0, -5],
                if weapon == Bow {
                    [1, 28, 1]
                } else {
                    [28, 1, 1]
                },
                0xf2dfbc,
            );
        }
        Potion | Totem => {
            m.part(
                [0, 0, -4],
                [6, 6, 7],
                if weapon == Potion { 0xc83372 } else { 0xd9a436 },
            );
            m.part([0, 0, -8], [4, 4, 3], 0xeac364);
            if weapon == Totem {
                m.part([0, 0, -4], [12, 3, 2], 0x53b78e);
            }
        }
        _ => {
            m.part([0, 0, -3], [2, 2, 16], wood);
            match weapon {
                IronShovel => {
                    m.part([0, 0, -14], [2, 7, 9], metal);
                }
                IronAxe | GoldenAxe => {
                    m.part([0, 2, -12], [4, 10, 6], metal);
                    m.part([0, 7, -12], [3, 3, 9], metal);
                }
                _ => {
                    m.part([0, 0, -6], [3, 11, 2], 0xbe8134);
                    m.part([0, 0, -15], [2, 5, 17], metal);
                    m.part([0, 0, -25], [2, 3, 4], metal);
                    if ornate {
                        m.part([0, 0, -14], [3, 1, 15], 0xf1edf5);
                    }
                }
            }
            if ornate {
                m.part([0, 0, 4], [3, 3, 3], metal);
            }
        }
    }
    m.joint(start, GRIP);
    for v in &mut m.vertices[start..] {
        v.pos[0] -= 11.;
        v.pos[1] += 20.;
    }
    finish(&mut vertices[start..], at, young, tall);
}
