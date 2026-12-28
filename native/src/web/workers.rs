//! Cooperative fallback for browsers without shared Wasm memory. Keep the same
//! terrain tickets and priority order, but yield to the browser between batches.
use std::collections::VecDeque;

pub(crate) struct Workers<J, R> {
    jobs: VecDeque<J>,
    run: fn(J) -> R,
}
impl<J, R> Workers<J, R> {
    pub(crate) fn new(_: usize, run: fn(J) -> R) -> Self {
        Self {
            jobs: VecDeque::new(),
            run,
        }
    }
    pub(crate) fn available(&self) -> bool {
        self.jobs.len() < 3
    }
    pub(crate) fn outstanding(&self) -> usize {
        self.jobs.len()
    }
    pub(crate) fn submit(&mut self, job: J) {
        self.jobs.push_back(job);
    }
    pub(crate) fn retain(&mut self, keep: impl FnMut(&J) -> bool) {
        self.jobs.retain(keep);
    }
    pub(crate) fn poll(&mut self) -> Option<R> {
        self.jobs.pop_front().map(self.run)
    }
}
