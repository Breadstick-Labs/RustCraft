//! Stalking, running, defending and settling to sleep share the same rig.
use super::*;

impl Motion {
    // A pose transition is local to the visible copy. A first sample or a
    // teleport starts settled. Duplicate snapshots must not advance the blend.
    pub(super) fn feline(
        &mut self,
        instance: &mut Instance,
        e: &ActorView,
        prior: Option<Gaze>,
        elapsed: u8,
        tick: u64,
    ) {
        use rustcraft_survival::life::FelinePose::{Hiss, Lying, Relax};
        let pose = e.feline_pose();
        let to = pose as u8;
        let gaze = self.gaze.as_mut().expect("sampled neck");
        let last = prior.unwrap_or(*gaze);
        let (from, weight) = match prior {
            None => (to, 15),
            Some(g) if g.beat & 7 == to => (g.fuse, g.beat >> 3),
            Some(g) if g.fuse == to => (g.beat & 7, 15 - (g.beat >> 3)),
            Some(g) => (if g.beat >> 3 < 8 { g.fuse } else { g.beat & 7 }, 0),
        };
        let rate = match pose {
            Relax | Lying => 2,
            Hiss => 8,
            _ => 5,
        };
        let end = (weight + rate * elapsed).min(15);
        gaze.beat = to | end << 3;
        gaze.fuse = from;
        // Use four bits each for leg motion and pose weight. Keep both neck
        // axes at full precision and the gait phase independent of the clock.
        let sample = |g: Gaze, amount: u8| {
            let pace = (g.pace * 15.).round() as u32;
            (g.pack() as u32 & 0xffff | pace << 16 | u32::from(amount) << 20) as f32
        };
        instance.look[1] = sample(last, weight);
        instance.look[2] = sample(*gaze, end);
        let clock = tick.wrapping_add(e.id) as u32 & 15;
        instance.lighting |= u32::from(matches!(e.body, Body::Young(_))) << 13
            | u32::from(from) << 22
            | u32::from(to) << 25
            | clock << 28;
    }
}

#[test]
fn feline_blends_keep_neck_precision_through_reversals_and_skipped_ticks() {
    use rustcraft_survival::life::{
        Creature::{Cat, Ocelot},
        FelinePose::*,
        MobSignal,
    };
    for body in [
        Body::Creature(Cat),
        Body::Young(Cat),
        Body::Creature(Ocelot),
        Body::Young(Ocelot),
    ] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 10);
        let mut e = life
            .entities
            .pop()
            .unwrap()
            .with_mob_pose(MobSignal::Rest, 0.33, -0.15, false);
        let mut before = None;
        for (tick, pose, from, start, end) in [
            (0, Idle, Idle, 15, 15),
            (1, Stalk, Idle, 0, 5),
            (1, Stalk, Idle, 5, 5),
            (2, Idle, Stalk, 10, 15),
            (5, Sprint, Idle, 0, 15),
            (6, Relax, Sprint, 0, 2),
            (13, Relax, Sprint, 2, 15),
            (17, Lying, Relax, 0, 8),
            (19, Relax, Lying, 7, 11),
            (40, Hiss, Hiss, 15, 15),
        ] {
            e = e.with_feline_pose(pose);
            let (mut m, mut i) = Motion::sample(before, e.at, 10, tick, 131);
            m.watch(&mut i, before.as_ref(), &e, tick);
            assert_eq!((i.lighting >> 22) & 7, from as u32);
            assert_eq!((i.lighting >> 25) & 7, pose as u32);
            assert_eq!(i.lighting & 8192 != 0, matches!(e.body, Body::Young(_)));
            for (sample, weight) in [(i.look[1], start), (i.look[2], end)] {
                assert_eq!(sample as u32 >> 20, weight);
                assert_eq!(sample as u32 & 65535, m.gaze.unwrap().pack() as u32 & 65535);
            }
            before = Some(m);
        }
    }
}
