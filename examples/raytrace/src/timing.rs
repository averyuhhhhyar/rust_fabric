//! Optional GPU timestamps around world shading, resolve and the blit.
//! These include overlapping work. No host waits, queue flushes or timings
//! in a normal mod build.
use crate::settings::Quality;
use fabric::client::vulkan::{
    Frame,
    ash::{self, vk},
};

const SAMPLES: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Configuration {
    extent: vk::Extent2D,
    quality: Quality,
}

pub struct Timer {
    device: ash::Device,
    queries: vk::QueryPool,
    mask: u64,
    ns_per_tick: f64,
    pending: [Option<Configuration>; 2],
    collecting: Option<Configuration>,
    times: [u64; SAMPLES],
    count: usize,
}

impl Timer {
    pub fn new(frame: &Frame) -> Result<Option<Self>, vk::Result> {
        // SAFETY: the physical device and queue family come from the active device.
        let (properties, families) = unsafe {
            (
                frame
                    .instance
                    .get_physical_device_properties(frame.physical_device),
                frame
                    .instance
                    .get_physical_device_queue_family_properties(frame.physical_device),
            )
        };
        let bits = families[frame.queue_family as usize].timestamp_valid_bits;
        if !(1..=64).contains(&bits) {
            return Ok(None);
        }
        let info = vk::QueryPoolCreateInfo::default()
            .query_type(vk::QueryType::TIMESTAMP)
            .query_count(4);
        // SAFETY: this pool is owned until the encoder's idle shutdown.
        let queries = unsafe { frame.device.create_query_pool(&info, None)? };
        Ok(Some(Self {
            device: frame.device.clone(),
            queries,
            mask: u64::MAX >> (64 - bits),
            ns_per_tick: f64::from(properties.limits.timestamp_period),
            pending: [None; 2],
            collecting: None,
            times: [0; SAMPLES],
            count: 0,
        }))
    }

    pub fn start(&mut self, frame: &Frame, quality: Quality) -> Result<(), vk::Result> {
        let slot = (frame.submission & 1) as usize;
        let index = (slot * 2) as u32;
        if let Some(config) = self.pending[slot].take() {
            let mut stamps = [0u64; 2];
            // SAFETY: Minecraft waited for the previous use of this slot at
            // frame begin. We read exactly two consecutive 64-bit results.
            let read = unsafe {
                self.device.get_query_pool_results(
                    self.queries,
                    index,
                    &mut stamps,
                    vk::QueryResultFlags::TYPE_64,
                )
            };
            match read {
                Ok(()) => {
                    let ticks = stamps[1].wrapping_sub(stamps[0]) & self.mask;
                    self.record(config, (ticks as f64 * self.ns_per_tick).round() as u64);
                }
                Err(vk::Result::NOT_READY) => {}
                Err(e) => return Err(e),
            }
        }
        // SAFETY: the two timestamps for this frame are free to be reused
        // and the compute encoder is outside any active render pass.
        unsafe {
            self.device
                .cmd_reset_query_pool(frame.commands, self.queries, index, 2);
            self.device.cmd_write_timestamp(
                frame.commands,
                vk::PipelineStageFlags::TOP_OF_PIPE,
                self.queries,
                index,
            );
        }
        self.pending[slot] = Some(Configuration {
            extent: frame.extent,
            quality,
        });
        Ok(())
    }

    pub fn end(&self, frame: &Frame) {
        let index = (frame.submission as u32 & 1) * 2 + 1;
        // SAFETY: start reset this timestamp before recording the dispatches.
        unsafe {
            self.device.cmd_write_timestamp(
                frame.commands,
                vk::PipelineStageFlags::BOTTOM_OF_PIPE,
                self.queries,
                index,
            );
        }
    }

    fn record(&mut self, config: Configuration, elapsed: u64) {
        if self.collecting != Some(config) {
            self.collecting = Some(config);
            self.count = 0;
        }
        self.times[self.count] = elapsed;
        self.count += 1;
        if self.count == SAMPLES {
            self.times.sort_unstable();
            let size = config.extent;
            let quality = config.quality;
            println!(
                "RUST_RAYTRACE_GPU size={}x{} scale={} rays={} bounces={} flags={} n={SAMPLES} median_us={} p95_us={}",
                size.width,
                size.height,
                quality.scale,
                quality.rays,
                quality.bounces,
                quality.flags,
                (self.times[11] + self.times[12]) / 2000,
                self.times[22] / 1000
            );
            self.count = 0;
        }
    }
}

impl Drop for Timer {
    fn drop(&mut self) {
        // SAFETY: retained in the per-device cache until its queue is idle.
        unsafe { self.device.destroy_query_pool(self.queries, None) };
    }
}
