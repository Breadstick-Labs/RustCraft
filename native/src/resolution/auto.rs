//! User-selected, presentation-only adaptation. Sample settled gameplay,
//! never simulation time or GPU completion waits. A fixed-rate display can
//! mask all GPU headroom, so undo an unhelpful reduction and back off.
#[derive(Default)]
pub(crate) struct Adaptive {
    display: [u32; 2],
    pub(crate) percent: u8,
    pub(crate) reason: &'static str,
    window: Window,
    pressure: u8,
    headroom: u8,
    trial: Option<(u8, f32)>,
    hold: f32,
    gap: f32,
}

#[derive(Default)]
struct Window {
    seconds: f32,
    frames: u32,
    late: u32,
}

impl Adaptive {
    pub(crate) fn update(
        &mut self,
        display: [u32; 2],
        enabled: bool,
        manual: u8,
        dense_touch: bool,
        interval: f32,
        settled: bool,
    ) {
        if !enabled {
            *self = Self {
                percent: super::valid(manual),
                ..Self::default()
            };
            return;
        }
        if display != self.display || self.percent == 0 {
            let dense = dense_touch && display[0].saturating_mul(display[1]) >= 2_000_000;
            *self = Self {
                display,
                percent: if dense { 75 } else { 100 },
                reason: if dense {
                    "dense touch display"
                } else {
                    "full detail"
                },
                ..Self::default()
            };
        }
        if !settled || !(0.001..=0.100).contains(&interval) {
            // A crossing interrupts sampling briefly. A long interruption
            // (a pause, background tab or loading) invalidates the window.
            self.gap += interval.max(0.);
            if self.gap >= 0.5 {
                self.window = Window::default();
                self.headroom = 0;
                self.pressure = 0;
                if let Some((before, _)) = self.trial.take() {
                    self.percent = before;
                    self.reason = "sample interrupted";
                }
            }
            return;
        }
        self.gap = 0.;
        if self.hold > 0. {
            self.hold -= interval;
            return;
        }
        self.window.seconds += interval;
        self.window.frames += 1;
        self.window.late += u32::from(interval > 0.021);
        if self.window.seconds < 2. {
            return;
        }
        let Window {
            seconds,
            frames,
            late,
        } = std::mem::take(&mut self.window);
        let mean = seconds / frames as f32;
        if let Some((before, baseline)) = self.trial.take() {
            let down = self.percent < before;
            if (down && mean > baseline * 0.92) || (!down && late * 5 > frames) {
                self.percent = before;
                self.hold = 30.;
                self.reason = if down {
                    "no speedup"
                } else {
                    "unstable frames"
                };
            } else {
                self.reason = if down {
                    "sustained load"
                } else {
                    "stable frames"
                };
            }
            return;
        }
        self.pressure = if late * 2 >= frames {
            self.pressure + 1
        } else {
            0
        };
        self.headroom = if late * 20 <= frames && mean < 0.0175 {
            self.headroom + 1
        } else {
            0
        };
        let down = self.pressure >= 2;
        let up = self.headroom >= 6;
        if !down && !up {
            return;
        }
        self.headroom = 0;
        self.pressure = 0;
        let before = self.percent;
        self.percent = if down {
            self.percent.saturating_sub(25).max(50)
        } else {
            (self.percent + 25).min(100)
        };
        if before != self.percent {
            self.reason = if down {
                "testing lower scale"
            } else {
                "testing higher scale"
            };
            self.trial = Some((before, mean));
            // Omit the allocation and the first frames after switching.
            self.hold = 0.5;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DISPLAY: [u32; 2] = [2778, 1284];
    fn frames(scale: &mut Adaptive, n: usize, ms: f32) {
        for _ in 0..n {
            scale.update(DISPLAY, true, 100, false, ms / 1000., true);
        }
    }
    #[test]
    fn dense_touch_starts_at_seventy_five_only_on_large_displays_and_only_with_consent() {
        let mut scale = Adaptive::default();
        for manual in [100, 50, 75] {
            scale.update(DISPLAY, false, manual, true, 0.1, false);
            assert_eq!(scale.percent, manual);
            assert!(scale.reason.is_empty());
        }
        scale.update(DISPLAY, true, 100, true, 0.1, false);
        assert_eq!(scale.percent, 75);
        scale.update([1284, 2778], true, 100, true, 0.1, false);
        assert_eq!(scale.percent, 75);
        scale.update([854, 480], true, 100, true, 0.1, false);
        assert_eq!(scale.percent, 100);
    }

    #[test]
    fn ignores_an_isolated_hitch_loading_pause_and_rotation() {
        let mut scale = Adaptive::default();
        frames(&mut scale, 150, 16.);
        frames(&mut scale, 1, 90.);
        frames(&mut scale, 150, 16.);
        frames(&mut scale, 100, 32.);
        assert_eq!(scale.percent, 100);
        for _ in 0..1000 {
            scale.update(DISPLAY, true, 100, false, 0.033, false);
        }
        frames(&mut scale, 90, 32.);
        assert_eq!(scale.percent, 100);
        frames(&mut scale, 90, 32.);
        assert_eq!(scale.percent, 75);
        scale.update([1284, 2778], true, 100, false, 2.0, true);
        assert_eq!(scale.percent, 100);
        scale.update(DISPLAY, false, 50, false, 0.020, true);
        assert_eq!(scale.percent, 50);
        scale.update(DISPLAY, false, 75, false, 0.020, true);
        assert_eq!(scale.percent, 75);
    }

    #[test]
    fn short_upload_bursts_do_not_hide_sustained_pressure_or_trigger_it() {
        for (ms, expected) in [(16., 100), (33., 75)] {
            let mut scale = Adaptive::default();
            for _ in 0..15 {
                frames(&mut scale, 10, ms);
                scale.update(DISPLAY, true, 100, false, 0.075, false);
            }
            assert_eq!(scale.percent, expected);
            scale.update(DISPLAY, true, 100, false, 1., false);
            assert_eq!(scale.percent, 100);
        }
    }

    #[test]
    fn fixed_cadence_restores_detail_and_stable_headroom_allows_a_slow_recovery() {
        let mut scale = Adaptive::default();
        frames(&mut scale, 130, 33.);
        assert_eq!(scale.percent, 75);
        frames(&mut scale, 90, 33.);
        assert_eq!(scale.percent, 100);
        frames(&mut scale, 750, 33.);
        assert_eq!(scale.percent, 100);
        scale = Adaptive::default();
        frames(&mut scale, 130, 33.);
        frames(&mut scale, 380, 16.);
        assert_eq!(scale.percent, 75);
        frames(&mut scale, 610, 16.);
        assert_eq!(scale.percent, 100);
        frames(&mut scale, 100, 33.);
        assert_eq!(scale.percent, 75);
    }
}
