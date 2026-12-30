//! Lightning shares the depth-tested weather pass. The event is already
//! replicated. Derive every bend from the cell and tick so both views agree.
use super::{WeatherFx, hash, jitter};
use glam::Vec3;
use rustcraft_survival::environment::Lightning;

pub(crate) struct Flash {
    strike: Lightning,
    echo: bool,
}

impl Flash {
    pub(crate) fn at(strike: Option<Lightning>, tick: u64) -> Option<Self> {
        let strike = strike?;
        // Match the wrapping world clock. A strike ahead of the view's
        // tick must not light a frame before the bolt actually lands.
        let echo = match tick.wrapping_sub(strike.tick) {
            0..=2 => false,
            5..=6 => true,
            _ => return None,
        };
        Some(Self { strike, echo })
    }

    pub(crate) fn alpha(&self) -> u8 {
        if self.echo { 29 } else { 62 }
    }
}

impl WeatherFx {
    pub(super) fn bolt(&mut self, flash: Flash) {
        let [x, y, z] = flash.strike.at;
        let seed = hash(x, y, z) ^ flash.strike.tick as u32;
        // The target cell is the air immediately above the hit. Do not
        // offset the foot of the bolt away from a lightning rod.
        let mut point = Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
        let width = if flash.echo { 0.39 } else { 0.64 };
        // Negative start radius distinguishes a pair of endpoints from a
        // weather sprite. Adjacent segments share exactly the same edge.
        let mut segment = |a: Vec3, b: Vec3, w: f32, v: f32| {
            self.particles
                .push([a.extend(-w).to_array(), b.extend(v).to_array()]);
        };
        for i in 0..32 {
            let h = hash(i, seed as i32, y);
            let rise = if i < 6 { 2. } else { 5. };
            let turn = Vec3::new(jitter(h) - 0.5, 1., jitter(h >> 8) - 0.5);
            let next = point + rise * turn;
            segment(point, next, width, width);
            point = next;
            if flash.echo || !matches!(i, 4 | 8 | 14) {
                continue;
            }
            // A few short forks trail off below the main channel. The
            // second, fainter pulse follows only the original path.
            let heading = (h >> 16) as f32 * (std::f32::consts::TAU / 65536.);
            let (dx, dz) = heading.sin_cos();
            let mut tip = point;
            for j in 0..4 {
                let k = hash(i, j, seed as i32);
                let lateral = 3. * (jitter(k) - 0.5);
                let end =
                    tip + Vec3::new(dx + lateral * dz, -0.65 - jitter(k >> 8), dz - lateral * dx);
                let width = 0.31 - 0.07 * j as f32;
                segment(tip, end, width, width - 0.07);
                tip = end;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bolt_and_return_stroke_follow_the_same_path_to_the_struck_cell() {
        let event = Some(Lightning {
            at: [-5, 77, 103],
            tick: 120,
        });
        assert!(Flash::at(None, 120).is_none());
        assert!(Flash::at(event, 119).is_none());
        assert!(Flash::at(event, 0).is_none());
        let rollover = Some(Lightning {
            at: [0, 77, 0],
            tick: u64::MAX,
        });
        assert_eq!(Flash::at(rollover, 0).unwrap().alpha(), 62);
        assert_eq!(Flash::at(rollover, 4).unwrap().alpha(), 29);
        assert!(Flash::at(rollover, 6).is_none());
        for dt in 0..10 {
            assert_eq!(
                Flash::at(event, 120 + dt).map(|f| f.alpha()),
                match dt {
                    0..=2 => Some(62),
                    5..=6 => Some(29),
                    _ => None,
                }
            );
        }
        let draw = |t| {
            let mut fx = WeatherFx::default();
            fx.bolt(Flash::at(event, t).unwrap());
            fx.particles
        };
        let initial = draw(120);
        assert_eq!(initial, draw(122));
        let echo = draw(125);
        assert_eq!(echo[0][0][..3], [-4.5, 77., 103.5]);
        assert!(initial.len() > echo.len());
        let path = initial
            .iter()
            .filter(|[a, b]| a[1] < b[1])
            .collect::<Vec<_>>();
        assert_eq!(path.len(), echo.len());
        for ([a, b], [c, d]) in path.into_iter().zip(&echo) {
            assert_eq!(a[..3], c[..3]);
            assert_eq!(b[..3], d[..3]);
            assert!(a[3] < c[3] && c[3] < 0. && b[3] > d[3] && d[3] > 0.);
        }
        for [a, b] in initial {
            assert!(a[3] < 0. && b[3] > 0.);
            assert!(a[1] >= 77. && b[1] > 77.);
        }
        for pair in echo.windows(2) {
            assert_eq!(pair[0][1][..3], pair[1][0][..3]);
        }
    }
}
