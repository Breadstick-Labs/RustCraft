//! A cast is anchored to the host's aim sample. Only the surface details
//! pulse with the render clock. No nearest-player search on the client.
use super::*;
use rustcraft_survival::life::{Creature, MobSignal};
use std::f32::consts::{PI, TAU};

pub(super) fn skull(out: &mut Vec<Vertex>, ornate: bool, blue: bool) {
    let (bone, brow, spark) = if blue {
        ([0.13, 0.24, 0.48], [0.2, 0.43, 0.68], [0.43, 0.95, 1.])
    } else {
        ([0.16, 0.12, 0.21], [0.27, 0.22, 0.32], [0.97, 0.81, 0.65])
    };
    block(out, [0., 0.018, 0.], [0.15, 0.128, 0.133], bone);
    block(out, [0., 0.096, -0.137], [0.139, 0.036, 0.013], brow);
    for side in [-1., 1.] {
        block(
            out,
            [side * 0.068, 0.016, -0.138],
            [0.042, 0.032, 0.008],
            [0.05, 0.04, 0.08],
        );
        if ornate {
            block(
                out,
                [side * 0.114, 0.013, 0.098],
                [0.041, 0.069, 0.057],
                brow,
            );
        }
    }
    for x in [-0.066, 0., 0.066] {
        block(out, [x, -0.122, -0.105], [0.022, 0.031, 0.045], brow);
    }
    let start = out.len();
    for side in [-1., 1.] {
        block(
            out,
            [side * 0.061, 0.016, -0.15],
            [0.024, 0.013, 0.005],
            spark,
        );
    }
    if blue || ornate {
        block(out, [0., 0.096, -0.152], [0.016, 0.018, 0.003], spark);
    }
    luminous(&mut out[start..]);
}

// One side of the trap in local space. The tips meet at x=0 on the
// damage tick. A half-turn gives the opposite jaw without reversing faces.
pub(super) fn jaw(out: &mut Vec<Vertex>, ornate: bool) {
    let ivory = if ornate {
        [1., 0.86, 0.62]
    } else {
        [0.87, 0.89, 0.87]
    };
    let root = [0.18, 0.14, 0.22];
    block(out, [0.11, 0.11, 0.], [0.105, 0.11, 0.23], root);
    block(
        out,
        [0.15, 0.28, 0.],
        [0.09, 0.06, 0.218],
        [0.39, 0.32, 0.44],
    );
    for z in [-0.118, 0.118] {
        block(out, [0.145, 0.51, z], [0.066, 0.17, 0.077], ivory);
        block(out, [0.089, 0.767, z], [0.057, 0.087, 0.057], ivory);
        block(out, [0.04, 0.899, z], [0.04, 0.045, 0.038], ivory);
    }
    if ornate {
        let start = out.len();
        block(
            out,
            [0.218, 0.135, 0.],
            [0.016, 0.052, 0.05],
            [0.37, 1., 0.79],
        );
        luminous(&mut out[start..]);
    }
}

pub(super) fn bite(out: &mut Vec<Vertex>, e: &ActorView, ornate: bool) {
    let Some((_, age @ 0..=21)) = e.projectile_sample() else {
        return;
    };
    let t = age as f32;
    let lift = ((t + 1.) / 5.).min(1.).min((22. - t) / 8.);
    let opening = ((8. - t) / 3.).clamp(0., 1.) * 0.47;
    let yaw = match e.form {
        rustcraft_survival::life::Form::Fangs { yaw } => yaw,
        _ => 0,
    };
    let facing = f32::from(yaw) * (TAU / 256.);
    let mut pivot = e.at;
    // Keep the outer edge of the base on the supporting surface.
    pivot[1] += 0.215 * lift * opening.sin();
    for half in [0., PI] {
        let transform = Mat3::from_rotation_y(-facing + half)
            * Mat3::from_diagonal(Vec3::new(1., lift, 1.))
            * Mat3::from_rotation_z(-opening);
        Model::Jaw.append(out, pivot, transform, ornate);
    }
}

fn shaft(out: &mut Vec<Vertex>, start: Vec3, end: Vec3, width: f32, tint: Point) {
    let delta = end - start;
    let length = delta.length();
    if length < 0.001 {
        return;
    }
    let basis = orientation(delta.to_array());
    let first = out.len();
    block(out, [0.; 3], [width, width, length * 0.5], tint);
    for v in &mut out[first..] {
        v.pos = (0.5 * (end + start) + basis * Vec3::from(v.pos)).to_array();
    }
}

/// Draw only the current lock or its short, committed impact. The warden's
/// voice crosses cover but is still depth-tested from the camera.
pub(crate) fn casting(out: &mut Vec<Vertex>, e: &ActorView, tick: u64, ornate: bool) {
    if matches!(
        e.body,
        Body::Creature(Creature::Wither | Creature::Illusioner | Creature::Evoker)
    ) {
        return aura(out, e, tick, ornate);
    }
    let Some((from, to)) = e.beam_line() else {
        return;
    };
    let start = Vec3::from(from);
    let end = Vec3::from(to);
    let ray = end - start;
    if !ray.is_finite() || ray.length_squared() < 0.01 {
        return;
    }
    let basis = orientation(ray.to_array());
    let clock = (tick % 24) as f32 * (TAU / 24.);
    let first = out.len();
    if matches!(e.body, Body::Creature(Creature::Warden)) {
        match e.mob_signal() {
            MobSignal::Draw(pull) => {
                let charge = f32::from(pull) / 20.;
                let at = start + ray.normalize() * 0.48;
                for side in [-1., 1.] {
                    for n in 0..3 {
                        let x = side * (0.085 + n as f32 * 0.055);
                        let y = (n as f32 - 1.) * 0.117;
                        let offset = basis * Vec3::new(x, y, 0.);
                        let heat = charge * 0.65 + (clock + y).sin() * 0.1;
                        block(
                            out,
                            (at + offset).to_array(),
                            [0.032 + 0.032 * charge; 3],
                            [0.08, 0.49 + heat * 0.62, 0.68 + heat * 0.4],
                        );
                    }
                }
            }
            MobSignal::Strike(n) => {
                for i in 0..4 {
                    let travel = (f32::from(n) + 1. - i as f32) / 4.;
                    if !(0.0..=1.0).contains(&travel) {
                        continue;
                    }
                    let center = start + travel * ray;
                    let r = 0.19 + 0.35 * travel;
                    for j in 0..10 {
                        let angle = j as f32 * TAU / 10. + clock;
                        let offset = basis * Vec3::new(angle.cos(), angle.sin(), 0.);
                        let color = if (i + j) % 3 == 0 {
                            [0.76, 1., 0.93]
                        } else {
                            [0.1, 0.76, 0.83]
                        };
                        block(out, (center + r * offset).to_array(), [0.046; 3], color);
                    }
                }
            }
            _ => {}
        }
    } else {
        let charge = match e.mob_signal() {
            MobSignal::Draw(pull) => f32::from(pull) / 20.,
            MobSignal::Strike(0..=1) => 1.2,
            _ => return,
        };
        let radius = 0.028 + charge * 0.05;
        let width = if ornate { 0.013 } else { 0.009 };
        let hot = [0.37 + 0.52 * charge, 0.17, 0.60 - 0.24 * charge];
        shaft(out, start, end, radius, hot);
        for n in 0..12 {
            let t = n as f32 / 12.;
            let angle = clock + t * 2. * TAU;
            let offset = basis * Vec3::new(angle.cos(), angle.sin(), 0.) * (radius * 1.85);
            shaft(
                out,
                start + ray * t + offset,
                start + ray * (t + 0.062) + offset,
                width + charge * 0.008,
                [1., 0.67 + charge * 0.24, 0.66],
            );
        }
    }
    luminous(&mut out[first..]);
}

/// Orbit fragments track the charge countdown or arrow-deflecting
/// second phase. A ritual instead emits matching wisps at both palms.
fn aura(out: &mut Vec<Vertex>, e: &ActorView, tick: u64, ornate: bool) {
    use rustcraft_survival::life::Spell;
    if e.health == 0 {
        return;
    }
    let first = out.len();
    let origin = Vec3::from(e.at);
    let clock = (tick % 40) as f32 * TAU / 40.;
    if matches!(e.body, Body::Creature(Creature::Wither)) {
        let charging = e.form.spawn_ticks() != 0;
        if !charging && e.health > 150 {
            return;
        }
        let rise = if charging {
            (tick % 20) as f32 / 20.
        } else {
            0.
        };
        let span = if charging {
            f32::from(e.form.spawn_ticks()) / 220.
        } else {
            0.
        };
        let count = if ornate { 20 } else { 14 };
        for i in 0..count {
            let p = i as f32 / count as f32;
            let level = (p + rise).fract();
            let a = p * TAU * 2. + clock;
            let wing = 1. - ((level - 0.67) * 5.).abs().min(1.);
            let r = 0.46 + span * 0.82 + 0.38 * wing;
            let at = origin
                + Vec3::new(
                    a.cos() * (r + wing * 0.98),
                    0.15 + 3.36 * level,
                    a.sin() * r,
                );
            let color = if charging {
                [0.32, 0.57, 1.]
            } else {
                [0.47, 0.89, 0.96]
            };
            block(out, at.to_array(), [0.038, 0.051, 0.038], color);
        }
    } else if let (Some(spell), MobSignal::Draw(n)) = (e.spell(), e.mob_signal()) {
        let color = match spell {
            Spell::Summon => [0.48, 0.76, 1.],
            Spell::Fangs => [0.58, 0.47, 0.8],
            Spell::Dye => [1., 0.37, 0.22],
            Spell::Mirror => [0.32, 0.62, 0.94],
            Spell::Blind => [0.28, 0.23, 0.34],
        };
        let rotation = Mat3::from_rotation_y(-e.aim_yaw().unwrap_or(0.));
        let lift = ((f32::from(n) + 1.) / 11.6).min(1.);
        let lift = lift * lift * (3. - 2. * lift);
        for side in [-1., 1.] {
            let hand = Vec3::new(
                side * (0.31 + 0.48 * lift),
                0.58 + (1.02 + 0.0055 * f32::from(n)) * lift,
                -0.18,
            );
            for i in 0..if ornate { 5 } else { 3 } {
                let a = clock * 3. + i as f32 * 2.4;
                let drift = Vec3::new(0.15 * a.sin(), 0.075 * i as f32, 0.15 * a.cos());
                let at = origin + rotation * (hand + drift);
                block(out, at.to_array(), [0.035; 3], color);
            }
        }
    }
    luminous(&mut out[first..]);
}

#[cfg(all(test, feature = "item-studio"))]
mod tests {
    use super::*;

    #[test]
    fn only_live_charging_or_armored_heads_have_a_corona() {
        for ornate in [false, true] {
            for (charge, hp, visible) in [
                (220, 100, true),
                (1, 300, true),
                (0, 300, false),
                (0, 151, false),
                (0, 150, true),
                (0, 1, true),
                (0, 0, false),
            ] {
                let mut e = ActorView::staged(
                    4,
                    [0.; 3],
                    Body::Creature(Creature::Wither),
                    rustcraft_survival::life::Form::Wither {
                        spawn_ticks: charge,
                    },
                );
                e.health = hp;
                let mut out = Vec::new();
                casting(&mut out, &e, 69, ornate);
                assert_eq!(!out.is_empty(), visible);
                assert!(out.iter().all(|v| v.pos[1] > 0.
                    && v.pos[1] < 3.6
                    && v.tile & crate::terrain::BRIGHT != 0));
            }
        }
    }

    #[test]
    fn a_real_arrow_has_no_spell_particles() {
        use rustcraft_survival::life::Spell;
        for (spell, visible) in [
            (None, false),
            (Some(Spell::Mirror), true),
            (Some(Spell::Blind), true),
            (Some(Spell::Dye), false),
        ] {
            let mut e = ActorView::staged(
                4,
                [0.; 3],
                Body::Creature(Creature::Illusioner),
                rustcraft_survival::life::Form::Natural,
            )
            .with_mob_pose(MobSignal::Draw(18), 0., 0., false);
            e.set_spell(spell);
            e.health = 32;
            let mut out = Vec::new();
            casting(&mut out, &e, 69, true);
            assert_eq!(!out.is_empty(), visible);
            if visible {
                assert!(out.iter().any(|v| v.pos[0] < -0.5));
                assert!(out.iter().any(|v| v.pos[0] > 0.5));
            }
        }
    }

    #[test]
    fn jaw_opens_above_ground_meets_at_damage_and_retracts() {
        for ornate in [false, true] {
            let mut trap = ActorView::staged(
                1,
                [0.; 3],
                Body::Shot {
                    kind: ShotKind::Fangs,
                    velocity: [0.; 3],
                },
                rustcraft_survival::life::Form::Fangs { yaw: 0 },
            );
            for t in 0..=22 {
                let mut mesh = vec![];
                draw(&mut mesh, &trap, ornate);
                if t == 22 {
                    assert!(mesh.is_empty());
                    break;
                }
                assert!(mesh.iter().all(|v| v.pos[1] > -1e-5));
                let highest = mesh.iter().map(|v| v.pos[1]).fold(0., f32::max);
                let tip = mesh
                    .iter()
                    .filter(|v| v.pos[1] >= highest - 0.01)
                    .map(|v| v.pos[0].abs())
                    .fold(1., f32::min);
                if t < 8 {
                    assert!(tip > 0.12, "{t} {tip}");
                } else {
                    assert!(tip < 1e-5, "{t} {tip}");
                }
                if t == 5 {
                    // The jaw's local -Z points down the wave, +X/-Z on
                    // the first diagonal. Axis-aligned bites are symmetric.
                    let mut diagonal = trap.clone();
                    diagonal.form = rustcraft_survival::life::Form::Fangs { yaw: 32 };
                    let mut turned = vec![];
                    draw(&mut turned, &diagonal, ornate);
                    assert_eq!(turned.len(), mesh.len());
                    for (orig, angled) in mesh.iter().zip(turned) {
                        let [x, y, z] = orig.pos;
                        let s = std::f32::consts::FRAC_1_SQRT_2;
                        let expected = Vec3::new((x - z) * s, y, (x + z) * s);
                        assert!(expected.distance(Vec3::from(angled.pos)) < 1e-5);
                    }
                }
                if t == 8 {
                    assert!(highest > 0.93);
                }
                if t == 21 {
                    assert!(highest < 0.13);
                }
                trap.stage_bow_step();
            }
        }
    }

    #[test]
    fn beams_start_lit_on_lock_and_sonic_rings_wait_for_release() {
        for ornate in [false, true] {
            for kind in [
                Creature::Guardian,
                Creature::ElderGuardian,
                Creature::Warden,
            ] {
                for (signal, far) in [
                    (MobSignal::Rest, None),
                    (MobSignal::Draw(0), Some(kind != Creature::Warden)),
                    (MobSignal::Draw(19), Some(kind != Creature::Warden)),
                    (MobSignal::Strike(0), Some(kind != Creature::Warden)),
                    (
                        MobSignal::Strike(3),
                        (kind == Creature::Warden).then_some(true),
                    ),
                ] {
                    let mut mesh = vec![];
                    let mut e = ActorView::staged(
                        5,
                        [0.; 3],
                        Body::Creature(kind),
                        rustcraft_survival::life::Form::Natural,
                    )
                    .with_mob_pose(signal, 0., 0., false);
                    e.set_beam_length(10.);
                    casting(&mut mesh, &e, 67, ornate);
                    assert_eq!(mesh.is_empty(), far.is_none());
                    if let Some(far) = far {
                        assert_eq!(mesh.iter().any(|v| v.pos[2] < -9.9), far);
                        assert!(mesh.iter().all(|v| v.tile & crate::terrain::BRIGHT != 0));
                    }
                }
            }
        }
    }
}
