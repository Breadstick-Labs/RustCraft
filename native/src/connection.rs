//! Each graphical connection sends at the host's cadence. Native QUIC
//! streams and browser WebSockets both return one ordered frame per request.
use rustcraft_net::{Arrival, Frame, Input, TICK_DURATION};
use std::collections::VecDeque;
use web_time::{Duration, Instant};

pub enum Update {
    Welcome(Arrival),
    Sent(Instant, Input),
    Frame(Box<Frame>, usize),
    #[cfg(not(target_arch = "wasm32"))]
    Info(String),
    Closed(String),
}

// At most 400 ms of inputs even if the connection goes silent.
pub const MAX_PENDING: usize = 8;

pub struct Pace {
    next: Instant,
    sent: VecDeque<Instant>,
    limit: usize,
    late: usize,
    last_frame: Option<Instant>,
    jitter: Duration,
}

impl Pace {
    pub fn new(now: Instant) -> Self {
        Self {
            next: now,
            sent: VecDeque::new(),
            limit: MAX_PENDING,
            late: 0,
            last_frame: None,
            jitter: Duration::ZERO,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        (self.sent.len() < self.limit).then_some(self.next)
    }

    pub fn sent(&mut self, now: Instant, input: Input) -> Update {
        // Keep the clock across small timer delays. Never issue a burst of
        // old controls to catch up after a stalled connection or paused tab.
        if now.saturating_duration_since(self.next) >= TICK_DURATION {
            self.next = now;
        }
        let at = self.next;
        self.next += TICK_DURATION;
        self.sent.push_back(now);
        Update::Sent(at, input)
    }

    pub fn acknowledge(&mut self, now: Instant, rtt: Option<Duration>) -> anyhow::Result<usize> {
        // A full window actually stopped the sender. On resuming, start
        // the next step now instead of jumping partway through an old tick.
        if self.sent.len() >= self.limit {
            self.next = self.next.max(now);
        }
        let Some(sent) = self.sent.pop_front() else {
            anyhow::bail!("Unexpected game frame");
        };
        // Budget for transit, waiting for a host tick and one sample of
        // jitter. QUIC measures transit separately, so a host-side backlog
        // can't keep a formerly slow connection's window inflated.
        let elapsed = rtt.map_or_else(
            || now.saturating_duration_since(sent),
            |r| r + TICK_DURATION / 2,
        );
        // Absorb up to two irregular frame intervals. Give back one tick of
        // spare capacity per second of regular replies.
        if let Some(prev) = self.last_frame.replace(now) {
            let late = now
                .saturating_duration_since(prev)
                .saturating_sub(TICK_DURATION);
            self.jitter = self
                .jitter
                .saturating_sub(TICK_DURATION / 20)
                .max(late.min(TICK_DURATION * 2));
        }
        let ticks = ((elapsed + self.jitter).as_millis() / TICK_DURATION.as_millis()) as usize;
        let limit = (ticks + 2).min(MAX_PENDING);
        if rtt.is_some() || limit <= self.limit {
            self.limit = limit;
            self.late = 0;
        } else if ticks >= self.limit {
            // WebSockets expose only the request-to-frame duration. Require
            // consecutive late replies before growing the browser's window.
            self.late += 1;
            if self.late >= 2 {
                self.limit = limit;
                self.late = 0;
            }
        } else {
            self.late = 0;
        }
        Ok(self.sent.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn send(pace: &mut Pace, now: Instant) {
        assert!(pace.deadline().is_some_and(|t| t <= now));
        pace.sent(now, Input::default());
    }

    #[test]
    fn slow_connections_have_their_own_window_and_cannot_send_forever() {
        let start = Instant::now();
        let mut fast = Pace::new(start);
        let mut far = Pace::new(start);
        let mut stalled = Pace::new(start);
        for step in 0..40 {
            let now = start + TICK_DURATION * step;
            if step >= 1 {
                assert_eq!(
                    fast.acknowledge(now, Some(Duration::from_millis(2)))
                        .unwrap(),
                    0
                );
            }
            if step >= 7 {
                assert_eq!(
                    far.acknowledge(now, Some(Duration::from_millis(310)))
                        .unwrap(),
                    6
                );
            }
            send(&mut fast, now);
            send(&mut far, now);
            if step < MAX_PENDING as u32 {
                send(&mut stalled, now);
            } else {
                assert_eq!(stalled.deadline(), None);
            }
        }
        assert_eq!(fast.limit, 2);
        assert_eq!(far.limit, MAX_PENDING);
    }

    #[test]
    fn faster_route_drains_the_queue_and_does_not_burst_after_a_stall() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        for i in 0..6 {
            send(&mut pace, start + TICK_DURATION * i);
        }
        let resumed = start + Duration::from_secs(2);
        for pending in (0..6).rev() {
            assert_eq!(
                pace.acknowledge(resumed, Some(Duration::from_millis(3)))
                    .unwrap(),
                pending
            );
            if pending >= 2 {
                assert!(pace.deadline().is_none());
            }
        }
        assert!(pace.acknowledge(resumed, None).is_err());
        send(&mut pace, resumed);
        assert_eq!(pace.deadline(), Some(resumed + TICK_DURATION));
    }

    #[test]
    fn jitter_allowance_expires_after_regular_replies() {
        let start = Instant::now();
        let rtt = Some(Duration::from_millis(4));
        let mut pace = Pace::new(start);
        send(&mut pace, start);
        pace.acknowledge(start + TICK_DURATION, rtt).unwrap();
        send(&mut pace, start + TICK_DURATION);
        pace.acknowledge(start + TICK_DURATION * 4, rtt).unwrap();
        assert!(pace.limit > 2);
        for i in 4..48 {
            send(&mut pace, start + TICK_DURATION * i);
            pace.acknowledge(start + TICK_DURATION * (i + 1), rtt)
                .unwrap();
        }
        assert_eq!(pace.limit, 2);
    }

    #[test]
    fn a_full_window_never_backdates_a_stop_or_turn_when_it_reopens() {
        let start = Instant::now();
        let rtt = Some(Duration::from_millis(4));
        let mut pace = Pace::new(start);
        send(&mut pace, start);
        pace.acknowledge(start + TICK_DURATION, rtt).unwrap();
        send(&mut pace, start + TICK_DURATION);
        send(&mut pace, start + TICK_DURATION * 2);
        assert!(pace.deadline().is_none());
        let resumed = start + Duration::from_millis(185);
        pace.acknowledge(resumed, rtt).unwrap();
        assert_eq!(pace.deadline(), Some(resumed));
        send(&mut pace, resumed);
        assert_eq!(pace.deadline(), Some(resumed + TICK_DURATION));
    }

    #[test]
    fn a_browser_drawing_at_32_hz_still_sends_twenty_inputs_per_second() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        let mut samples = 0;
        for draw in 0..32 {
            let now = start + Duration::from_secs_f64(draw as f64 / 32.);
            if !pace.sent.is_empty() {
                pace.acknowledge(now, None).unwrap();
            }
            if pace.deadline().is_some_and(|at| at <= now) {
                send(&mut pace, now);
                samples += 1;
            }
        }
        assert_eq!(samples, 20);
        assert_eq!(pace.deadline(), Some(start + Duration::from_secs(1)));
    }

    #[test]
    fn browser_clock_skips_missed_ticks_and_filters_one_slow_reply() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        send(&mut pace, start);
        pace.acknowledge(start + Duration::from_millis(20), None)
            .unwrap();
        assert_eq!(pace.limit, 2);
        send(&mut pace, start + Duration::from_millis(58));
        assert_eq!(pace.deadline(), Some(start + TICK_DURATION * 2));
        send(&mut pace, start + TICK_DURATION * 2);
        assert!(pace.deadline().is_none());
        pace.acknowledge(start + Duration::from_millis(260), None)
            .unwrap();
        assert_eq!(pace.limit, 2);
        pace.acknowledge(start + Duration::from_millis(310), None)
            .unwrap();
        assert!(pace.limit >= 5);
        let resume = start + Duration::from_secs(1);
        send(&mut pace, resume);
        assert_eq!(pace.deadline(), Some(resume + TICK_DURATION));
    }
}
