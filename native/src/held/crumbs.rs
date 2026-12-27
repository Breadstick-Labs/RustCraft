//! Active bites follow the current serving pose. The final burst follows a
//! confirmed meal. Replaying a frame never accumulates particles.
mod finish;
pub(crate) use finish::{Burst, Observed, Serving};

use super::{Quat, Stack, Vec3, Vertex};
use crate::{avatars, item_art};
use rustcraft_survival::life::{consumable_stack, meal_ticks};

// Sample the actual food sprite, skipping clear pixels. A stride coprime to
// the number of pixels visits the whole tile even for a thin slice of food.
fn sample(stack: Stack, seed: u32) -> Option<[f32; 3]> {
    let [x, y] = item_art::sprite_origin(stack);
    let sheet = item_art::sprite_sheet();
    for i in 0..256 {
        let p = (seed + 37 * i) % 256;
        let [r, g, b, a] = sheet[(x + p % 16, y + p / 16)].0;
        if a > 127 {
            return Some([r, g, b].map(|c| f32::from(c) / 255.));
        }
    }
    None
}

fn solid(stack: Stack) -> bool {
    !matches!(stack.id, 335 | 373 | 620 | 677) && consumable_stack(stack)
}

pub(super) fn append(
    out: &mut Vec<Vertex>,
    stack: Stack,
    progress: f32,
    mouth: Vec3,
    facing: Quat,
    size: f32,
) {
    if !(0.25..1.).contains(&progress) || !solid(stack) {
        return;
    }
    // Five small fragments every four ticks. The short kelp animation starts
    // after four ticks, regular foods after eight.
    let phase = progress * meal_ticks(stack.id) as f32 / 4.;
    let age = phase.fract();
    for i in 0..5 {
        let seed = u32::from(stack.id) + 73 * phase as u32 + 53 * i;
        let Some(color) = sample(stack, seed) else {
            continue;
        };
        let lane = (i as f32 - 2.) * 0.5;
        let speed = (seed % 7) as f32 / 6.;
        let offset = Vec3::new(
            lane * (1.3 + 3.6 * age),
            speed - 0.5 + (3. + 2. * speed) * age - 7. * age * age,
            (speed - 0.5) * (0.5 + age),
        );
        let center = mouth + facing * offset * size;
        let half = size * (0.13 + 0.07 * speed) * (1. - age * age);
        avatars::cuboid(
            out,
            center.to_array(),
            4. * (speed + age),
            [0.; 3],
            [half, 0.8 * half, half],
            color,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::held::{Equip, arm_angles, attach};
    use glam::Vec2;

    const BURST: usize = 5 * 36;

    #[test]
    fn only_solid_meals_emit_after_the_first_quarter() {
        let draw = |stack: Stack, tick: u64| {
            let mut out = vec![];
            let t = tick as f32 / meal_ticks(stack.id) as f32;
            append(&mut out, stack, t, Vec3::ZERO, Quat::IDENTITY, 1.);
            out
        };
        for def in rustcraft_survival::ITEMS {
            let stack = Stack::one(def.id);
            if !consumable_stack(stack) {
                continue;
            }
            let duration = meal_ticks(def.id);
            for tick in 0..=duration {
                let out = draw(stack, tick);
                let solid = !matches!(def.id, 335 | 373 | 620 | 677);
                let active = solid && (duration / 4..duration).contains(&tick);
                assert_eq!(
                    out.len(),
                    if active { BURST } else { 0 },
                    "{stack:?} {tick}"
                );
                assert!(out.iter().all(|v| {
                    v.tile == u32::MAX
                        && Vec3::from(v.pos).is_finite()
                        && v.color.iter().all(|c| (0.0..=1.0).contains(c))
                }));
            }
        }
        let bread = Stack::one(297);
        let points = |t| {
            draw(bread, t)
                .into_iter()
                .map(|v| v.pos)
                .collect::<Vec<_>>()
        };
        let snapshot = points(8);
        assert_eq!(snapshot, points(8));
        assert_ne!(snapshot, points(9));
        assert_ne!(snapshot, points(12));
        assert!(draw(Stack::one(281), 16).is_empty());
        // A secret effect must not change the public appearance.
        let colors = |meta| {
            draw(
                Stack {
                    meta,
                    ..Stack::one(682)
                },
                16,
            )
            .into_iter()
            .map(|v| v.color)
            .collect::<Vec<_>>()
        };
        assert_eq!(colors(0), colors(6));
    }

    #[test]
    fn hand_and_observer_see_the_same_food_and_stop_together() {
        for id in [260, 297, 656, 682, 720] {
            let stack = Stack::one(id);
            let hand = Equip::default().view(Some(stack), None, 0., Vec2::ZERO, 16. / 9., None);
            let mut peer = rustcraft_net::Peer {
                session: 0,
                epoch: 0,
                gesture: Default::default(),
                held: Some(stack),
                feet: [3., 19., -1.],
                armor: [0; 4],
                yaw: 0.8,
                pitch: 0.,
                swing: 0,
                weapon_pose: None,
                offhand_spear: None,
                sneak: true,
                name: String::new(),
                skin: None,
            };
            let mut rest = vec![];
            hand.vertices(&mut rest);
            let mut first = vec![];
            hand.eating(id, 0.5).vertices(&mut first);
            peer.gesture.meal_tick = Some(16);
            let mut other = vec![];
            let body = Quat::from_rotation_y(-peer.yaw);
            let render = |out: &mut Vec<Vertex>, p: &rustcraft_net::Peer| {
                attach(out, p, body, arm_angles(p, 0.).0, 2.);
            };
            render(&mut other, &peer);
            assert_eq!(first.len(), rest.len() + BURST);
            assert_eq!(other.len(), first.len());
            for (a, b) in first[rest.len()..].iter().zip(&other[rest.len()..]) {
                assert_eq!(a.color, b.color);
                let local = body.inverse() * (Vec3::from(b.pos) - Vec3::from(peer.feet));
                assert!(local.z < -0.36 && (1.1..1.42).contains(&local.y));
                assert!(a.pos[1] < -2. && a.pos[2] < -3.);
            }
            first.clear();
            hand.eating(335, 0.5).vertices(&mut first);
            peer.gesture.meal_tick = None;
            other.clear();
            render(&mut other, &peer);
            assert_eq!(first.len(), rest.len());
            assert_eq!(other.len(), rest.len());
        }
    }
}
