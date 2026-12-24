//! Opt-in native frame sampling. The application only queues numeric data.
//! A blocked disk must never turn into a long render frame.
use super::Menu;
use crate::renderer::DrawReceipt;
use serde::Serialize;
use std::{
    collections::VecDeque,
    fs::File,
    io::{self, BufWriter, Write},
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Instant,
};

#[derive(Serialize, Default)]
struct Sample {
    frame: u64,
    stage: &'static str,
    interval_us: u64,
    // Measured from selecting or creating the slot, including synchronous I/O.
    #[serde(skip_serializing_if = "Option::is_none")]
    slot_elapsed_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    first_control_us: Option<u64>,
    pacer_us: u64,
    update_us: u64,
    play_us: u64,
    simulation_us: u64,
    simulation_ticks: usize,
    changed_columns: usize,
    stream_us: u64,
    draw_us: Option<u64>,
    gpu_world_us: Option<u64>,
    input_batch_to_draw_us: Option<u64>,
    pointer_events: usize,
    camera_blocks: Option<f32>,
    turn_degrees: Option<f32>,
    meshes: usize,
    pending_jobs: usize,
    uploads: usize,
    upload_bytes: usize,
    nearby_columns: usize,
    nearby_meshes: usize,
    terrain: crate::streaming::Activity,
}

struct Current {
    batch: Instant,
    start: Instant,
    sample: Sample,
}

pub(super) struct Trace {
    tx: Option<mpsc::SyncSender<Sample>>,
    writer: Option<thread::JoinHandle<io::Result<()>>>,
    pub(super) receipt: Arc<DrawReceipt>,
    current: Option<Current>,
    delayed: VecDeque<(Sample, Option<Arc<AtomicU64>>)>,
    last: Option<(glam::Vec3, glam::Vec3)>,
    slot_start: Option<Instant>,
    sequence: u64,
    dropped: u64,
}

impl Trace {
    pub(super) fn from_env(renderer: &eframe::egui_wgpu::RenderState) -> Option<Self> {
        let path = std::env::var_os("RUSTCRAFT_FRAME_TRACE")?;
        match Self::open(Path::new(&path), Some(renderer)) {
            Ok(trace) => Some(trace),
            Err(e) => {
                eprintln!("Could not start frame trace: {e}");
                None
            }
        }
    }

    fn open(path: &Path, gpu: Option<&eframe::egui_wgpu::RenderState>) -> io::Result<Self> {
        let file = File::create_new(path)?;
        let (tx, rx) = mpsc::sync_channel(1024);
        let writer = thread::Builder::new()
            .name("frame-trace".into())
            .spawn(move || {
                let mut out = BufWriter::with_capacity(64 * 1024, file);
                for sample in rx {
                    serde_json::to_writer(&mut out, &sample)?;
                    out.write_all(b"\n")?;
                }
                out.flush()
            })?;
        Ok(Self {
            tx: Some(tx),
            writer: Some(writer),
            receipt: Arc::new(DrawReceipt::timed(gpu)),
            delayed: VecDeque::new(),
            current: None,
            last: None,
            slot_start: None,
            sequence: 0,
            dropped: 0,
        })
    }

    // Give asynchronous readbacks several submissions to arrive. An
    // unsupported or late timestamp stays null. Never wait for it.
    fn emit(&mut self) {
        let (mut sample, gpu) = self.delayed.pop_front().unwrap();
        if let Some(ns) = gpu
            .map(|slot| slot.load(Ordering::Acquire))
            .filter(|&ns| ns != 0)
        {
            sample.gpu_world_us = Some(ns / 1000);
        }
        if self.tx.as_ref().unwrap().try_send(sample).is_err() {
            self.dropped += 1;
        }
    }

    // Finalize the previous interval only after its draw callback. Capture
    // one row per input batch, even if egui runs a second layout pass.
    pub(super) fn begin(&mut self, batch: Instant, menu: Menu, input: &eframe::egui::RawInput) {
        let start = Instant::now();
        let drawn = self.receipt.take_timing();
        if let Some(mut row) = self.current.take() {
            row.sample.interval_us = (start - row.start).as_micros() as u64;
            if let Some((end, duration)) = drawn {
                row.sample.draw_us = Some(duration.as_micros() as u64);
                row.sample.input_batch_to_draw_us = Some((end - row.batch).as_micros() as u64);
            }
            let gpu = self.receipt.gpu_nanos();
            self.delayed.push_back((row.sample, gpu));
            if self.delayed.len() > 8 {
                self.emit();
            }
        }
        let stage = match menu {
            Menu::Loading => "slot_loading",
            Menu::Play => "play",
            _ => {
                self.slot_start = None;
                self.last = None;
                return;
            }
        };
        self.sequence += 1;
        let pointer_events = input
            .events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    eframe::egui::Event::MouseMoved(_) | eframe::egui::Event::PointerMoved(_)
                )
            })
            .count();
        self.current = Some(Current {
            batch,
            start,
            sample: Sample {
                frame: self.sequence,
                stage,
                slot_elapsed_us: self.slot_start.map(|t| (start - t).as_micros() as u64),
                pacer_us: (start - batch).as_micros() as u64,
                pointer_events,
                ..Default::default()
            },
        });
    }

    pub(super) fn opening_slot(&mut self) {
        self.slot_start = Some(Instant::now());
    }

    // First update accepting gameplay input. Pausing during loading ends
    // the measurement instead of charging time spent away to terrain.
    pub(super) fn control(&mut self) {
        if let (Some(start), Some(row)) = (self.slot_start.take(), &mut self.current) {
            row.sample.first_control_us = Some(start.elapsed().as_micros() as u64);
        }
    }

    pub(super) fn play(&mut self, start: Instant, stage: &'static str) {
        if let Some(row) = &mut self.current {
            row.sample.play_us += start.elapsed().as_micros() as u64;
            if row.sample.stage != "slot_loading" {
                row.sample.stage = stage;
            }
        }
    }

    pub(super) fn simulation(&mut self, start: Instant, changed_columns: usize) {
        if let Some(row) = &mut self.current {
            row.sample.simulation_us += start.elapsed().as_micros() as u64;
            row.sample.simulation_ticks += 1;
            row.sample.changed_columns += changed_columns;
        }
    }

    pub(super) fn scene(
        &mut self,
        start: Instant,
        eye: glam::Vec3,
        look: glam::Vec3,
        metrics: crate::streaming::Metrics,
    ) {
        if let Some(row) = &mut self.current {
            row.sample.stream_us += start.elapsed().as_micros() as u64;
            row.sample.pending_jobs = metrics.jobs;
            row.sample.meshes = metrics.meshes;
            row.sample.uploads += metrics.uploads;
            row.sample.upload_bytes += metrics.upload_bytes;
            row.sample.nearby_columns = metrics.nearby_columns;
            row.sample.nearby_meshes = metrics.nearby_meshes;
            // egui can run more than one layout pass between input samples.
            let work = &mut row.sample.terrain;
            let a = metrics.activity;
            work.generated += a.generated;
            work.restored += a.restored;
            work.meshed += a.meshed;
            work.discarded += a.discarded;
            work.cancelled += a.cancelled;
            work.queue_us += a.queue_us;
            work.generation_us += a.generation_us;
            work.mesh_light_us += a.mesh_light_us;
            work.discarded_us += a.discarded_us;
            work.upload_us += a.upload_us;
            if let Some((old_eye, old_look)) = self.last {
                *row.sample.camera_blocks.get_or_insert(0.) += eye.distance(old_eye);
                let angle = look.cross(old_look).length().atan2(look.dot(old_look));
                *row.sample.turn_degrees.get_or_insert(0.) += angle.to_degrees();
            }
            self.last = Some((eye, look));
        }
    }

    pub(super) fn end_update(&mut self) {
        if let Some(row) = &mut self.current {
            row.sample.update_us = row.start.elapsed().as_micros() as u64;
        }
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        while !self.delayed.is_empty() {
            self.emit();
        }
        self.tx.take();
        if self.dropped != 0 {
            eprintln!("Dropped {} frame trace samples", self.dropped);
        }
        match self.writer.take().unwrap().join() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => eprintln!("Frame trace write failed: {e}"),
            Err(_) => eprintln!("Frame trace writer stopped unexpectedly"),
        }
    }
}

#[test]
fn traces_completed_intervals_only_without_overwriting_prior_results() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("trace.jsonl");
    let mut trace = Trace::open(&path, None).unwrap();
    assert!(Trace::open(&path, None).is_err());
    let input = Default::default();
    for (index, play) in [false, true, true, false, false, true]
        .into_iter()
        .enumerate()
    {
        trace.begin(
            Instant::now(),
            if play { Menu::Play } else { Menu::Title },
            &input,
        );
        if play {
            let mut m = crate::streaming::Metrics::default();
            m.activity.generated = 4;
            m.activity.generation_us = 160;
            trace.scene(Instant::now(), glam::Vec3::ZERO, glam::Vec3::X, m);
            if index == 2 {
                trace.scene(
                    Instant::now(),
                    glam::Vec3::ZERO,
                    glam::Vec3::X,
                    Default::default(),
                );
            }
            trace.end_update();
        }
    }
    drop(trace);
    let data = std::fs::read_to_string(path).unwrap();
    let rows: Vec<serde_json::Value> = data
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[1]["terrain"]["generated"], 4);
    assert_eq!(rows[1]["terrain"]["generation_us"], 160);
    assert!(rows[0]["camera_blocks"].is_null());
    assert_eq!(rows[1]["camera_blocks"], 0.);
    assert!(rows[1]["draw_us"].is_null());
}

#[test]
fn slot_loading_is_separate_from_the_first_control_frame() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("trace.jsonl");
    let mut trace = Trace::open(&path, None).unwrap();
    let input = Default::default();
    trace.opening_slot();
    for menu in [Menu::Loading, Menu::Play, Menu::Play, Menu::Paused] {
        trace.begin(Instant::now(), menu, &input);
        if menu == Menu::Play {
            trace.control();
        }
        trace.play(Instant::now(), "play");
    }
    drop(trace);
    let data = std::fs::read_to_string(path).unwrap();
    let rows: Vec<serde_json::Value> = data
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["stage"], "slot_loading");
    assert!(rows[0]["slot_elapsed_us"].is_number());
    assert!(rows[0]["first_control_us"].is_null());
    assert_eq!(rows[1]["stage"], "play");
    assert!(rows[1]["first_control_us"].is_number());
    assert!(rows[2]["first_control_us"].is_null());
}
