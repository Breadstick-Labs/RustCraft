//! Opt-in native world-pass timestamps. Render to the existing scaled-world
//! target even at 100% so tile GPUs can time whole pass boundaries. The
//! subsequent composite, menus and display presentation are outside the pair.
use super::RenderState;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

const BYTES: u64 = 2 * wgpu::QUERY_SIZE as u64;
type Pool = Arc<Mutex<Vec<wgpu::Buffer>>>;

pub(super) struct Timer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    period_ns: f64,
    free: Pool,
    pending: Mutex<Option<wgpu::Buffer>>,
}

impl Timer {
    pub(super) fn new(state: &RenderState) -> Option<Self> {
        let device = &state.device;
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("World timestamps"),
                size: BYTES,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("World"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            resolve: buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
            period_ns: state.queue.get_timestamp_period().into(),
            free: Arc::new(Mutex::new(
                (0..8)
                    .map(|_| buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ))
                    .collect(),
            )),
            pending: Mutex::default(),
        })
    }

    pub(super) fn writes(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.queries,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        }
    }

    pub(super) fn resolve(&self, encoder: &mut wgpu::CommandEncoder) {
        let mut pending = self.pending.lock().unwrap();
        // Repeated layout passes in one frame share a destination.
        if pending.is_none() {
            *pending = self.free.lock().unwrap().pop();
        }
        if let Some(dst) = pending.as_ref() {
            encoder.resolve_query_set(&self.queries, 0..2, &self.resolve, 0);
            encoder.copy_buffer_to_buffer(&self.resolve, 0, dst, 0, BYTES);
        }
    }

    /// Called from the next input batch, after eframe submitted the copy.
    /// Mapping is asynchronous. No polling or waiting in the frame loop.
    pub(super) fn read(&self) -> Option<Arc<AtomicU64>> {
        let buffer = self.pending.lock().unwrap().take()?;
        let ns = Arc::new(AtomicU64::default());
        let result = ns.clone();
        let free = self.free.clone();
        let period = self.period_ns;
        buffer
            .clone()
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |status| {
                if status.is_ok() {
                    let view = buffer.slice(..).get_mapped_range();
                    let [start, end] = bytemuck::pod_read_unaligned::<[u64; 2]>(&view);
                    let elapsed = end.saturating_sub(start) as f64 * period;
                    result.store(elapsed.round() as u64, Ordering::Release);
                    drop(view);
                    buffer.unmap();
                }
                free.lock().unwrap().push(buffer);
            });
        Some(ns)
    }
}
