//! Native QUIC and browser WebSockets share a bounded, ordered input stream.
//! Each view retires a prefix of that stream, including superseded controls.
use rustcraft_net::{Arrival, Frame, Input, InputBuffer, TICK_DURATION};
use std::collections::VecDeque;
use web_time::{Duration, Instant};

pub enum Update {
    Welcome(Arrival),
    Sent(Instant, SampledInput),
    Frame(Box<Frame>, usize, u64),
    #[cfg(not(target_arch = "wasm32"))]
    Info(String),
    Closed(String),
}

// At most 400 ms of inputs even if the connection goes silent.
pub const MAX_PENDING: usize = rustcraft_net::MAX_ACKNOWLEDGED as usize;

/// Render timing stays local. Only the original input goes over the wire.
#[derive(Default)]
pub struct SampledInput {
    pub input: Input,
    pub turned: Option<Instant>,
    // An older stationary action can be sent while a newer stride is on screen.
    pub before_motion: bool,
    pub sequence: u64,
}

/// Movement changes can wake the sender between ticks. Keep action edges
/// in their original buffer and coalesce changes while awaiting a reply.
#[derive(Default)]
pub struct Controls {
    input: InputBuffer,
    stationary_through: u64,
    brush_slot: Option<u8>,
    suppressed: bool,
    jump_held: bool,
    jump_pending: bool,
    last_jump: bool,
    last_sent: [i8; 2],
    mining: Option<[i32; 3]>,
    sent_mining: Option<[i32; 3]>,
    latest: [i8; 2],
    turned: Option<Instant>,
}
impl Controls {
    pub fn reset(&mut self, neutral: Input) {
        let mut input = std::mem::take(&mut self.input);
        input.reset(neutral);
        *self = Self {
            input,
            ..Default::default()
        };
    }

    pub fn push_frame(
        &mut self,
        mut input: Input,
        jump_press: Option<bool>,
        brushing: bool,
    ) -> bool {
        // Keep the initial Use edge. Repeat the held brush at send cadence,
        // without building an action backlog on high refresh rate displays.
        self.brush_slot = brushing.then_some(input.slot);
        if brushing
            && matches!(
                input.command,
                Some(rustcraft_survival::life::Command::RepeatUse)
            )
        {
            input.command = None;
        }
        // Closing a menu before a send slot opens must not resurrect a
        // tap from before it opened. Only a fresh direction supersedes it.
        self.suppressed = jump_press.is_none() || (self.suppressed && input.movement == [0, 0]);
        if jump_press.is_none() {
            self.input.cancel_tap();
        }
        self.jump_pending = jump_press.is_some_and(|pressed| pressed || self.jump_pending);
        let transition = self.jump_held != input.jump || jump_press == Some(true);
        self.push(input) || transition
    }

    pub fn push(&mut self, input: Input) -> bool {
        self.jump_held = input.jump;
        let wake = self.latest != input.movement && self.last_sent != input.movement;
        if self.latest != input.movement {
            self.turned =
                (wake && self.last_sent != [0, 0] && input.movement != [0, 0]).then(Instant::now);
            self.latest = input.movement;
        }
        let already_urgent = self.urgent();
        self.mining = mine_cell(input);
        self.input.push_remote(input);
        // Capture a completed step before a fresh action takes its own aim.
        // Movement after the action belongs to a later sample.
        if input.movement == [0, 0]
            && self.input.finish_approach(
                self.last_sent,
                self.stationary_through,
                self.jump_pending || input.jump,
            )
        {
            self.jump_pending = false;
            self.stationary_through = self.sequence();
        }
        wake || !already_urgent && self.urgent()
    }

    pub fn sequence(&self) -> u64 {
        self.input.latest_sequence()
    }

    fn pending_tap(&self) -> bool {
        !self.suppressed && self.input.has_movement_tap()
    }

    fn movement_changed(&self) -> bool {
        self.last_sent != self.latest
            || self.jump_pending
            || self.last_jump != self.jump_held
            || self.pending_tap()
    }

    pub fn urgent(&self) -> bool {
        self.movement_changed() || self.input.has_edges() || self.sent_mining != self.mining
    }

    pub fn sample(&mut self, now: Instant, deadline: Instant) -> Option<SampledInput> {
        if now < deadline && !self.urgent() {
            return None;
        }
        let queued = self.input.take_stationary_through(self.stationary_through);
        let (input, turned) = if let Some(press) = queued {
            (press, None)
        } else {
            (self.live_sample(), self.turned.take())
        };
        self.last_sent = input.movement;
        self.last_jump = input.jump;
        self.sent_mining = mine_cell(input);
        Some(SampledInput {
            input,
            turned,
            // A queued jump can be the visible motion itself. Only
            // resample a stride behind it when a later step is waiting.
            before_motion: queued.is_some()
                && input.movement == [0, 0]
                && (!input.jump || self.latest != [0, 0] || self.pending_tap()),
            sequence: self.input.sampled_sequence(),
        })
    }

    fn live_sample(&mut self) -> Input {
        let mut input = self.input.sample();
        // A tap or reversal can finish before the next send. Retain
        // that new direction for one sample, then send the actual stop.
        // Modal input and a repeated held direction never extend a walk.
        if self.suppressed || self.last_sent == input.movement {
            input.movement = self.latest;
        }
        // A fresh press survives key-up until the next real sample.
        // Never replay a queued command's old jump state.
        input.jump = std::mem::take(&mut self.jump_pending) || self.jump_held;
        if self.brush_slot == Some(input.slot) && input.command.is_none() && input.edit.is_none() {
            input.command = Some(rustcraft_survival::life::Command::RepeatUse);
        }
        input
    }
}

fn mine_cell(input: Input) -> Option<[i32; 3]> {
    match input.edit {
        Some(rustcraft_net::Edit::Mine(cell)) => Some(cell),
        _ => None,
    }
}

pub struct Pace {
    next: Instant,
    heading: Option<[i8; 2]>,
    sent: VecDeque<(Instant, u64)>,
    pub acknowledged: u64,
    limit: usize,
    late: usize,
    last_frame: Option<Instant>,
    jitter: Duration,
}

impl Pace {
    pub fn new(now: Instant) -> Self {
        Self {
            next: now,
            heading: None,
            sent: VecDeque::new(),
            acknowledged: 0,
            limit: MAX_PENDING,
            late: 0,
            last_frame: None,
            jitter: Duration::ZERO,
        }
    }

    pub fn deadline(&self) -> Option<Instant> {
        (self.sent.len() < self.limit).then_some(self.next)
    }

    // A moving client can fill the adaptive window just before a reply
    // stalls. Use remaining space in the same bounded transport for turns
    // and releases, never for repeated movement or idle catch-up.
    pub fn deadline_for(&self, controls: &Controls) -> Option<Instant> {
        self.deadline().or_else(|| {
            (self.sent.len() < MAX_PENDING && controls.movement_changed()).then_some(self.next)
        })
    }

    pub fn sent(&mut self, now: Instant, sample: SampledInput) -> Update {
        // Keep the clock across small timer delays. Never issue a burst of
        // old controls to catch up after a stalled connection or paused tab.
        if now.saturating_duration_since(self.next) >= TICK_DURATION {
            self.next = now;
        }
        let input = sample.input;
        let heading =
            (input.movement != [0, 0] || input.jump || input.descend).then_some(input.movement);
        // A late draw must not spend part of a new heading's first
        // stride on the previous heading's clock. Otherwise even a tap
        // shorter than a tick can send two movement samples.
        let at = if heading.is_some() && heading != self.heading {
            now
        } else {
            self.next.min(now)
        };
        if heading.is_some() || now < self.next {
            self.next = at;
        } else if self.heading.is_some() && self.sent.len() + 1 >= self.limit {
            // A full window can keep one stale input queued indefinitely.
            // After the stop, let one tick drain. A fresh press still wakes us.
            self.next = now + TICK_DURATION;
        }
        self.heading = heading;
        self.next += TICK_DURATION;
        self.sent.push_back((now, sample.sequence));
        Update::Sent(at, sample)
    }

    // One RTT observation per frame. Use the latest covered request to
    // avoid charging an old, superseded request's queue time to the path.
    pub fn acknowledge_batch(
        &mut self,
        now: Instant,
        rtt: Option<Duration>,
        count: u8,
    ) -> anyhow::Result<usize> {
        let count = usize::from(count);
        anyhow::ensure!(
            (1..=self.sent.len()).contains(&count),
            "Unexpected input acknowledgement"
        );
        if self.sent.len() >= self.limit {
            self.next = self.next.max(now);
        }
        let (sent, sequence) = self
            .sent
            .drain(..count)
            .next_back()
            .expect("validated batch");
        self.acknowledged = sequence;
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
        let mut limit = (ticks + 2).min(MAX_PENDING);
        if let Some(transit) = rtt {
            // A stalled QUIC path raises both the RTT and the frame gap.
            // Avoid counting both in full. Allow up to five requests
            // on shorter routes, then grow with measured transit alone.
            let in_flight = (transit.as_millis() / TICK_DURATION.as_millis()) as usize;
            limit = limit.min((in_flight + 2).max(5));
        }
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

    #[cfg(test)]
    fn acknowledge(&mut self, now: Instant, rtt: Option<Duration>) -> anyhow::Result<usize> {
        self.acknowledge_batch(now, rtt, 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn queued_use_sends_the_pressed_stance_then_returns_to_live_controls() {
        use rustcraft_survival::life::Command;
        let now = Instant::now();
        for sneak in [false, true] {
            let mut controls = Controls::default();
            controls.push_frame(
                Input {
                    command: Some(Command::Use),
                    descend: sneak,
                    pitch: -0.55,
                    ..Default::default()
                },
                Some(false),
                false,
            );
            controls.push_frame(
                Input {
                    descend: !sneak,
                    pitch: 0.6,
                    ..Default::default()
                },
                Some(false),
                false,
            );
            let press = controls.sample(now, now).unwrap().input;
            assert!(matches!(press.command, Some(Command::Use)));
            assert_eq!((press.descend, press.pitch), (sneak, -0.55));
            let next = controls.sample(now, now).unwrap().input;
            assert!(next.command.is_none());
            assert_eq!((next.descend, next.pitch), (!sneak, 0.6));
        }
    }

    #[test]
    fn a_turn_after_a_stop_cannot_redirect_the_unsent_step() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;

        let now = Instant::now();
        let cell = [15, 119, -1];
        for (edit, command) in [
            (None, None),
            (Some(Edit::Place(cell)), Some(Command::Use)),
            (Some(Edit::Mine(cell)), Some(Command::Attack)),
            (Some(Edit::Mine(cell)), None),
            (None, Some(Command::Attack)),
            (None, Some(Command::Use)),
            (None, Some(Command::RepeatUse)),
        ] {
            for side in [-1., 1.] {
                for (sneak, jump) in [(true, false), (false, false), (false, true)] {
                    let along = Input {
                        movement: [0, 1],
                        yaw: side * std::f32::consts::FRAC_PI_2,
                        sprint: !sneak,
                        descend: sneak,
                        jump,
                        ..Default::default()
                    };
                    let facing = Input {
                        pitch: -1.2,
                        edit,
                        command,
                        ..Default::default()
                    };
                    let mut keys = Controls::default();
                    keys.push_frame(along, Some(jump), false);
                    keys.push_frame(
                        Input {
                            movement: [0, 0],
                            jump: false,
                            ..along
                        },
                        Some(false),
                        false,
                    );
                    keys.push_frame(facing, Some(false), false);
                    let step = keys.sample(now, now).unwrap().input;
                    assert_eq!((step.movement, step.yaw), (along.movement, along.yaw));
                    assert_eq!(
                        (step.sprint, step.descend, step.jump),
                        (!sneak, sneak, jump)
                    );
                    assert!(step.command.is_none() && step.edit.is_none());
                    let press = keys.sample(now, now).unwrap().input;
                    assert_eq!((press.movement, press.jump), ([0, 0], false));
                    assert_eq!((press.yaw, press.pitch), (facing.yaw, facing.pitch));
                    assert_eq!(
                        press.command.as_ref().map(std::mem::discriminant),
                        command.as_ref().map(std::mem::discriminant)
                    );
                    assert_eq!(press.is_use(), facing.is_use());
                    assert_eq!(mine_cell(press), mine_cell(facing));
                    assert!(!keys.urgent());
                }
            }
        }
    }

    #[test]
    fn turning_while_holding_a_mine_target_keeps_one_step_and_one_release() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;

        let now = Instant::now();
        let next = now + TICK_DURATION;
        let mut keys = Controls::default();
        let held = Input {
            edit: Some(Edit::Mine([0, 0, 1])),
            ..Default::default()
        };
        let along = Input {
            movement: [0, 1],
            yaw: -0.75,
            ..held
        };
        // The first step and attack share an aim. Neither needs to wait
        // for an extra send slot.
        keys.push_frame(
            Input {
                edit: None,
                ..along
            },
            Some(false),
            false,
        );
        keys.push_frame(
            Input {
                command: Some(Command::Attack),
                yaw: along.yaw,
                ..held
            },
            Some(false),
            false,
        );
        let press = keys.sample(now, next).unwrap().input;
        assert!(matches!(press.command, Some(Command::Attack)));
        assert_eq!((press.movement, press.yaw), (along.movement, along.yaw));
        assert_eq!(keys.sample(now, next).unwrap().input.movement, [0, 0]);
        assert!(!keys.urgent());

        // Holding Mine over the second step does not generate a new attack.
        keys.push_frame(along, Some(false), false);
        for _ in 0..5 {
            keys.push_frame(held, Some(false), false);
        }
        for expected in [along, held] {
            let packet = keys.sample(now, next).unwrap().input;
            assert_eq!(
                (packet.movement, packet.yaw),
                (expected.movement, expected.yaw)
            );
            assert_eq!(mine_cell(packet), mine_cell(held));
            assert!(packet.command.is_none());
        }
        assert!(!keys.urgent());
        keys.push_frame(Input::default(), Some(false), false);
        assert!(keys.sample(now, next).unwrap().input.edit.is_none());
        assert!(!keys.urgent());
    }

    #[test]
    fn a_queued_approach_keeps_its_modifiers_and_leaves_all_click_slots_available() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;

        let now = Instant::now();
        let mut keys = Controls::default();
        let idle = Input {
            sprint: true,
            ..Default::default()
        };
        for n in 0..64 {
            let walk = Input {
                movement: [0, 1],
                descend: true,
                sprint: false,
                yaw: 0.25,
                ..idle
            };
            keys.push_frame(walk, Some(false), false);
            keys.push_frame(
                Input {
                    descend: true,
                    ..idle
                },
                Some(false),
                false,
            );
            keys.push_frame(
                Input {
                    edit: Some(Edit::Place([15, 119, -1])),
                    command: Some(Command::Use),
                    pitch: -(n as f32) / 64.,
                    ..idle
                },
                Some(false),
                false,
            );
        }
        // A new jump and direction must stay behind every queued click.
        keys.push_frame(
            Input {
                jump: true,
                movement: [1, 0],
                ..idle
            },
            Some(true),
            false,
        );
        for n in 0..64 {
            let step = keys.sample(now, now).unwrap();
            assert_eq!(step.sequence, 3 * n + 1);
            assert_eq!((step.input.movement, step.input.yaw), ([0, 1], 0.25));
            assert!(step.input.descend && !step.input.sprint && !step.input.jump);
            assert!(step.input.command.is_none() && step.input.edit.is_none());
            let click = keys.sample(now, now).unwrap();
            assert_eq!(click.sequence, 3 * n + 3);
            assert!(click.input.is_use() && !click.input.descend && !click.input.jump);
            assert_eq!((click.input.movement, click.input.slot), ([0, 0], 0));
            assert_eq!(click.input.pitch, -(n as f32) / 64.);
        }
        let fresh = keys.sample(now, now).unwrap().input;
        assert_eq!((fresh.movement, fresh.slot), ([1, 0], 0));
        assert!(fresh.jump && !fresh.is_use());
    }

    #[test]
    fn delayed_placements_preserve_the_order_of_earlier_taps_and_actions() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;
        let at = Instant::now();
        let idle = Input::default();
        let walk = Input {
            movement: [0, 1],
            descend: true,
            yaw: 0.6,
            ..idle
        };
        let click = Input {
            edit: Some(Edit::Place([15, 119, -1])),
            ..idle
        };
        let attack = Input {
            command: Some(Command::Attack),
            ..idle
        };
        for frames in [[attack, walk, click], [walk, attack, click]] {
            let mut keys = Controls::default();
            for input in frames {
                keys.push(input);
            }
            for (n, original) in frames.iter().enumerate() {
                let sent = keys.sample(at, at).unwrap();
                assert_eq!(sent.sequence, (n + 1) as u64);
                assert_eq!(sent.input.movement, original.movement);
                assert_eq!(sent.input.descend, original.descend);
                assert_eq!(sent.input.yaw, original.yaw);
                assert_eq!(sent.input.command.is_some(), original.command.is_some());
                assert_eq!(sent.input.is_use(), original.is_use());
            }
            assert!(!keys.urgent());
        }
        // The first press releases an already sent walk. A subsequent
        // short step in that same direction is fresh.
        let mut keys = Controls::default();
        keys.push(walk);
        keys.sample(at, at).unwrap();
        for input in [click, walk, click] {
            keys.push(input);
        }
        for original in [click, walk, click] {
            let sent = keys.sample(at, at).unwrap().input;
            assert_eq!(sent.movement, original.movement);
            assert_eq!(sent.is_use(), original.is_use());
        }
        assert!(!keys.urgent());
    }

    #[test]
    fn a_stalled_approach_can_use_spare_credit_or_be_canceled_by_a_menu() {
        use rustcraft_net::Edit;
        let now = Instant::now();
        for cancel in [false, true] {
            let mut pace = Pace::new(now);
            send(&mut pace, now);
            pace.acknowledge(now + Duration::from_millis(16), None)
                .unwrap();
            send(&mut pace, now + TICK_DURATION);
            send(&mut pace, now + TICK_DURATION * 2);
            assert!(pace.deadline().is_none());
            let mut keys = Controls::default();
            let idle = Input::default();
            keys.push_frame(
                Input {
                    movement: [0, 1],
                    descend: true,
                    ..idle
                },
                Some(false),
                false,
            );
            keys.push_frame(idle, Some(false), false);
            keys.push_frame(
                Input {
                    edit: Some(Edit::Place([15, 119, -1])),
                    ..idle
                },
                Some(false),
                false,
            );
            let at = now + TICK_DURATION * 2;
            if cancel {
                keys.push_frame(idle, None, false);
                keys.push_frame(idle, Some(false), false);
                assert!(pace.deadline_for(&keys).is_none());
                pace.acknowledge(at, None).unwrap();
            } else {
                let step = keys.sample(at, pace.deadline_for(&keys).unwrap()).unwrap();
                assert!(step.input.descend && !step.input.is_use());
                assert_eq!(step.input.movement, [0, 1]);
                pace.sent(at, step);
            }
            let click = keys.sample(at, pace.deadline_for(&keys).unwrap()).unwrap();
            assert!(click.input.is_use() && !click.input.descend);
            assert_eq!(click.input.movement, [0, 0]);
            assert!(!keys.urgent());
        }
    }

    #[test]
    fn a_queued_placement_precedes_the_step_onto_it() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;
        let now = Instant::now();
        let idle = Input {
            sprint: true,
            ..Default::default()
        };
        let claim = Input {
            edit: Some(Edit::Place([15, 119, -1])),
            command: Some(Command::Use),
            pitch: -2.12_f32.atan2(0.75),
            ..idle
        };
        for size in [2, MAX_PENDING] {
            for release in [false, true] {
                let mut pace = Pace::new(now);
                let mut keys = Controls::default();
                if size == 2 {
                    send(&mut pace, now);
                    pace.acknowledge(now + Duration::from_millis(16), None)
                        .unwrap();
                }
                for i in 1..=size {
                    send(&mut pace, now + TICK_DURATION * i as u32);
                }
                keys.push_frame(claim, Some(false), false);
                let click = keys.sequence();
                keys.push_frame(idle, Some(false), false);
                assert!(pace.deadline_for(&keys).is_none());

                let turn = Input {
                    yaw: 0.4,
                    slot: 1,
                    ..idle
                };
                keys.push(Input {
                    movement: [0, 1],
                    ..turn
                });
                let at = now + TICK_DURATION * size as u32 + Duration::from_millis(43);
                if size == MAX_PENDING {
                    assert!(pace.deadline_for(&keys).is_none());
                    if release {
                        keys.push_frame(turn, Some(false), false);
                    }
                    pace.acknowledge_batch(at, None, size as u8).unwrap();
                }
                let mut take = |keys: &mut Controls| {
                    let packet = keys.sample(at, pace.deadline_for(keys).unwrap()).unwrap();
                    let input = packet.input;
                    let sequence = packet.sequence;
                    pace.sent(at, packet);
                    (input, sequence)
                };
                let (press, sequence) = take(&mut keys);
                assert_eq!(sequence, click);
                assert!(matches!(press.command, Some(Command::Use)));
                assert!(matches!(press.edit, Some(Edit::Place([15, 119, -1]))));
                assert_eq!((press.pitch, press.slot), (claim.pitch, 0));
                assert_eq!(press.movement, [0, 0]);
                if release && size < MAX_PENDING {
                    keys.push_frame(turn, Some(false), false);
                }
                let (step, _) = take(&mut keys);
                assert_eq!((step.yaw, step.slot, step.movement), (turn.yaw, 1, [0, 1]));
                assert!(step.command.is_none() && step.edit.is_none());
                if !release {
                    keys.push_frame(turn, Some(false), false);
                }
                let (stop, _) = take(&mut keys);
                assert_eq!(stop.movement, [0, 0]);
                assert!(stop.command.is_none() && stop.edit.is_none());
                assert!(!keys.urgent());
            }
        }
    }

    #[test]
    fn a_tap_canceled_by_a_menu_cannot_merge_a_later_step_into_a_placement() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;
        let now = Instant::now();
        let next = now + TICK_DURATION;
        let idle = Input::default();
        let walk = Input {
            movement: [0, 1],
            ..idle
        };
        let click = Input {
            edit: Some(Edit::Place([15, 119, -1])),
            command: Some(Command::Use),
            ..idle
        };
        let mut keys = Controls::default();
        // Replies stall before the first tap. Nothing leaves until after
        // the menu closes and the player steps onto the requested block.
        keys.push_frame(walk, Some(false), false);
        keys.push_frame(idle, None, false);
        keys.push_frame(idle, Some(false), false);
        assert!(!keys.urgent());
        keys.push_frame(click, Some(false), false);
        keys.push_frame(walk, Some(false), false);
        keys.push_frame(idle, Some(false), false);
        let press = keys.sample(now, next).unwrap().input;
        assert!(matches!(press.command, Some(Command::Use)));
        assert_eq!(press.movement, [0, 0]);
        assert_eq!(keys.sample(now, next).unwrap().input.movement, [0, 1]);
        assert_eq!(keys.sample(now, next).unwrap().input.movement, [0, 0]);
        assert!(!keys.urgent());
    }

    #[test]
    fn a_jump_before_a_click_never_pulls_a_later_step_in_front_of_it() {
        use rustcraft_survival::life::Command;
        let now = Instant::now();
        for slot in [0, 2] {
            let idle = Input {
                slot,
                ..Default::default()
            };
            let jump = Input { jump: true, ..idle };
            let step = Input {
                yaw: std::f32::consts::FRAC_PI_2,
                movement: [0, 1],
                ..idle
            };
            for held in [false, true] {
                for (walk, menu) in [(false, false), (true, false), (true, true)] {
                    let mut keys = Controls::default();
                    keys.push_frame(idle, Some(false), false);
                    keys.push_frame(jump, Some(true), false);
                    let click = Input {
                        jump: held,
                        command: Some(Command::Use),
                        ..idle
                    };
                    keys.push_frame(click, Some(false), false);
                    if walk {
                        keys.push_frame(step, Some(false), false);
                    }
                    keys.push_frame(idle, (!menu).then_some(false), false);
                    let first = keys.sample(now, now).unwrap();
                    assert_eq!(first.input.slot, slot);
                    assert_eq!(first.input.jump, !menu);
                    assert_eq!(first.input.movement, [0, 0]);
                    assert_eq!(first.before_motion, menu || walk);
                    let press = if slot == 0 {
                        first.input
                    } else {
                        assert!(first.input.command.is_none());
                        let next = keys.sample(now, now).unwrap().input;
                        assert!(!next.jump);
                        next
                    };
                    assert!(matches!(press.command, Some(Command::Use)));
                    assert_eq!((press.yaw, press.movement), (idle.yaw, [0, 0]));
                    if walk && !menu {
                        let sent = keys.sample(now, now).unwrap().input;
                        assert_eq!((sent.yaw, sent.movement), (step.yaw, step.movement));
                        assert!(sent.command.is_none() && !sent.jump);
                    }
                    let stop = keys.sample(now, now).unwrap().input;
                    assert_eq!(stop.movement, [0, 0]);
                    assert!(stop.command.is_none() && !stop.jump && !keys.urgent());
                }
            }
        }
    }

    #[test]
    fn a_click_only_defers_motion_that_follows_it() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;
        let now = Instant::now();
        let next = now + TICK_DURATION;
        let idle = Input {
            slot: 1,
            ..Default::default()
        };
        let click = Input {
            edit: Some(Edit::Place([15, 119, -1])),
            command: Some(Command::Use),
            ..idle
        };
        for (dx, jump) in [(1, false), (0, true), (1, true)] {
            for first in [true, false] {
                let mut keys = Controls::default();
                keys.push_frame(idle, Some(false), false);
                let tap = Input {
                    movement: [dx, 0],
                    jump,
                    ..idle
                };
                for input in if first { [tap, click] } else { [click, tap] } {
                    keys.push_frame(input, Some(input.jump), false);
                }
                keys.push_frame(idle, Some(false), false);
                let select = keys.sample(now, next).unwrap().input;
                assert_eq!(select.slot, 1);
                assert_eq!(select.jump, first && jump);
                assert_eq!(
                    select.movement,
                    if first { tap.movement } else { idle.movement }
                );
                let place = keys.sample(now, next).unwrap().input;
                assert!(matches!(place.command, Some(Command::Use)));
                assert!(!place.jump);
                assert_eq!(place.movement, [0, 0]);
                if !first {
                    let step = keys.sample(now, next).unwrap().input;
                    assert_eq!(step.movement, tap.movement);
                    assert_eq!(step.jump, jump);
                    assert!(step.command.is_none());
                    let stop = keys.sample(now, next).unwrap().input;
                    assert_eq!(stop.movement, [0, 0]);
                    assert!(!stop.jump);
                }
                assert!(!keys.urgent());
            }
        }
    }

    #[test]
    fn a_placement_hint_cannot_override_an_explicit_action() {
        use rustcraft_survival::life::Command;
        for (command, uses_stance) in [
            (None, true),
            (Some(Command::RepeatUse), true),
            (Some(Command::Attack), false),
            (Some(Command::EndMeal), false),
        ] {
            let mut buffer = InputBuffer::default();
            buffer.push(Input {
                edit: Some(rustcraft_net::Edit::Place([0, 1, 2])),
                descend: true,
                command,
                ..Default::default()
            });
            buffer.push(Input::default());
            assert_eq!(buffer.sample().descend, uses_stance);
        }
    }

    #[test]
    fn archaeology_brush_samples_the_current_aim_once_per_send() {
        use rustcraft_survival::life::Command;
        let mut c = Controls::default();
        let now = Instant::now();
        let aim = |command, yaw| Input {
            command,
            yaw,
            ..Default::default()
        };
        c.push_frame(aim(Some(Command::Use), 0.), None, true);
        for _ in 0..120 {
            c.push_frame(aim(Some(Command::RepeatUse), 0.8), None, true);
        }
        assert!(matches!(
            c.sample(now, now).unwrap().input.command,
            Some(Command::Use)
        ));
        for _ in 1..96 {
            let input = c.sample(now, now).unwrap().input;
            assert!(matches!(input.command, Some(Command::RepeatUse)));
            assert_eq!(input.yaw, 0.8);
        }
        c.push_frame(Input::default(), None, false);
        assert!(c.sample(now, now).unwrap().input.command.is_none());
    }

    #[test]
    fn jump_press_expires_on_send_or_suppression_even_with_queued_actions() {
        let now = Instant::now();
        let next = now + TICK_DURATION;
        for suppress in [true, false] {
            let mut c = Controls::default();
            let held = Input {
                jump: true,
                slot: 1,
                ..Default::default()
            };
            // Simulate backpressure. No sampling until both slot edges arrive.
            assert!(c.push_frame(held, Some(true), false));
            c.push_frame(Input { slot: 2, ..held }, Some(false), false);
            c.push_frame(
                Input {
                    slot: 2,
                    ..Default::default()
                },
                (!suppress).then_some(false),
                false,
            );
            let first = c.sample(next, next).unwrap().input;
            assert_eq!(first.slot, 1);
            assert_eq!(first.jump, !suppress);
            let second = c.sample(next, next).unwrap().input;
            assert_eq!(second.slot, 2);
            assert!(!second.jump);
            c.push_frame(held, Some(true), false);
            assert!(c.sample(next, next).unwrap().input.jump);
            assert!(c.sample(next, next).unwrap().input.jump);
            c.push_frame(Input::default(), Some(false), false);
            assert!(!c.sample(next, next).unwrap().input.jump);
        }
    }

    #[test]
    fn batch_retires_stale_controls_without_sending_a_catchup_burst() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        for step in 0..MAX_PENDING {
            send(&mut pace, start + TICK_DURATION * step as u32);
        }
        let resumed = start + TICK_DURATION * 10;
        assert!(pace.acknowledge_batch(resumed, None, 0).is_err());
        assert!(pace.acknowledge_batch(resumed, None, 9).is_err());
        assert_eq!(pace.acknowledge_batch(resumed, None, 7).unwrap(), 1);
        assert!(pace.acknowledge_batch(resumed, None, 2).is_err());
        assert_eq!(pace.acknowledge_batch(resumed, None, 1).unwrap(), 0);
        send(&mut pace, resumed);
        assert_eq!(pace.deadline(), Some(resumed + TICK_DURATION));
    }

    #[test]
    fn rapid_clicks_preserve_aim_and_slot_before_deadline() {
        use rustcraft_survival::life::Command;
        let mut controls = Controls::default();
        let now = Instant::now();
        let deadline = now + TICK_DURATION;
        for slot in 0..8 {
            assert_eq!(
                slot == 0,
                controls.push(Input {
                    slot,
                    yaw: f32::from(slot),
                    command: Some(Command::Use),
                    ..Default::default()
                })
            );
        }
        for slot in 0..8 {
            let sample = controls.sample(now, deadline).unwrap().input;
            assert_eq!(sample.slot, slot);
            assert_eq!(sample.yaw, f32::from(slot));
            assert!(matches!(sample.command, Some(Command::Use)));
        }
        assert!(controls.sample(now, deadline).is_none());
    }

    #[test]
    fn mining_tap_and_target_changes_wake_but_held_frames_do_not() {
        use rustcraft_net::Edit;
        let now = Instant::now();
        let next = now + TICK_DURATION;
        let mut c = Controls::default();
        let mine = |x| Input {
            edit: Some(Edit::Mine([x, 1, 2])),
            ..Default::default()
        };
        assert!(c.push(mine(1)));
        c.push(Input::default());
        assert!(matches!(
            c.sample(now, next).unwrap().input.edit,
            Some(Edit::Mine([1, 1, 2]))
        ));
        assert!(c.sample(now, next).unwrap().input.edit.is_none());
        for x in [1, 2] {
            assert!(c.push(mine(x)));
            assert!(c.sample(now, next).unwrap().input.edit.is_some());
            assert!(!c.push(mine(x)));
            assert!(c.sample(now, next).is_none());
        }
    }

    #[test]
    fn backpressure_preserves_release_before_repeated_attacks_and_target_changes() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;
        let now = Instant::now();
        let next = now + TICK_DURATION;
        let mut c = Controls::default();
        let attack = Input {
            command: Some(Command::Attack),
            edit: Some(Edit::Mine([1, 2, 3])),
            ..Default::default()
        };
        c.push(attack);
        c.sample(now, next).unwrap();
        for _ in 0..3 {
            c.push(Input::default());
            c.push(attack);
        }
        for x in [2, 1] {
            c.push(Input {
                edit: Some(Edit::Mine([x, 2, 3])),
                ..Default::default()
            });
        }
        for _ in 0..3 {
            let up = c.sample(now, next).unwrap().input;
            assert!(up.edit.is_none() && up.command.is_none());
            let down = c.sample(now, next).unwrap().input;
            assert!(matches!(down.command, Some(Command::Attack)));
            assert!(matches!(down.edit, Some(Edit::Mine([1, 2, 3]))));
        }
        for x in [2, 1] {
            let changed = c.sample(now, next).unwrap().input;
            assert!(matches!(changed.edit, Some(Edit::Mine([i, 2, 3])) if i == x));
            assert!(changed.command.is_none());
        }
        assert!(c.sample(now, next).is_none());
    }

    fn stall_during(changes: impl IntoIterator<Item = Input>) -> VecDeque<SampledInput> {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;
        let now = Instant::now();
        let mut c = Controls::default();
        let mut pace = Pace::new(now);
        for _ in 0..MAX_PENDING {
            c.push(Input::default());
            pace.sent(now, c.sample(now, now).unwrap());
        }
        let place = Input {
            command: Some(Command::Use),
            edit: Some(Edit::Place([15, 119, -1])),
            yaw: 1.25,
            ..Default::default()
        };
        c.push_frame(place, Some(false), false);
        let press = c.sequence();
        for change in changes {
            c.push_frame(change, Some(change.jump && !c.jump_held), false);
        }
        let use_item = Input {
            slot: 4,
            edit: None,
            ..place
        };
        c.push_frame(use_item, Some(false), false);
        assert!(pace.deadline_for(&c).is_none());
        let resumed = now + Duration::from_secs(2);
        pace.acknowledge_batch(resumed, None, MAX_PENDING as u8)
            .unwrap();
        assert_eq!(pace.acknowledged, press - 1);
        let first = c.sample(resumed, resumed).unwrap();
        assert_eq!(first.sequence, press, "lost placement to {:?}", first.input);
        assert!(matches!(first.input.command, Some(Command::Use)));
        assert!(matches!(first.input.edit, Some(Edit::Place([15, 119, -1]))));
        assert_eq!((first.input.yaw, first.input.slot), (place.yaw, place.slot));

        let mut rest = VecDeque::new();
        while let Some(sent) = c.sample(resumed, resumed + TICK_DURATION) {
            rest.push_back(sent);
            assert!(rest.len() < MAX_PENDING);
        }
        let last = rest.pop_back().unwrap();
        assert_eq!((last.sequence, last.input.slot), (c.sequence(), 4));
        assert!(matches!(last.input.command, Some(Command::Use)));
        rest
    }

    #[test]
    fn a_mining_sweep_keeps_the_clicks_interruption_and_release() {
        use rustcraft_net::Edit;
        use rustcraft_survival::life::Command;
        for jump in [false, true] {
            let sweep = (0..=120).map(|i| Input {
                jump,
                command: (i == 0).then_some(Command::Attack),
                edit: Some(Edit::Mine([i % 5, 2, 3])),
                yaw: i as f32 / 100.,
                ..Default::default()
            });
            let mut sent = stall_during(sweep.chain([Input::default()]));
            let start = sent.pop_front().unwrap().input;
            assert!(matches!(start.command, Some(Command::Attack)));
            assert!(matches!(start.edit, Some(Edit::Mine([0, 2, 3]))));
            let release = sent.pop_back().unwrap().input;
            assert!(release.command.is_none() && release.edit.is_none() && !release.jump);
            assert_eq!(start.jump, jump);
            assert!(sent.len() <= 3);
            assert!(
                sent.iter()
                    .all(|s| s.input.command.is_none() && s.input.jump == jump)
            );
            assert!(matches!(
                sent.front().unwrap().input.edit,
                Some(Edit::Mine([1, 2, 3]))
            ));
            let end = sent.back().unwrap().input;
            assert!(matches!(end.edit, Some(Edit::Mine([0, 2, 3]))));
            assert_eq!(end.yaw, 1.2);
        }
    }

    #[test]
    fn fast_scrolling_keeps_the_clicks_and_the_switch_away_and_back() {
        let sent = stall_during((1..=120).map(|i| Input {
            slot: i % 2,
            ..Default::default()
        }));
        assert!(
            sent.iter()
                .all(|s| s.input.command.is_none() && s.input.edit.is_none())
        );
        assert!(sent.len() <= 3);
        assert_eq!(sent.front().unwrap().input.slot, 1);
        assert_eq!(sent.back().unwrap().input.slot, 0);
    }

    #[test]
    fn retire_only_the_input_sequences_sent_in_this_batch() {
        let now = Instant::now();
        let mut pace = Pace::new(now);
        let mut c = Controls::default();
        for slot in [1, 1, 1, 2, 3] {
            c.push(Input {
                slot,
                ..Default::default()
            });
        }
        assert_eq!(c.sequence(), 5);
        for expected in [1, 4, 5] {
            let sample = c.sample(now, now).unwrap();
            assert_eq!(sample.sequence, expected);
            pace.sent(now, sample);
        }
        assert_eq!(pace.acknowledge_batch(now, None, 2).unwrap(), 1);
        assert_eq!(pace.acknowledged, 4);
        assert_eq!(pace.acknowledge_batch(now, None, 1).unwrap(), 0);
        assert_eq!(pace.acknowledged, 5);
    }

    fn send(pace: &mut Pace, now: Instant) {
        assert!(pace.deadline().is_some_and(|t| t <= now));
        pace.sent(now, SampledInput::default());
    }

    #[test]
    fn movement_changes_wake_once_and_coalesce_without_repeating_actions() {
        let now = Instant::now();
        let deadline = now + TICK_DURATION;
        let mut controls = Controls::default();
        let right = Input {
            movement: [1, 0],
            ..Default::default()
        };
        let left = Input {
            movement: [-1, 0],
            ..Default::default()
        };
        let toggle = rustcraft_survival::life::Command::ToggleFlight;
        assert!(controls.push(Input {
            command: Some(toggle),
            ..right
        }));
        assert!(!controls.push(right));
        let pressed = controls.sample(now, deadline).unwrap();
        assert!(pressed.turned.is_none());
        assert!(pressed.input.command.is_some());
        assert!(controls.sample(now, deadline).is_none());
        assert!(controls.push(left));
        assert!(!controls.push(left));
        let reversed = controls.sample(now, deadline).unwrap();
        assert!(reversed.turned.is_some());
        assert_eq!(reversed.input.movement, left.movement);
        // A wake-up can arrive after the player has already changed back.
        assert!(controls.push(right));
        assert!(!controls.push(left));
        assert!(controls.sample(now, deadline).is_none());
        assert!(controls.push(Input {
            command: Some(toggle),
            yaw: 1.5,
            ..left
        }));
        assert!(controls.push(Input::default()));
        let stop = controls.sample(now, deadline).unwrap();
        assert!(stop.turned.is_none());
        assert_eq!(stop.input.movement, [0, 0]);
        assert!(stop.input.command.is_some());
        assert_eq!(stop.input.yaw, 1.5);
        let idle = controls.sample(deadline, deadline).unwrap();
        assert!(idle.turned.is_none());
        assert!(idle.input.command.is_none());
    }

    #[test]
    fn a_delayed_reply_cannot_hold_the_earlier_direction_past_a_tap_and_release() {
        let now = Instant::now();
        let mut pace = Pace::new(now);
        pace.limit = 4;
        let mut controls = Controls::default();
        for step in 0..3 {
            send(&mut pace, now + TICK_DURATION * step);
        }
        let start = now + 3 * TICK_DURATION;
        for (index, axis) in [1, -1, 0].into_iter().enumerate() {
            let at = start + Duration::from_millis(index as u64 * 34);
            let input = Input {
                movement: [0, axis],
                ..Default::default()
            };
            assert!(controls.push(input));
            let deadline = pace.deadline_for(&controls).unwrap();
            let sample = controls.sample(at, deadline).unwrap();
            assert_eq!(sample.input.movement, input.movement);
            pace.sent(at, sample);
            // Neither stable controls nor a stalled timer create extra sends.
            assert!(!controls.push(input));
            assert!(pace.deadline_for(&controls).is_none());
        }
        assert_eq!(pace.sent.len(), 6);
        assert_eq!(pace.limit, 4);
        assert_eq!(
            pace.acknowledge_batch(start + 3 * TICK_DURATION, None, 6)
                .unwrap(),
            0
        );
    }

    #[test]
    fn a_whole_tap_in_one_draw_can_wake_a_paced_sender_but_a_menu_cancels_it() {
        let now = Instant::now();
        for suppressed in [false, true] {
            let mut pace = Pace::new(now);
            let mut controls = Controls::default();
            pace.limit = 2;
            send(&mut pace, now);
            send(&mut pace, now + TICK_DURATION);
            let walk = Input {
                movement: [1, 0],
                ..Default::default()
            };
            controls.push_frame(walk, Some(false), false);
            controls.push_frame(Input::default(), (!suppressed).then_some(false), false);
            let at = now + TICK_DURATION + Duration::from_millis(4);
            if suppressed {
                controls.push_frame(Input::default(), Some(false), false);
            } else {
                for axis in [1, 0] {
                    let deadline = pace.deadline_for(&controls).unwrap();
                    let sample = controls.sample(at, deadline).unwrap();
                    assert_eq!(sample.input.movement, [axis, 0]);
                    pace.sent(at, sample);
                }
            }
            assert!(pace.deadline_for(&controls).is_none());
            assert_eq!(controls.sample(at, at).unwrap().input.movement, [0, 0]);
        }
    }

    #[test]
    fn an_exhausted_transport_retains_a_reversal_followed_by_neutral_input() {
        let now = Instant::now();
        let mut pace = Pace::new(now);
        let mut controls = Controls::default();
        let walk = |direction| Input {
            movement: [0, direction],
            ..Default::default()
        };
        for step in 0..MAX_PENDING {
            let at = now + TICK_DURATION * step as u32;
            controls.push(walk(1));
            pace.sent(at, controls.sample(at, at).unwrap());
        }
        controls.push(walk(-1));
        controls.push(walk(0));
        assert!(pace.deadline_for(&controls).is_none());
        let resumed = now + TICK_DURATION * MAX_PENDING as u32;
        pace.acknowledge_batch(resumed, None, 2).unwrap();
        for direction in [-1, 0] {
            let at = pace.deadline_for(&controls).unwrap();
            let sample = controls.sample(resumed, at).unwrap();
            assert_eq!(sample.input.movement, [0, direction]);
            pace.sent(resumed, sample);
        }
        assert_eq!(pace.sent.len(), MAX_PENDING);
        assert!(pace.deadline_for(&controls).is_none());
        assert!(!controls.urgent());
    }

    #[test]
    fn a_jump_and_its_release_use_spare_capacity_once() {
        let now = Instant::now();
        let mut pace = Pace::new(now);
        let mut controls = Controls::default();
        pace.limit = 2;
        send(&mut pace, now);
        send(&mut pace, now + TICK_DURATION);
        for jump in [true, false] {
            let input = Input {
                jump,
                ..Default::default()
            };
            assert!(controls.push_frame(input, Some(jump), false));
            let at = now + 2 * TICK_DURATION;
            let sample = controls
                .sample(at, pace.deadline_for(&controls).unwrap())
                .unwrap();
            assert_eq!(sample.input.jump, jump);
            pace.sent(at, sample);
            assert!(!controls.push_frame(input, Some(false), false));
            assert!(pace.deadline_for(&controls).is_none());
        }
    }

    #[test]
    fn a_full_queue_drains_after_a_stop_but_allows_an_early_restart() {
        let now = Instant::now();
        let mut pace = Pace::new(now);
        let mut controls = Controls::default();
        let walk = Input {
            movement: [0, 1],
            ..Default::default()
        };
        pace.limit = 2;
        controls.push(walk);
        pace.sent(now, controls.sample(now, pace.deadline().unwrap()).unwrap());
        let release = now + Duration::from_millis(15);
        assert!(controls.push(Input::default()));
        let stop = controls.sample(release, pace.deadline().unwrap()).unwrap();
        assert!(matches!(pace.sent(release, stop), Update::Sent(at, _) if at == release));
        assert!(pace.deadline().is_none());
        assert!(controls.push(walk));
        let resumed = now + TICK_DURATION;
        pace.acknowledge(resumed, Some(Duration::from_millis(3)))
            .unwrap();
        let deadline = pace.deadline().unwrap();
        assert!(deadline > resumed);
        let sample = controls.sample(resumed, deadline).unwrap();
        assert_eq!(sample.input.movement, walk.movement);
        pace.sent(resumed, sample);
        assert!(pace.deadline().is_none());
        assert_eq!(pace.next, resumed + TICK_DURATION);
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
    fn quic_stall_does_not_budget_both_the_gap_and_the_rtt_spike() {
        for (rtt, expected) in [(90, 5), (210, 6), (270, 7), (310, MAX_PENDING)] {
            let start = Instant::now();
            let mut pace = Pace::new(start);
            send(&mut pace, start);
            pace.acknowledge(start + TICK_DURATION, Some(Duration::from_millis(60)))
                .unwrap();
            send(&mut pace, start + TICK_DURATION);
            let resumed = start + TICK_DURATION * 7;
            pace.acknowledge(resumed, Some(Duration::from_millis(rtt)))
                .unwrap();
            assert_eq!(pace.limit, expected);
            for i in 0..expected {
                send(&mut pace, resumed + TICK_DURATION * i as u32);
            }
            assert!(pace.deadline().is_none());
        }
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
    fn a_new_heading_never_inherits_an_overdue_repeat_deadline() {
        let start = Instant::now();
        for (jump, descend) in [(false, false), (true, false), (false, true)] {
            let mut pace = Pace::new(start);
            let mut controls = Controls::default();
            let held = Input {
                jump,
                descend,
                ..Default::default()
            };
            controls.push_frame(held, Some(jump), false);
            pace.sent(start, controls.sample(start, start).unwrap());
            pace.acknowledge(start + Duration::from_millis(10), None)
                .unwrap();

            // The browser drew late. A tap arrives after the previous
            // sample was due. An old deadline could repeat it before key-up.
            for axis in [1, -1] {
                let deadline = pace.deadline().unwrap();
                let now = deadline + Duration::from_millis(17);
                let walk = Input {
                    movement: [0, axis],
                    ..held
                };
                assert!(controls.push(walk));
                pace.sent(now, controls.sample(now, deadline).unwrap());
                pace.acknowledge(now + Duration::from_millis(10), None)
                    .unwrap();
                assert!(!controls.push(walk));
                let draw = now + Duration::from_millis(34);
                assert!(controls.sample(draw, pace.deadline().unwrap()).is_none());
                assert_eq!(pace.deadline(), Some(now + TICK_DURATION));
            }
        }
    }

    #[test]
    fn a_browser_drawing_at_32_hz_still_sends_twenty_inputs_per_second() {
        let start = Instant::now();
        for movement in [[0, 0], [0, 1]] {
            let mut pace = Pace::new(start);
            let mut samples = 0;
            for draw in 0..32 {
                let now = start + Duration::from_secs_f64(draw as f64 / 32.);
                if !pace.sent.is_empty() {
                    pace.acknowledge(now, None).unwrap();
                }
                if pace.deadline().is_some_and(|at| at <= now) {
                    pace.sent(
                        now,
                        SampledInput {
                            input: Input {
                                movement,
                                ..Default::default()
                            },
                            ..Default::default()
                        },
                    );
                    samples += 1;
                }
            }
            assert_eq!(samples, 20);
            assert_eq!(pace.deadline(), Some(start + Duration::from_secs(1)));
        }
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
