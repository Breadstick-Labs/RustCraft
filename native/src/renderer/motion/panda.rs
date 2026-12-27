//! Use the unused low rest timers on gait 13. Foxes use the far end,
//! boars never set a timer at rest. Both looks keep the same mesh.
use super::*;
use rustcraft_survival::life::PandaPose;

impl Motion {
    pub(super) fn panda(
        &mut self,
        instance: &mut Instance,
        e: &ActorView,
        prior: Option<Gaze>,
        elapsed: u8,
    ) -> u32 {
        let Some(pose) = e.panda_pose() else { return 0 };
        let mode = match pose {
            PandaPose::OnBack => 2,
            PandaPose::Hiding => 6,
            PandaPose::Rolling(n) => {
                self.panda_phase(instance, prior, elapsed, 1 + 2 * n, 2, 32);
                4
            }
            PandaPose::Sneezing(n) => {
                self.panda_phase(instance, prior, elapsed, 33 + 4 * n, 4, 53);
                8
            }
        };
        instance.lighting |= mode << 17;
        13
    }

    fn panda_phase(
        &mut self,
        instance: &mut Instance,
        prior: Option<Gaze>,
        elapsed: u8,
        base: u8,
        span: u8,
        limit: u8,
    ) {
        let start = if limit == 32 { 1 } else { 33 };
        let from = prior.map_or(base, |g| g.beat);
        let (prev, next) = if (start..=limit).contains(&from) && from < base + span {
            (
                from,
                (from.saturating_add(elapsed)).clamp(base, (base + span - 1).min(limit)),
            )
        } else {
            (base, base)
        };
        let phase = |n: u8| f32::from(n - start) / f32::from(limit - start);
        self.gaze.as_mut().expect("sampled panda").beat = next;
        instance.look[3] = phase(prev);
        instance.stride = phase(next);
    }
}

#[test]
fn panda_motion_tracks_the_host_and_clears_on_waking() {
    use rustcraft_survival::life::{MobSignal::Rest, PandaPose::*};
    for body in [
        Body::Creature(Creature::Panda),
        Body::Young(Creature::Panda),
    ] {
        let mut l = crate::avatars::Cast::default();
        l.entity([0.; 3], body, 20);
        let actor = l.entities.pop().unwrap();
        let mut prior = None;
        for (t, (pose, mode)) in [
            (Some(OnBack), 2),
            (Some(Hiding), 6),
            (Some(Sneezing(2)), 8),
            (Some(Rolling(0)), 4),
            (Some(Rolling(0)), 4),
            (Some(Rolling(3)), 4),
            (Some(Rolling(15)), 4),
            (Some(Rolling(15)), 4),
            (None, 0),
        ]
        .into_iter()
        .enumerate()
        {
            let mut save =
                serde_json::to_value(actor.clone().with_mob_pose(Rest, 0., 0., false)).unwrap();
            if let Some(pose) = pose {
                save["pose"]["posture"] = serde_json::json!({"Panda":pose});
            }
            let e: ActorView = serde_json::from_value(save).unwrap();
            assert!(e.valid_pose());
            let (mut motion, mut i) = Motion::sample(prior, e.at, 10, t as u64, 141);
            i.react(&e);
            motion.watch(&mut i, prior.as_ref(), &e, t as u64);
            assert_eq!(
                i.lighting >> 26 & 1,
                u32::from(matches!(body, Body::Young(_)))
            );
            assert_eq!(i.lighting >> 22 & 15, if mode == 0 { 0 } else { 13 });
            assert_eq!(i.lighting >> 17 & 31, mode);
            if mode == 4 {
                assert!(i.look[3] <= i.stride && i.stride <= 1.);
                if t == 7 {
                    assert_eq!(i.stride, 1.);
                }
            }
            prior = Some(motion);
        }
    }
}
