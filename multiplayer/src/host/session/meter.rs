//! Diagnostic timestamps for a single ordered connection. The host clock
//! is independent of the client, so only durations can be compared.
use crate::{MAX_ACKNOWLEDGED, host::stamp};

#[derive(Default)]
pub(super) struct Meter {
    requests: [[u64; 4]; MAX_ACKNOWLEDGED as usize],
    pub clock: u64,
    pub changed: u64,
    pub locked: u64,
}

impl Meter {
    pub fn admitted(&mut self, i: u8, arrival: u64, start: u64, read: u64) {
        self.requests[i as usize] = [arrival, start, read, stamp()];
    }

    pub fn report(&self, session: u32, seq: &mut u64, count: u8, tick: u64, view: u64) {
        let end = stamp();
        let (clock, changed, locked) = (self.clock, self.changed, self.locked);
        for &[arrival, start, read, queued] in &self.requests[..count as usize] {
            eprintln!("RCT,arrival,{session},{seq},{arrival}");
            eprintln!(
                "RCT,req,{session},{seq},{tick},{start},{read},{queued},{clock},{changed},{locked},{view},{end}"
            );
            *seq += 1;
        }
    }
}
