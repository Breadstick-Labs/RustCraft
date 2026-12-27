//! Armadillo posture is authoritative. A single local clock smooths the
//! visible tuck, a brief interruption to look out, and the slower return.
use super::*;

const SHUT: u8 = 30;
const PEEK: u8 = 50;

fn reach(beat: u8) -> f32 {
    if beat <= SHUT {
        return f32::from(beat) / f32::from(SHUT);
    }
    let t = f32::from(beat - SHUT);
    1. + (t / 9.).min((50. - t) / 11.).min(1.)
}

impl Motion {
    pub(super) fn shell(
        &mut self,
        instance: &mut Instance,
        e: &ActorView,
        prior: Option<(&Self, Gaze)>,
        dt: u8,
    ) -> u32 {
        use rustcraft_survival::life::form::Roll;
        let posture = e.form.armor().roll;
        // A fresh observer sees a closed shell immediately. Never play a
        // phantom roll on load, or restart a peek on each repeated sample.
        let was = prior.map_or(
            if matches!(posture, Roll::Closed | Roll::Opening) {
                SHUT
            } else {
                0
            },
            |(_, g)| g.beat,
        );
        let next = match posture {
            Roll::Closing => was.min(SHUT).saturating_add(dt * 3).min(SHUT),
            Roll::Closed if was > SHUT => {
                if was + dt >= SHUT + PEEK {
                    SHUT
                } else {
                    was + dt
                }
            }
            Roll::Closed if e.form.armor().peeking && e.health != 0 => SHUT + dt,
            Roll::Closed => SHUT,
            Roll::Opening => was.min(SHUT).saturating_sub(dt),
            Roll::Open => was.min(SHUT).saturating_sub(dt * 6),
        };
        self.gaze.as_mut().expect("sampled shell").beat = next;
        if was == 0 && next == 0 {
            return 0;
        }
        instance.look[3] = reach(was);
        instance.stride = reach(next);
        1
    }
}

#[test]
fn tucking_is_reversible_and_the_peek_survives_the_short_event() {
    use rustcraft_survival::life::Creature::Armadillo;
    for body in [Body::Creature(Armadillo), Body::Young(Armadillo)] {
        let mut life = crate::avatars::Cast::default();
        life.entity([0.; 3], body, 12);
        let mut e = life.entities.pop().unwrap();
        let mut prior = None;
        for (tick, flags, expected) in [
            (0, 0, 0.),
            (1, 1, 0.1),
            (1, 1, 0.1),
            (5, 1, 0.5),
            (10, 1, 1.),
            (12, 2, 1.),
            (13, 6, 1. + 1. / 9.),
            (20, 6, 1. + 8. / 9.),
            (25, 2, 2.),
            (30, 2, 2.),
            (38, 2, 2.),
            (46, 2, 2.),
            (51, 2, 2.),
            (57, 2, 1. + 5. / 11.),
            (62, 2, 1.),
            (63, 3, 29. / 30.),
            (70, 3, 22. / 30.),
            (71, 2, 1.),
            (72, 0, 0.8),
            (76, 0, 0.),
            (102, 2, 1.),
            (131, 0, 0.),
        ] {
            use rustcraft_survival::life::form::{self, Roll};
            let roll = match flags {
                1 => Roll::Closing,
                2 | 6 => Roll::Closed,
                3 => Roll::Opening,
                _ => Roll::Open,
            };
            e.form = rustcraft_survival::life::Form::Armadillo(form::Armadillo {
                roll,
                peeking: flags == 6,
                ..Default::default()
            });
            let (mut m, mut i) = Motion::sample(prior, e.at, 12, tick, 131);
            m.watch(&mut i, prior.as_ref(), &e, tick);
            assert_eq!(
                i.lighting >> 26 & 1,
                u32::from(matches!(body, Body::Young(_)))
            );
            assert!((i.stride - expected).abs() < 0.0001, "{tick} {}", i.stride);
            prior = Some(m);
        }
    }
}
