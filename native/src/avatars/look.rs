//! Render-only neck movement. Aim and camera angles stay on the player.
use rustcraft_net::Peer;
use std::f32::consts::{PI, TAU};

#[derive(Default)]
pub(crate) struct Look {
    head: f32,
    body: f32,
    tick: Option<u64>,
    last_turn: u64,
}

impl Look {
    pub fn sample(&mut self, peer: &Peer, moving: bool, tick: u64) -> f32 {
        const FREE: f32 = 50_f32.to_radians();
        const LIMIT: f32 = 75_f32.to_radians();
        let head = peer.yaw.rem_euclid(TAU);
        let elapsed = self.tick.replace(tick).and_then(|t| tick.checked_sub(t));
        // Start aligned on arrival, a clock reset or a long gap in snapshots.
        let Some(steps @ 0..=20) = elapsed else {
            self.head = head;
            self.last_turn = tick;
            self.body = head;
            return head;
        };
        let using_hands = peer.swing > 0
            || peer.weapon_pose.is_some()
            || peer.offhand.is_some_and(|s| s.pose.is_some())
            || peer.gesture.meal_tick.is_some();
        if head != self.head || moving || using_hands {
            self.last_turn = tick;
        }
        self.head = head;

        // Turn the shoulders to walk, strike or lift an item. Otherwise
        // let a glance return freely, then ease back to neutral at rest.
        let free = if moving || using_hands {
            0.
        } else {
            let idle = tick - self.last_turn;
            FREE * (1. - idle.saturating_sub(6) as f32 / 8.).max(0.)
        };
        let delta = (head - self.body + PI).rem_euclid(TAU) - PI;
        let excess = delta - delta.clamp(-free, free);
        // Follow the shortest arc on the 20 Hz simulation clock, even if
        // network snapshots arrive in batches or an update repeats a tick.
        let retain = if using_hands { 0.4_f32 } else { 0.7_f32 };
        let turn = excess * (1. - retain.powi(steps as i32));
        self.body = (head - (delta - turn).clamp(-LIMIT, LIMIT)).rem_euclid(TAU);
        self.body
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avatars::{append_peer, append_standing};
    use rustcraft_survival::Stack;

    fn player() -> Peer {
        Peer {
            session: 0,
            epoch: 0,
            gesture: Default::default(),
            name: "Guest".to_owned(),
            skin: None,
            feet: [1., 64., -2.],
            swing: 0,
            sneak: false,
            pitch: 0.,
            yaw: 0.,
            held: None,
            offhand: None,
            weapon_pose: None,
            armor: [0; 4],
        }
    }

    fn degrees(a: f32, b: f32) -> f32 {
        ((a - b + PI).rem_euclid(TAU) - PI).to_degrees()
    }

    #[test]
    fn a_level_glide_and_a_low_landing_keep_the_head_below_the_ceiling() {
        let mut peer = player();
        for (gliding, crawling) in [(true, false), (false, true), (false, false)] {
            peer.gesture.gliding = gliding;
            peer.gesture.crawling = crawling;
            peer.armor[1] = if gliding { 842 } else { 0 };
            let mut mesh = Vec::new();
            let ([face, ..], _) =
                crate::avatars::append_explorer(&mut mesh, &peer, 2, 0., 0., None, None);
            assert!(!face.is_empty());
            let height = if gliding || crawling {
                0.0..1.0
            } else {
                1.0..2.0
            };
            for vertex in &mesh[face] {
                assert!(height.contains(&(vertex.pos[1] - peer.feet[1])));
            }
        }
    }

    #[test]
    fn a_prone_helmet_stays_aligned_with_the_face_during_pitch_changes() {
        let mut peer = player();
        peer.armor[0] = 310;
        peer.yaw = 0.3;
        for gliding in [false, true] {
            peer.gesture.gliding = gliding;
            peer.gesture.crawling = !gliding;
            peer.armor[1] = if gliding { 842 } else { 0 };
            for pitch in [-0.8, 0., 0.75] {
                peer.pitch = pitch;
                let mut mesh = Vec::new();
                let ([face, helmet, ..], _) =
                    crate::avatars::append_explorer(&mut mesh, &peer, 2, 0., 0., None, None);
                let center = |range: std::ops::Range<usize>| {
                    mesh[range.clone()]
                        .iter()
                        .map(|v| glam::Vec3::from(v.pos))
                        .sum::<glam::Vec3>()
                        / range.len() as f32
                };
                // The cap is the first box in the helmet, 3.6 skin
                // texels above the center of the face in the head frame.
                let gap = center(face).distance(center(helmet.start..helmet.start + 36));
                assert!((gap - 3.6 * (1.8 / 32.)).abs() < 0.001);
            }
        }
    }

    #[test]
    fn slow_glances_return_freely_and_turns_follow_across_both_seams() {
        for sign in [-1., 1.] {
            let mut p = player();
            let mut look = Look::default();
            let start = (-sign * 20_f32.to_radians()).rem_euclid(TAU);
            p.yaw = start;
            let mut previous = look.sample(&p, false, 0);
            for (step, angle) in (1..=40).chain((0..40).rev()).chain(1..=130).enumerate() {
                p.yaw = (start + sign * (angle as f32).to_radians()).rem_euclid(TAU);
                let body = look.sample(&p, false, step as u64 + 1);
                if angle <= 50 {
                    assert!(degrees(body, start).abs() < 0.01);
                } else {
                    let advance = sign * degrees(body, previous);
                    assert!((0.01..=1.01).contains(&advance));
                    assert!((49.9..53.).contains(&(sign * degrees(p.yaw, body))));
                }
                previous = body;
            }
        }
    }

    #[test]
    fn torso_settles_after_a_pause_and_turns_sooner_for_motion_or_use() {
        let mut p = player();
        let mut look = Look::default();
        look.sample(&p, false, 1);
        p.yaw = 40_f32.to_radians();
        for tick in 2..=8 {
            assert!(look.sample(&p, false, tick).sin().abs() < 0.0001);
        }
        let mut previous = 0.;
        for tick in 9..=28 {
            let body = look.sample(&p, false, tick);
            assert!((-0.01..7.).contains(&degrees(body, previous)));
            previous = body;
        }
        assert!(degrees(previous, p.yaw).abs() < 0.5);
        p.yaw = 0.;
        let moving = look.sample(&p, true, 29);
        assert!((20.0..32.0).contains(&moving.to_degrees()));
        p.gesture.meal_tick = Some(1);
        for tick in 30..=34 {
            look.sample(&p, false, tick);
        }
        assert!(degrees(look.body, p.yaw).abs() < 0.5);
    }

    #[test]
    fn abrupt_turns_are_bounded_and_network_repeats_do_not_advance_them() {
        let mut p = player();
        let mut look = Look::default();
        look.sample(&p, false, 1);
        p.yaw = 170_f32.to_radians();
        let body = look.sample(&p, false, 2);
        assert!((74.9..75.1).contains(&degrees(p.yaw, body)));
        for _ in 0..8 {
            assert!(degrees(look.sample(&p, true, 2), body).abs() < 0.001);
        }
        let gap = degrees(p.yaw, look.sample(&p, true, 5));
        assert!((25.0..26.0).contains(&gap));
        p.yaw = 1.;
        assert_eq!(look.sample(&p, false, 100), p.yaw);
        p.yaw = 2.;
        assert_eq!(look.sample(&p, false, 0), p.yaw);
    }

    #[test]
    fn helmet_tracks_the_face_while_armor_and_held_item_follow_the_shoulders() {
        let mut p = player();
        p.pitch = 0.43;
        p.sneak = true;
        let body = 0.4;
        for helmet in [false, true] {
            p.yaw = 1.2;
            p.armor = if helmet {
                [310, 0, 0, 0]
            } else {
                [0, 311, 312, 313]
            };
            p.held = (!helmet).then(|| Stack::one(278));
            let mut mesh = vec![];
            let mut aligned = vec![];
            let mut turned = vec![];
            append_standing(&mut mesh, &p, 2, 0.2, body);
            append_peer(&mut aligned, &p, 2, 0.2);
            p.yaw = body;
            append_peer(&mut turned, &p, 2, 0.2);

            // Six skin boxes, each with a second layer. The helmet-only
            // case isolates its plates from the chest, legs, boots and grip.
            assert!(mesh.len() > 6 * 72);
            assert_eq!(mesh.len(), aligned.len());
            assert_eq!(mesh.len(), turned.len());
            for (i, v) in mesh.iter().enumerate() {
                let head = i < 72 || (helmet && i >= 6 * 72);
                let expected = if head { &aligned } else { &turned };
                assert_eq!(v.pos, expected[i].pos);
            }
            assert_ne!(mesh[0].pos, turned[0].pos);
            assert_ne!(mesh[72].pos, aligned[72].pos);
        }
    }
}
