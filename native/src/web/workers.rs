//! Isolate expensive terrain work, keeping WebGPU, publication, live input,
//! installs and pending jobs on the frame thread. A failed Worker can never
//! consume a ticket. The stream simply replays its unconsumed snapshots.
use super::{
    Finished, Queued, WorkerTime,
    packet::{self, Cache},
};
use std::{cell::RefCell, collections::VecDeque};
use wasm_bindgen::{JsCast, prelude::*};
use web_time::Instant;

#[wasm_bindgen(module = "/src/web/terrain.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    fn terrain_start(module: JsValue) -> Result<JsValue, JsValue>;
    fn terrain_stop(worker: &JsValue);
    #[wasm_bindgen(catch)]
    fn terrain_send(worker: &JsValue, bytes: &[u8]) -> Result<(), JsValue>;
    fn terrain_receive(worker: &JsValue) -> JsValue;
    fn terrain_memory(worker: &JsValue) -> usize;
}

#[wasm_bindgen]
pub fn terrain_job(bytes: &[u8]) -> Vec<u8> {
    thread_local! { static SNAPSHOTS: RefCell<Cache> = RefCell::new(Cache::default()); }
    SNAPSHOTS
        .with_borrow_mut(|cache| cache.execute(bytes))
        .unwrap_or_default()
}

struct Worker {
    handle: JsValue,
    cache: Cache,
}
impl Drop for Worker {
    fn drop(&mut self) {
        terrain_stop(&self.handle);
    }
}
struct Pending {
    serial: u32,
    job: Queued,
    encode_us: u64,
    input: usize,
}

type ResultAndTime = (Finished, WorkerTime);
pub(super) struct Workers {
    active: Option<Worker>,
    started: bool,
    next: u32,
    pending: VecDeque<Pending>,
    fallback: fn(Queued) -> ResultAndTime,
    lit: Option<(rustcraft_voxel::lighting::ColumnLight, u64)>,
    ran_inline: bool,
}
impl Workers {
    pub(super) fn new(_: usize, fallback: fn(Queued) -> ResultAndTime) -> Self {
        Self {
            active: None,
            started: false,
            next: 0,
            pending: VecDeque::new(),
            fallback,
            lit: None,
            ran_inline: false,
        }
    }
    pub(super) fn begin_frame(&mut self) {
        self.ran_inline = false;
    }
    pub(super) fn available(&self) -> bool {
        self.pending.len() < 3
    }
    pub(super) fn outstanding(&self) -> usize {
        self.pending.len()
    }
    pub(super) fn submit(&mut self, job: Queued) {
        assert!(self.available());
        let start = Instant::now();
        // Start lazily. The title panorama and playable worlds have separate streams.
        // Try once per stream. After a failure replay pending jobs in order.
        if !self.started {
            self.started = true;
            self.active = terrain_start(wasm_bindgen::module())
                .ok()
                .map(|handle| Worker {
                    handle,
                    cache: Cache::default(),
                });
        }
        let serial = self.next;
        self.next = self.next.wrapping_add(1);
        let input = self.active.as_mut().and_then(|worker| {
            let bytes = worker.cache.encode(serial, &job.2)?;
            terrain_send(&worker.handle, &bytes).ok()?;
            Some(bytes.len())
        });
        if input.is_none() {
            self.active = None;
        }
        self.pending.push_back(Pending {
            serial,
            job,
            encode_us: start.elapsed().as_micros() as u64,
            input: input.unwrap_or(0),
        });
    }
    pub(super) fn poll(&mut self) -> Option<ResultAndTime> {
        let next = self.pending.front()?;
        if let Some(worker) = &mut self.active {
            let start = Instant::now();
            let value = terrain_receive(&worker.handle);
            if value.is_undefined() {
                return None;
            }
            if let Some(bytes) = value.dyn_ref::<js_sys::Uint8Array>()
                && bytes.length() as usize <= packet::MAX_OUTPUT
                && let Some((finished, work_us)) =
                    packet::decode(next.serial, &next.job.2, &bytes.to_vec())
            {
                worker.cache.received(next.serial, &finished);
                let elapsed = next.job.0.elapsed().as_micros() as u64;
                let time = WorkerTime {
                    work_us,
                    wait_us: elapsed.saturating_sub(work_us),
                    transfer: super::Transfer {
                        remote: 1,
                        input: next.input,
                        output: bytes.length() as usize,
                        encode_us: next.encode_us,
                        decode_us: start.elapsed().as_micros() as u64,
                        peak: terrain_memory(&worker.handle),
                        ..Default::default()
                    },
                };
                let pending = self.pending.pop_front().unwrap();
                if pending.job.1.strong_count() == 0 {
                    return Some((Finished::Cancelled(pending.job.2), time));
                }
                return Some((finished, time));
            }
            // Failed, malformed, timed out or out of order. A fresh scene
            // creates a new Worker. Drop this one before replaying anything.
            self.active = None;
        }
        if self.ran_inline {
            return None;
        }
        self.ran_inline = true;
        // On restricted browsers bound each synchronous poll to one
        // generation, one light solve, or one mesh. Retain the same ticket
        // across both mesh phases so a pending edit still cancels it.
        if let super::Job::Mesh {
            ticket,
            pos,
            columns,
        } = &next.job.2
            && next.job.1.strong_count() != 0
        {
            let [column, sides @ ..] = columns.as_ref();
            let sides = sides.each_ref().map(Some);
            let start = Instant::now();
            let Some((field, solve_us)) = self.lit.take() else {
                let field = rustcraft_voxel::lighting::ColumnLight::build(column, sides);
                self.lit = Some((field, start.elapsed().as_micros() as u64));
                return None;
            };
            let (mesh, light) = crate::terrain::quad::column_quads_lit(*pos, column, sides, field);
            let work_us = solve_us + start.elapsed().as_micros() as u64;
            let time = WorkerTime {
                work_us,
                wait_us: (next.job.0.elapsed().as_micros() as u64).saturating_sub(work_us),
                transfer: super::Transfer {
                    inline: 1,
                    ..Default::default()
                },
            };
            let result = Finished::Meshed(*ticket, *pos, mesh, light);
            self.pending.pop_front();
            return Some((result, time));
        }
        self.lit = None;
        let (result, mut time) = (self.fallback)(self.pending.pop_front()?.job);
        time.transfer.inline = 1;
        Some((result, time))
    }
}
