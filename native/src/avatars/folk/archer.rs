//! Archers share shoulder, elbow, grip and eye positions in both looks.
//! Author the resting pose upright for cages and size inspection. Joint
//! numbers correspond to the creature shader's archer transform.
use super::*;

pub(super) const HEAD: u32 = 65;
pub(super) const CHEST: u32 = 67;

pub(super) fn head(m: &mut Model<'_>, start: usize) {
    for v in &mut m.vertices[start..] {
        v.tile = match v.tile {
            paint::GLOW => HEAD + 1,
            _ => HEAD,
        };
    }
}

pub(super) fn equip(m: &mut Model<'_>, kind: Creature, ornate: bool, bow: bool) {
    use Creature::*;
    let (bone, joint, wrap) = match kind {
        Evoker => (0x8c9186, 0x282632, 0xd69e48),
        Illusioner => (0x778493, 0x334769, 0x80d2df),
        Parched => (0xc7a165, 0xe6cd8c, 0x9b754d),
        WitherSkeleton => (0x393542, 0x776883, 0x24202f),
        Stray => (0xa5c9da, 0x7ca2b7, 0x385574),
        Bogged => (0x8d9b69, 0x83ad45, 0x375949),
        _ if ornate => (0xf1dfbc, 0x997f6a, 0x714236),
        _ => (0xd5d4c4, 0xb7b7ae, 0x714236),
    };
    m.seam = 0.;
    // Left hand on the grip, right hand on the string. The authored
    // lengths are eleven units per bone, with the wrist at y=18.
    for (x, upper) in [(10, 74), (-10, 76)] {
        let start = m.mark();
        if matches!(kind, Evoker | Illusioner) {
            m.part([x, 35, 0], [7, 12, 7], joint);
            m.part([x, 30, 0], [7, 4, 7], joint);
            if ornate {
                m.part([x, 38, -4], [3, 5, 1], wrap);
            }
            m.joint(start, upper);
            let start = m.mark();
            m.part([x, 25, 0], [7, 9, 7], joint);
            m.part([x, 21, 0], [8, 2, 8], wrap);
            m.part([x, 18, 0], [6, 5, 6], bone);
            if ornate {
                m.part([x, 24, -4], [2, 4, 1], wrap);
            }
            m.joint(start, upper + 1);
            continue;
        }
        m.part([x, 40, 0], [5, 5, 5], joint);
        m.part([x, 35, 0], [3, 11, 4], bone);
        if ornate {
            m.art(Face::Front, Design::Marrow);
            m.part([x, 38, 0], [5, 2, 6], wrap);
        }
        m.part([x, 29, 0], [4, 4, 5], joint);
        m.joint(start, upper);
        let start = m.mark();
        m.part([x, 24, 0], [3, 11, 3], bone);
        if ornate {
            m.part([x, 21, 0], [4, 3, 4], wrap)
                .art(Face::Front, Design::Wrap);
        }
        m.part([x, 18, 0], [4, 4, 4], bone);
        if ornate {
            m.art(Face::Front, Design::Toes);
        }
        m.joint(start, upper + 1);
    }

    if !bow {
        return;
    }
    m.seam = 0.003;
    let wood = if ornate { 0x92482a } else { 0x8d6036 };
    let grip = m.mark();
    m.part([10, 18, 0], [2, 9, 2], wrap);
    for side in [-1, 1] {
        m.part([10, 18 + side * 4, 0], [3, 1, 3], 0xe6bd73);
    }
    m.joint(grip, 72);
    for (side, limb) in [(1, 68), (-1, 69)] {
        let start = m.mark();
        for (y, z, len) in [(6, 0, 4), (9, 1, 3), (12, 2, 3), (14, 3, 2), (15, 4, 2)] {
            m.part([10, 18 + y * side, z], [2, len, 2], wood);
        }
        if ornate {
            m.part([10, 18 + side * 9, 1], [3, 1, 3], joint);
            m.part([10, 18 + side * 15, 4], [3, 2, 3], 0xe6bd73);
        }
        m.joint(start, limb);
        // Both halves meet at the string hand. At rest they are taut
        // between the tips, even while the grip rocks with the gait.
        let start = m.mark();
        cuboid(
            m.vertices,
            [0.; 3],
            0.,
            [10., 18. + f32::from(side) * 7.5, 4.],
            [0.21, 7.5, 0.21],
            [0.98, 0.92, 0.76],
        );
        m.joint(start, limb + 2);
    }

    // Use the projectile's actual shaft, vanes and point. Its local
    // origin is the nock. The shader hides it until the draw begins.
    let start = m.mark();
    super::super::rig::projectile(m.vertices, |out| {
        super::super::projectiles::archer_nock(out, ornate)
    });
    m.joint(start, 73);
}

#[test]
fn hands_grip_string_and_nock_share_the_same_grid_on_all_eight_rigs() {
    use Creature::*;
    for kind in [Skeleton, Stray, Bogged, Parched] {
        for ornate in [false, true] {
            let mut mesh = vec![];
            draw(&mut mesh, [0.; 3], kind, ornate, 0, false, false);
            assert!(mesh.iter().all(|v| (65..=79).contains(&(v.tile & 255))));
            let bounds = |joint| {
                let mut lo = Vec3::splat(f32::INFINITY);
                let mut hi = Vec3::splat(f32::NEG_INFINITY);
                for v in mesh.iter().filter(|v| v.tile & 255 == joint) {
                    let p = Vec3::from(v.pos) * 32.;
                    lo = lo.min(p);
                    hi = hi.max(p);
                }
                assert!(lo.is_finite() && hi.is_finite(), "{kind:?} {joint}");
                (lo, hi)
            };
            for j in [65, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79] {
                bounds(j);
            }
            for leg in [78, 79] {
                let (lo, hi) = bounds(leg);
                assert!(lo.y.abs() < 0.01 && hi.y >= 23.99);
            }
            let (lo, hi) = bounds(72);
            assert!(((lo + hi) * 0.5).abs_diff_eq(Vec3::new(10., 18., 0.), 0.02));
            for (joint, side) in [(75, 1.), (77, -1.)] {
                let (lo, hi) = bounds(joint);
                assert_eq!(lo.y, 16.);
                assert_eq!((lo.x + hi.x) * 0.5, 10. * side);
            }
            let (top, bottom) = (bounds(70), bounds(71));
            assert_eq!(top.0.y, 18.);
            assert_eq!(bottom.1.y, 18.);
            assert_eq!((top.1.y, bottom.0.y), (33., 3.));
            assert_eq!((top.0.z + top.1.z) * 0.5, 4.);
            let (point, nock) = bounds(73);
            assert!(
                point.z < -0.84 && nock.z.abs() < 0.001,
                "{kind:?} {ornate} {point} {nock}"
            );
        }
    }
}
