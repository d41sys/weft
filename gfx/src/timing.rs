use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, OnceLock};

const TIMESTAMP_BYTES: u64 = size_of::<[u64; 2]>() as u64;

/// The GPU time of one frame in milliseconds. An empty cell is still waiting for the GPU;
/// a cell containing `None` means the timing could not be read.
pub type GpuTiming = Arc<OnceLock<Option<f32>>>;

enum Readback {
    Idle,
    Pending(GpuTiming),
    Failed,
}

enum Progress {
    Sampled,
    Mapped(bool),
}

/// Reads two GPU timestamps without waiting for them. The renderer skips timing a frame if
/// this buffer is still busy with the last one.
pub struct FrameTimer {
    pub(crate) queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readback: wgpu::Buffer,
    period: f64,
    events: Receiver<Progress>,
    notify: Sender<Progress>,
    state: Readback,
}

impl FrameTimer {
    /// A timer for `device` and `queue`, or `None` when timestamp queries were not enabled.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let queries = device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("weft frame timestamps"),
            ty: wgpu::QueryType::Timestamp,
            count: 2,
        });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("weft timestamp resolve"),
            size: TIMESTAMP_BYTES,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("weft timestamp readback"),
            size: TIMESTAMP_BYTES,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let (notify, events) = mpsc::channel();
        Some(Self {
            queries,
            resolve,
            readback,
            period: f64::from(queue.get_timestamp_period()),
            events,
            notify,
            state: Readback::Idle,
        })
    }

    /// Advances the previous frame's timestamp readback without waiting for the GPU.
    pub fn poll(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Readback::Pending(timing) = &self.state else {
            return;
        };
        let _ = device.poll(wgpu::PollType::Poll);
        let mapped = match self.events.try_recv() {
            Ok(Progress::Sampled) => {
                self.resolve(device, queue);
                return;
            }
            Ok(Progress::Mapped(mapped)) => mapped,
            Err(_) => return,
        };
        // A buffer destroyed with a lost device after its map completed cannot be read: that
        // frame has no timing, and the timer stops like after a failed map.
        let bytes = if mapped {
            self.readback.slice(..).get_mapped_range().ok()
        } else {
            None
        };
        let Some(bytes) = bytes else {
            let _ = timing.set(None);
            self.state = Readback::Failed;
            return;
        };
        let [start, end] = bytemuck::pod_read_unaligned::<[u64; 2]>(&bytes);
        drop(bytes);
        self.readback.unmap();
        // A zero pair or Metal's counter-error value is not a timing.
        let ms = match (start, end) {
            (0, 0) | (_, u64::MAX) => None,
            _ => end
                .checked_sub(start)
                .map(|ticks| (ticks as f64 * self.period / 1e6) as f32),
        };
        let _ = timing.set(ms);
        self.state = Readback::Idle;
    }

    pub(crate) fn begin(&mut self) -> Option<GpuTiming> {
        if !matches!(self.state, Readback::Idle) {
            return None;
        }
        let timing = GpuTiming::default();
        self.state = Readback::Pending(timing.clone());
        Some(timing)
    }

    pub(crate) fn sampled_after(&self, pass: &wgpu::RenderPass<'_>) {
        let notify = self.notify.clone();
        pass.on_submitted_work_done(move || {
            let _ = notify.send(Progress::Sampled);
        });
    }

    fn resolve(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        // Metal can return stale or zero counters if the resolve is submitted before the
        // render submission has completed: https://github.com/gfx-rs/wgpu/issues/9414.
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("weft timestamp readback"),
        });
        encoder.resolve_query_set(&self.queries, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.readback, 0, TIMESTAMP_BYTES);
        queue.submit(Some(encoder.finish()));
        let notify = self.notify.clone();
        self.readback
            .map_async(wgpu::MapMode::Read, .., move |result| {
                let _ = notify.send(Progress::Mapped(result.is_ok()));
            });
    }
}

impl Drop for FrameTimer {
    fn drop(&mut self) {
        if let Readback::Pending(timing) = &self.state {
            let _ = timing.set(None);
        }
    }
}
