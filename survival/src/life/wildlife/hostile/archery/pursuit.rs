use super::*;

// When a player runs out of strafing range, the last sideways input
// decays during the walk. Keep this only for an uninterrupted ground run.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Stride {
    from: Point,
    corner: [f32; 2],
    side: f32,
}

impl Stride {
    pub(super) fn clockwise(&self) -> bool {
        self.side > 0.
    }

    pub(super) fn strafe(from: Point, clockwise: bool) -> Self {
        Self {
            from,
            corner: [from[0], from[2]],
            side: if clockwise { 0.5 } else { -0.5 },
        }
    }

    pub(super) fn retarget(&mut self, [x, _, z]: Point) {
        // Avoid reversing course to center on a new cell when we're
        // already within one step of a waypoint.
        let center = [x.floor() + 0.5, z.floor() + 0.5];
        let along = (x - self.from[0]) * (center[0] - x) + (z - self.from[2]) * (center[1] - z);
        if self.side.abs() == 0.5
            || along >= 0.
            || (x - self.corner[0]).hypot(z - self.corner[1]) > 1.
        {
            self.corner = center;
        }
    }

    // Follow cell centers. Near the limit of bow range the first step
    // is diagonal at five blocks of lateral offset and straight at four.
    fn advance(&mut self, at: Point, last: Point) {
        if self.side.abs() == 0.5 {
            self.retarget(at);
        }
        let [x, z] = self.corner;
        let dx = last[0].floor() + 0.5 - x;
        let dz = last[2].floor() + 0.5 - z;
        let step = |d: f32, other: f32| {
            if d.abs() > 0.3 * other.abs() {
                d.signum()
            } else {
                0.
            }
        };
        let next = [x + step(dx, dz), z + step(dz, dx)];
        let (cx, cz) = (x - at[0], z - at[2]);
        // Momentum can carry us past a waypoint between ticks. Advance
        // when the current and next waypoints are on opposite bearings.
        if cx.abs().max(cz.abs()) < 0.45 || cx * (next[0] - at[0]) + cz * (next[1] - at[2]) < 0. {
            self.corner = next;
        }
    }

    pub(super) fn velocity(&self, [x, y, z]: Point) -> Option<(f32, f32)> {
        let (vx, vz) = (x - self.from[0], z - self.from[2]);
        (self.from[1] == y && (0.001..=0.251).contains(&vx.hypot(vz))).then_some((vx, vz))
    }

    pub(super) fn follow(&mut self, w: &mut World, me: Mob, last: Point) -> Option<Plan> {
        let [x, y, z] = me.at;
        let (vx, vz) = self.velocity(me.at)?;
        if last[1] != y {
            return None;
        }

        self.advance(me.at, last);
        let (cx, cz) = (self.corner[0] - x, self.corner[1] - z);
        if cx.hypot(cz) < 0.001 {
            return None;
        }
        // Keep ground momentum, add forward input and let the old
        // sidestep decay. Navigation still applies its own speed cap.
        let scale = 0.25 / cx.hypot(cz);
        self.side *= 0.98;
        let vx = 0.546 * vx + scale * (0.25 * cx + self.side * cz);
        let vz = 0.546 * vz + scale * (0.25 * cz - self.side * cx);
        let speed = vx.hypot(vz);
        if speed < 0.001 {
            return None;
        }
        let step = speed.min(0.25) / speed;
        let next = [x + vx * step, y, z + vz * step];
        escape_landing(w, me, next, 0.)?;
        self.from = me.at;
        let heading = [x + vx / speed, y, z + vz / speed];
        Some(Plan::go(Goal::Pursue, heading, speed).within(0.75))
    }
}

#[cfg(test)]
#[test]
fn archers_take_diagonal_steps_and_finish_a_corner_before_turning() {
    for dir in [-1., 1.] {
        for (offset, diagonal) in [(4., 0.), (5., dir)] {
            let at = [0.5, 116., 0.5];
            let mut stride = Stride::strafe(at, false);
            stride.advance(at, [0.5 + 15. * dir, 116., 0.5 + dir * offset]);
            assert_eq!(stride.corner, [0.5 + dir, 0.5 + diagonal]);
            stride.advance(at, [0.5 + dir * offset, 116., 0.5 + 15. * dir]);
            assert_eq!(stride.corner, [0.5 + diagonal, 0.5 + dir]);
        }
    }

    let player = [15.5, 116., 0.5];
    let mut stride = Stride::strafe([0.5, 116., 0.5], true);
    stride.advance([0.04, 116., 0.5], player);
    assert_eq!(stride.corner, [0.5, 0.5]);
    stride.side *= 0.98;
    stride.advance([0.96, 116., 0.5], player);
    assert_eq!(stride.corner, [1.5, 0.5]);
    stride.advance([0.96, 116., 1.01], player);
    assert_eq!(stride.corner, [1.5, 0.5]);
    stride.from = [0.9, 116., 1.01];
    stride.retarget([0.96, 116., 1.01]);
    assert_eq!(stride.corner, [1.5, 0.5]);
    stride.from = [0.96, 116., 0.9];
    stride.retarget([0.96, 116., 1.01]);
    assert_eq!(stride.corner, [0.5, 1.5]);
    stride.corner = [1.5, 0.5];
    stride.retarget([0.60, 116., 1.1]);
    assert_eq!(stride.corner, [0.5, 1.5]);
}
