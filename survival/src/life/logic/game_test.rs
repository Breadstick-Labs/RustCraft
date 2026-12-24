//! A small, block-only redstone test. There is no script or command evaluator.
//! Each dimension runs at most one test for ten seconds. Capture the endpoints
//! once, so breaking or replacing a marker cannot redirect a running test.
use super::*;

const RADIUS: i32 = 3;
const TICKS: u8 = 200;
const MAX_LOGS: usize = 32;
const MAX_MESSAGE: usize = 48;
const MODES: [Block; 4] = [
    Block::TestBlock,
    Block::TestLog,
    Block::TestFail,
    Block::TestAccept,
];

#[derive(Clone, Copy, Debug)]
pub(super) enum Action {
    Mode(Block),
    Log([u8; MAX_MESSAGE]),
    Run { optional: bool },
    Reset,
    Inspect,
}

fn valid_label(s: &str) -> bool {
    !s.trim().is_empty()
        && s.len() <= MAX_MESSAGE
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" _.-!?".contains(&b))
}

impl Edit {
    pub const TEST_HELP: &'static str = "Creative operators use /give Name 4399 or 4400 (solo @s). Aim at 4399 for /test mode start|log|fail|accept or /test log MESSAGE. Aim at 4400 for /test run [optional] or /test reset. /test inspect reads either. One Start and Accept within 3 per axis.";

    pub fn parse_test(input: &str) -> Option<Self> {
        let action = match input {
            "mode start" => Action::Mode(Block::TestBlock),
            "mode log" => Action::Mode(Block::TestLog),
            "mode fail" => Action::Mode(Block::TestFail),
            "mode accept" => Action::Mode(Block::TestAccept),
            "run" => Action::Run { optional: false },
            "run optional" => Action::Run { optional: true },
            "reset" => Action::Reset,
            "inspect" => Action::Inspect,
            _ => {
                let text = input.strip_prefix("log ")?;
                if !valid_label(text) {
                    return None;
                }
                let mut bytes = [0; MAX_MESSAGE];
                bytes[..text.len()].copy_from_slice(text.as_bytes());
                Action::Log(bytes)
            }
        };
        Some(Self(super::Action::Test(action)))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    message: String,
    high: bool,
    pulses: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Run {
    instance: Cell,
    start: Cell,
    accept: Vec<Cell>,
    fail: Vec<Cell>,
    optional: bool,
    remaining: u8,
}

fn valid_position([x, y, z]: Cell) -> bool {
    saved_cell(y) && x.unsigned_abs() <= 30_000_000 && z.unsigned_abs() <= 30_000_000
}

impl Run {
    fn capture(w: &World, instance: Cell, optional: bool) -> Result<Self, &'static str> {
        let mut start = None;
        let mut accept = Vec::new();
        let mut fail = Vec::new();
        // These blocks are never generated. Ignore unedited terrain, including
        // unloaded neighbors, without materializing any new columns.
        for offset in cells([2 * RADIUS + 1; 3]) {
            let q = shift(shift(instance, offset, 1), [RADIUS; 3], -1);
            match w.edited_block(q) {
                Some(Block::TestBlock) => {
                    if start.replace(q).is_some() {
                        return Err("Multiple Start blocks within 3 blocks");
                    }
                }
                Some(Block::TestAccept) => accept.push(q),
                Some(Block::TestFail) => fail.push(q),
                _ => {}
            }
        }
        if accept.is_empty() {
            return Err("Place an Accept within 3 blocks");
        }
        Ok(Self {
            instance,
            start: start.ok_or("Place a Start within 3 blocks")?,
            accept,
            fail,
            optional,
            remaining: TICKS,
        })
    }

    fn valid(&self) -> bool {
        let mut unique = BTreeSet::from([self.instance]);
        valid_position(self.instance)
            && (1..=TICKS).contains(&self.remaining)
            && !self.accept.is_empty()
            && std::iter::once(&self.start)
                .chain(&self.accept)
                .chain(&self.fail)
                .all(|&q| {
                    valid_position(q)
                        && unique.insert(q)
                        && (0..3).all(|i| q[i].abs_diff(self.instance[i]) <= RADIUS as u32)
                })
    }

    fn intact(&self, w: &World) -> bool {
        w.edited_block(self.instance) == Some(Block::TestRunning)
            && w.edited_block(self.start) == Some(Block::TestBlock)
            && self
                .accept
                .iter()
                .all(|&q| w.edited_block(q) == Some(Block::TestAccept))
            && self
                .fail
                .iter()
                .all(|&q| w.edited_block(q) == Some(Block::TestFail))
    }

    fn failure(&self) -> Block {
        if self.optional {
            Block::TestOptionalFailed
        } else {
            Block::TestFailed
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tests {
    #[serde(deserialize_with = "restore_run")]
    run: Option<Run>,
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "restore_logs"
    )]
    logs: BTreeMap<Cell, Log>,
}

fn restore_run<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Run>, D::Error> {
    let run = Option::<Run>::deserialize(d)?;
    if run.as_ref().is_some_and(|r| !r.valid()) {
        return Err(serde::de::Error::custom("Invalid game test bounds"));
    }
    Ok(run)
}

fn restore_logs<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Cell, Log>, D::Error> {
    let mut logs = BTreeMap::new();
    for (p, log) in Vec::<(Cell, Log)>::deserialize(d)? {
        if logs.len() >= MAX_LOGS
            || !valid_position(p)
            || !valid_label(&log.message)
            || logs.insert(p, log).is_some()
        {
            return Err(serde::de::Error::custom("Invalid game test log"));
        }
    }
    Ok(logs)
}

impl Tests {
    pub(super) fn empty(&self) -> bool {
        self.logs.is_empty() && self.run.is_none()
    }
}

impl Life {
    pub(super) fn use_test(&mut self, w: &mut World, p: Cell, b: Block) -> bool {
        let action = if let Some(mode) = b.test_mode() {
            Action::Mode(MODES[(usize::from(mode) + 1) % 4])
        } else if b == Block::TestInstanceBlock {
            Action::Run { optional: false }
        } else {
            Action::Reset
        };
        self.edit_test(w, p, b, action).is_ok()
    }

    pub(super) fn edit_test(
        &mut self,
        w: &mut World,
        p: Cell,
        b: Block,
        action: Action,
    ) -> Result<String, &'static str> {
        if !valid_position(p) {
            return Err("Outside test bounds");
        }
        match action {
            Action::Mode(_) | Action::Log(_) if b.test_mode().is_some() => {
                let next = match action {
                    Action::Mode(mode) => mode,
                    _ => Block::TestLog,
                };
                let logs = &self.logic.tests.logs;
                if next == Block::TestLog && logs.len() >= MAX_LOGS && !logs.contains_key(&p) {
                    return Err("Remove an existing test log first");
                }
                if next != b && !self.change(w, p, next) {
                    return Err("Cannot change test mode");
                }
                if next == Block::TestLog {
                    let log = self.logic.tests.logs.entry(p).or_insert_with(|| Log {
                        message: "Test signal".into(),
                        high: false,
                        pulses: 0,
                    });
                    if let Action::Log(bytes) = action {
                        log.message = String::from_utf8_lossy(&bytes)
                            .trim_end_matches('\0')
                            .to_owned();
                    }
                }
            }
            Action::Run { optional } if b.test_status().is_some() => {
                if self.logic.tests.run.is_some() || b == Block::TestRunning {
                    return Err("Reset the running test first");
                }
                let run = Run::capture(w, p, optional)?;
                if !run.valid() || !self.change(w, p, Block::TestRunning) {
                    return Err("Invalid test volume");
                }
                self.machines.test_source(w, Some(run.start));
                self.logic.tests.run = Some(run);
            }
            Action::Reset if b.test_status().is_some() => {
                self.change(w, p, Block::TestInstanceBlock);
            }
            Action::Inspect if b.test_mode().is_some() || b.test_status().is_some() => {}
            _ => return Err("Aim at the matching test block. Use /test help"),
        }
        let current = at(w, p);
        if current == Block::TestLog
            && let Some(log) = self.logic.tests.logs.get(&p)
        {
            return Ok(format!("Log “{}” · pulses {}", log.message, log.pulses));
        }
        if let Some(run) = self.logic.tests.run.as_ref().filter(|r| r.instance == p) {
            return Ok(format!("Running, {} ticks left", run.remaining));
        }
        Ok(match current {
            Block::TestBlock => "Start",
            Block::TestLog => "Log",
            Block::TestFail => "Fail",
            Block::TestAccept => "Accept",
            Block::TestInstanceBlock => "Ready",
            Block::TestRunning => "Interrupted. Use /test reset",
            Block::TestPassed => "Passed",
            Block::TestFailed => "Failed",
            Block::TestOptionalFailed => "Optional test failed",
            _ => return Err("Aim at a test block"),
        }
        .into())
    }

    pub(in crate::life) fn forget_test(&mut self, w: &mut World, p: Cell) {
        self.logic.tests.logs.remove(&p);
        let Some(run) = self.logic.tests.run.as_ref() else {
            return;
        };
        if p == run.instance || p == run.start || run.accept.contains(&p) || run.fail.contains(&p) {
            let result = run.failure();
            self.finish_test(w, result);
        }
    }

    fn finish_test(&mut self, w: &mut World, result: Block) {
        if let Some(run) = self.logic.tests.run.take() {
            self.machines.test_source(w, None);
            if w.edited_block(run.instance) == Some(Block::TestRunning) {
                self.change(w, run.instance, result);
            }
        }
    }

    // Restore the transient power source before the first machine sample on reload.
    pub(in crate::life) fn prepare_test(&mut self, w: &mut World) {
        if let Some(run) = &self.logic.tests.run {
            if run.intact(w) {
                self.machines.test_source(w, Some(run.start));
            } else {
                self.finish_test(w, run.failure());
            }
        }
    }

    pub(in crate::life) fn step_test(&mut self, w: &mut World) {
        self.logic.tests.logs.retain(|&p, log| {
            if w.edited_block(p) != Some(Block::TestLog) {
                return false;
            }
            let high = self.machines.adjacent(w, p) > 0;
            if high && !log.high {
                log.pulses = log.pulses.saturating_add(1);
                eprintln!("[Game test {p:?}] {}", log.message);
            }
            log.high = high;
            true
        });
        let Some(run) = self.logic.tests.run.as_mut() else {
            return;
        };
        run.remaining -= 1;
        // Resolve simultaneous signals deterministically, with failure first.
        let result = if run.fail.iter().any(|&q| self.machines.adjacent(w, q) > 0) {
            run.failure()
        } else if run.accept.iter().any(|&q| self.machines.adjacent(w, q) > 0) {
            Block::TestPassed
        } else if run.remaining == 0 {
            run.failure()
        } else {
            return;
        };
        self.finish_test(w, result);
    }
}
