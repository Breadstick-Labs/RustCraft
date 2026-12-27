//! Share the same *pose* across the aviary, the wild and a rider's
//! shoulder. None of the motion between two snapshots changes the collider.
use super::*;

impl Motion {
    pub(super) fn parrot(
        &mut self,
        instance: &mut Instance,
        e: &ActorView,
        prior: Option<Gaze>,
        elapsed: u8,
        tick: u64,
    ) {
        let gaze = self.gaze.as_mut().expect("sampled neck");
        let last = prior.unwrap_or(*gaze);
        let dance = e.parrot_dancing();
        let rest = !dance && (e.seated() || e.parrot_shoulder().is_some());
        let fly = !rest && !dance && e.parrot_flying();
        let blend = |old: u8, span: u8, active: bool, up: u8, down: u8| {
            if prior.is_none() {
                if active { span } else { 0 }
            } else if active {
                (old + elapsed * up).min(span)
            } else {
                old.saturating_sub(elapsed * down)
            }
        };
        // Resolve a full stroke in one airborne tick. The bird folds its
        // wings over four ticks after landing. A dance leaves both feet down.
        let wing = blend(last.beat & 7, 7, fly, 7, 2);
        let music = blend(last.beat >> 3, 3, dance, 1, 1);
        gaze.beat = wing | music << 3;
        gaze.fuse = blend(last.fuse, 3, rest, 1, 1);
        if rest || fly || dance {
            gaze.pace = 0.;
        }
        let pack = |g: Gaze| {
            let legs = (g.pace * 7.).round() as u32;
            (g.pack() as u32 & 65535 | legs << 16 | u32::from(g.beat) << 19) as f32
        };
        let from = prior.unwrap_or(*gaze);
        instance.look[1] = pack(from);
        instance.look[2] = pack(*gaze);
        let time = tick.wrapping_add(e.id.wrapping_mul(7)) as u32 & 63;
        let calling = e.parrot_imitation().is_some() || e.pet_meal_age().is_some();
        instance.lighting |= u32::from(calling) << 13
            | u32::from(from.fuse) << 22
            | u32::from(gaze.fuse) << 24
            | time << 26;
    }
}

#[test]
fn bank_and_fold_do_not_restart_when_the_view_is_resampled() {
    use rustcraft_survival::life::{Creature::Parrot, MobSignal, ParrotCall};
    let mut l = crate::avatars::Cast::default();
    l.entity([0.; 3], Body::Creature(Parrot), 6);
    let base = l.entities.pop().unwrap();
    let mut prior = None;
    for (tick, flying, dancing, left, wing, music, sitting) in [
        (1, true, false, None, 7, 0, 0),
        (1, false, false, None, 7, 0, 0),
        (2, false, false, None, 5, 0, 0),
        (4, false, true, None, 1, 2, 0),
        (5, false, true, None, 0, 3, 0),
        (8, false, false, Some(true), 0, 0, 3),
        (9, true, false, None, 7, 0, 2),
        (10, true, false, None, 7, 0, 1),
        (21, false, false, Some(false), 0, 0, 3),
    ] {
        let mut e = base
            .clone()
            .with_mob_pose(MobSignal::Rest, 0.37, -0.23, false)
            .with_parrot_pose(dancing, left, left.map(|_| ParrotCall::EnderDragon));
        if flying {
            e = e.with_parrot_flight();
        }
        let (mut motion, mut i) = Motion::sample(prior, e.at, 6, tick, 159);
        motion.watch(&mut i, prior.as_ref(), &e, tick);
        let bits = i.look[2] as u32;
        assert_eq!((bits >> 19) & 7, wing, "{tick}");
        assert_eq!(bits >> 22, music);
        assert_eq!(i.lighting >> 24 & 3, sitting);
        assert_eq!(i.lighting >> 13 & 1, u32::from(left.is_some()));
        assert_eq!(i.lighting & 511, 159);
        if tick == 21 {
            assert_eq!(i.look[1], i.look[2]);
        }
        prior = Some(motion);
    }
}
