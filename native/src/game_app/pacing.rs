//! Native event-loop pacing. Schedule the repaint while the OS can still
//! deliver input. Mouse motion and UI requests can wake us early, so also
//! enforce the deadline once per input batch, never per layout pass.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Pacer {
    next: Option<(u16, Instant)>,
}

impl Pacer {
    pub(super) fn begin(&mut self, limit: u16) {
        if limit == 0 {
            self.next = None;
            return;
        }
        if let Some(delay) = self.remaining(limit, Instant::now()) {
            std::thread::sleep(delay);
        }
        self.arm(limit, Instant::now());
    }

    fn arm(&mut self, limit: u16, now: Instant) {
        let period = Duration::from_secs_f64(1. / f64::from(limit));
        // A timer can wake a little late on every frame. Stay on the
        // original cadence instead of adding the error to each interval.
        // Reset after a stall so the next frame never has to catch up.
        let start = match self.next {
            Some((old, deadline))
                if old == limit && now.saturating_duration_since(deadline) < period / 2 =>
            {
                deadline
            }
            _ => now,
        };
        self.next = Some((limit, start + period));
    }

    fn remaining(&self, limit: u16, now: Instant) -> Option<Duration> {
        let (old, next) = self.next?;
        (old == limit && now < next).then(|| next - now)
    }

    pub(super) fn schedule(&self, ctx: &eframe::egui::Context, limit: u16) {
        if let Some(remaining) = self.remaining(limit, Instant::now()) {
            // egui subtracts its predicted frame time from nonzero delays.
            let predicted = ctx.input(|i| Duration::from_secs_f32(i.predicted_dt));
            ctx.request_repaint_after(remaining + predicted);
        } else {
            ctx.request_repaint();
        }
    }
}

#[test]
fn deadlines_deduct_frame_work_and_skip_stalls_or_setting_changes() {
    let start = Instant::now();
    let mut pacer = Pacer::default();
    for limit in [30, 60, 90, 120, 144, 165, 240, 360] {
        let period = Duration::from_secs_f64(1. / f64::from(limit));
        pacer.arm(limit, start);
        let work = Duration::from_millis(2);
        assert_eq!(pacer.remaining(limit, start + work), Some(period - work));
        assert_eq!(pacer.remaining(limit + 1, start), None);
        assert_eq!(pacer.remaining(limit, start + period), None);
        let late = start + period * 5;
        assert_eq!(pacer.remaining(limit, late), None);
        pacer.arm(limit, late);
        assert_eq!(pacer.remaining(limit, late), Some(period));
        pacer.begin(0);
        assert!(pacer.next.is_none());
    }
}

#[test]
fn steady_timer_overshoot_does_not_reduce_the_requested_frame_rate() {
    let start = Instant::now();
    let mut pacer = Pacer::default();
    let period = Duration::from_secs_f64(1. / 120.);
    pacer.arm(120, start);
    for i in 1..=240 {
        let wake = start + period * i + Duration::from_millis(1);
        pacer.arm(120, wake);
        assert_eq!(
            pacer.remaining(120, wake),
            Some(period - Duration::from_millis(1))
        );
    }
    let stall = start + period * 242;
    pacer.arm(120, stall);
    assert_eq!(pacer.remaining(120, stall), Some(period));
}
