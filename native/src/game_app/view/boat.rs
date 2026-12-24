//! The rendered heading, rather than packet arrival or the next physics
//! tick, carries the local rider's gaze. Commands still send world yaw.
use rustcraft_survival::life::Ride;
use std::f32::consts::TAU;

#[derive(Default)]
pub(in crate::game_app) struct BoatLook(Option<(u64, f32)>);

const LIMIT: f32 = 105_f32.to_radians();

fn relative(yaw: f32, heading: f32) -> f32 {
    let delta = yaw - heading;
    delta.sin().atan2(delta.cos()).clamp(-LIMIT, LIMIT)
}

impl BoatLook {
    pub(in crate::game_app) fn turn(&self, yaw: f32, delta: f32) -> f32 {
        // Clamp before wrapping so a large mouse delta cannot cross the
        // blind arc and snap the rider to the other shoulder.
        self.0
            .map_or(yaw + delta, |(_, heading)| {
                heading + (relative(yaw, heading) + delta).clamp(-LIMIT, LIMIT)
            })
            .rem_euclid(TAU)
    }

    pub(super) fn sample(&mut self, mount: Option<Ride>, heading: Option<f32>, yaw: &mut f32) {
        let (Some(Ride::Craft(ticket)), Some(next)) = (mount, heading) else {
            self.0 = None;
            return;
        };
        let prior = self.0.replace((ticket, next));
        let from = prior
            .filter(|(id, _)| *id == ticket)
            .map_or(next, |(_, h)| h);
        if prior == self.0 {
            return;
        }
        *yaw = (next + relative(*yaw, from)).rem_euclid(TAU);
    }
}

#[test]
fn boat_turns_keep_free_look_across_wrap_and_reset_on_exit_and_transfer() {
    let mut angle = 0.25;
    let mut gaze = BoatLook::default();
    let seat = Some(Ride::Craft(5));
    gaze.sample(seat, Some(TAU - 0.25), &mut angle);
    gaze.sample(seat, Some(0.25), &mut angle);
    assert!((angle - 0.75).abs() < 1e-5);
    angle = gaze.turn(angle, 0.5);
    assert!((angle - 1.25).abs() < 1e-5);
    assert!((gaze.turn(angle, 13.) - (0.25 + LIMIT)).abs() < 1e-5);
    assert!((gaze.turn(angle, -13.) - (TAU + 0.25 - LIMIT)).abs() < 1e-5);
    gaze.sample(Some(Ride::Craft(6)), Some(1.), &mut angle);
    assert!((angle - 1.25).abs() < 1e-5);
    // A minecart and an unmounted player can look all the way around.
    for mount in [Some(Ride::Craft(7)), None] {
        gaze.sample(mount, None, &mut angle);
        assert!((gaze.turn(angle, 3.) - 4.25).abs() < 1e-5);
    }
}
