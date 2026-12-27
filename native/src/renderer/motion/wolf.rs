//! A wet coat and an interested tilt can coincide with aiming or walking.
//! Keep the shake on the simulation clock so it survives a new observer.
use super::*;

impl Gaze {
    fn wolf(self) -> f32 {
        // Four bits each for gait strength and head roll. The other 16
        // bits retain the shared gaze precision, all exact in one f32.
        // A snap takes priority over a tilt. Its sign is independent of
        // the gaze, so an observer can interpolate across both edges.
        let bits = (self.pack() as u32 & 65535
            | ((self.pace * 15.).round() as u32) << 16
            | u32::from(self.beat & 15) << 20) as f32;
        if self.beat > 15 { -bits } else { bits }
    }
}

impl Motion {
    pub(super) fn wolf(
        &mut self,
        instance: &mut Instance,
        e: &ActorView,
        prior: Option<(&Self, Gaze)>,
        dt: u8,
        clock: u32,
    ) {
        let target = if e.wolf_begging() { 15 } else { 0 };
        let now = self.gaze.as_mut().expect("sampled wolf");
        now.beat = target;
        let mut last = prior.map_or(*now, |(_, g)| g);
        let tilt = if last.beat > 15 { 0 } else { last.beat };
        now.beat = match e.mob_signal() {
            rustcraft_survival::life::MobSignal::Strike(t @ 0..=7) => 16 | (15 - t * 2),
            _ => target.clamp(tilt.saturating_sub(dt * 3), tilt + dt * 3),
        };
        if prior.is_none() {
            last = *now;
        }
        instance.look[1] = last.wolf();
        instance.look[2] = now.wolf();

        let mood = if e.wolf_angry() {
            1
        } else if e.bonded() {
            2 + u32::from(e.health.min(40)) / 2
        } else {
            0
        };
        let phase = if e.wolf_wet() {
            instance.lighting |= 1 << 13;
            e.wolf_shake().map_or(0, |t| 1 + u32::from(t))
        } else {
            clock
        };
        // 42 wet phases x 23 brush positions fit in the ten gesture bits.
        instance.lighting |= (phase * 23 + mood) << 22;
    }
}

#[test]
fn wolf_shake_survives_reload_and_head_roll_eases_without_altering_the_gaze() {
    use rustcraft_survival::life::Creature::Wolf;
    for body in [Body::Creature(Wolf), Body::Young(Wolf)] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 40);
        let mut e = life.entities.pop().unwrap();
        e = e.with_companion_pose(true, false);
        let mut prior = None;
        for (tick, begging, shake, from, to) in [
            (0, false, None, 0, 0),
            (1, true, Some(0), 0, 3),
            (1, true, Some(0), 3, 3),
            (5, true, Some(4), 3, 15),
            (7, false, Some(6), 15, 9),
            (12, false, Some(11), 9, 0),
            (41, true, Some(40), 15, 15),
        ] {
            e = e.with_wolf_pose(true, shake, false, begging);
            let (mut m, mut i) = Motion::sample(prior, e.at, 40, tick, 131);
            let base = i.lighting;
            m.watch(&mut i, prior.as_ref(), &e, tick);
            for (sample, roll) in [(i.look[1], from), (i.look[2], to)] {
                assert_eq!(sample as u32 >> 20, roll);
                assert_eq!(sample as u32 & 65535, 0x7f7f);
            }
            assert_eq!(i.lighting & ((1 << 22) - 1), base | (1 << 13));
            assert_eq!(
                i.lighting >> 22,
                shake.map_or(0, |n| 1 + u32::from(n)) * 23 + 22
            );
            prior = Some(m);
        }
        for (bond, angry, health, mood) in [
            (true, false, 6, 5),
            (false, true, 8, 1),
            (false, false, 8, 0),
        ] {
            e = e
                .with_companion_pose(bond, false)
                .with_wolf_pose(false, None, angry, false);
            e.health = health;
            let (mut m, mut i) = Motion::sample(None, e.at, health, 50, 131);
            m.watch(&mut i, None, &e, 50);
            assert_eq!((i.lighting >> 22) % 23, mood);
            assert_eq!(i.lighting & (1 << 13), 0);
        }
    }
}

#[test]
fn the_bite_uses_the_public_strike_age_and_releases_the_muzzle() {
    use rustcraft_survival::life::{Creature::Wolf, MobSignal::*};
    for body in [Body::Creature(Wolf), Body::Young(Wolf)] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 8);
        let mut e = life
            .entities
            .pop()
            .unwrap()
            .with_wolf_pose(false, None, true, false);
        let mut prior = None;
        let mut last = None;
        for tick in [0, 1, 2, 3, 3, 6, 8, 9] {
            let cue = match tick {
                1..=8 => Strike(tick as u8 - 1),
                _ => Rest,
            };
            e = e.with_mob_pose(cue, 0., 0., false);
            let (mut m, mut i) = Motion::sample(prior, e.at, 8, tick, 131);
            m.watch(&mut i, prior.as_ref(), &e, tick);
            let active = matches!(cue, Strike(_));
            let value = i.look[2];
            assert_eq!(i.look[1], last.unwrap_or(value));
            assert_eq!(value < 0., active);
            assert_eq!(value.abs() as u32 & 65535, 0x7f7f);
            assert_eq!(
                value.abs() as u32 >> 20,
                if active { 17 - 2 * tick as u32 } else { 0 }
            );
            prior = Some(m);
            last = Some(value);
        }
    }
}
