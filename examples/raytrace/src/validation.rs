//! A one-shot validation path. No staging allocation, CPU trace or transfer
//! exists in the regular build. Only the first completed frame is sampled.
use crate::gpu::{self, EXTENT, HEIGHT, LAYER, WIDTH};
use crate::settings::Quality;
use fabric::client::vulkan::{
    self, Frame,
    ash::{self, vk},
};
use glam::{Vec3, vec3};
use std::sync::atomic::{AtomicU64, Ordering};

const BYTES: u64 = (WIDTH * HEIGHT * 4) as u64;

// Count this mod's explicit VkDeviceMemory allocations across all heaps.
// This excludes driver internals and says nothing about physical residency.
static LIVE: AtomicU64 = AtomicU64::new(0);
static PEAK: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
pub struct Allocation(u64);

impl Allocation {
    pub fn record(&mut self, bytes: u64) {
        debug_assert_eq!(self.0, 0);
        self.0 = bytes;
        let total = LIVE.fetch_add(bytes, Ordering::Relaxed) + bytes;
        PEAK.fetch_max(total, Ordering::Relaxed);
    }
}

impl Drop for Allocation {
    fn drop(&mut self) {
        LIVE.fetch_sub(self.0, Ordering::Relaxed);
    }
}

pub fn report_memory() {
    let live = LIVE.load(Ordering::Relaxed);
    let peak = PEAK.swap(live, Ordering::Relaxed);
    println!("RUST_RAYTRACE_MEMORY dedicated_peak_bytes={peak} dedicated_live_bytes={live}");
}

enum State {
    New,
    Pending(u64, Quality),
    Verified,
}

pub struct Readback {
    device: ash::Device,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
    allocation: Allocation,
    state: State,
}

impl Drop for Readback {
    fn drop(&mut self) {
        // SAFETY: same quiescent shutdown or partial creation as Scene.
        unsafe {
            self.device.destroy_buffer(self.buffer, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

impl Readback {
    pub fn new(frame: &Frame) -> Result<Self, vk::Result> {
        let d = &frame.device;
        let mut result = Self {
            device: d.clone(),
            buffer: vk::Buffer::null(),
            memory: vk::DeviceMemory::null(),
            allocation: Allocation::default(),
            state: State::New,
        };
        // SAFETY: one tightly packed RGBA frame fits this buffer. The host
        // allocation matches the buffer requirements and needs no flush.
        unsafe {
            result.buffer = d.create_buffer(
                &vk::BufferCreateInfo::default()
                    .size(BYTES)
                    .usage(vk::BufferUsageFlags::TRANSFER_DST)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let req = d.get_buffer_memory_requirements(result.buffer);
            result.memory = gpu::allocate(
                frame,
                req,
                vk::MemoryPropertyFlags::HOST_COHERENT | vk::MemoryPropertyFlags::HOST_VISIBLE,
            )?;
            result.allocation.record(req.size);
            d.bind_buffer_memory(result.buffer, result.memory, 0)?;
        }
        assert!(vulkan::with_frame(|f| std::ptr::eq(frame, f)).unwrap());
        assert!(
            std::thread::spawn(|| vulkan::with_frame(|_| true).is_none())
                .join()
                .unwrap()
        );
        Ok(result)
    }

    pub fn verify(
        &mut self,
        frame: &Frame,
        image: vk::Image,
        quality: Quality,
    ) -> Result<(), vk::Result> {
        let d = &self.device;
        match self.state {
            State::New => {
                let copy = vk::BufferImageCopy::default()
                    .image_extent(EXTENT)
                    .image_subresource(LAYER);
                let visible = vk::MemoryBarrier::default()
                    .src_access_mask(vk::AccessFlags::TRANSFER_WRITE)
                    .dst_access_mask(vk::AccessFlags::HOST_READ);
                // SAFETY: the scene finishes recording with this image in
                // TRANSFER_SRC_OPTIMAL. This is the only write to the buffer.
                unsafe {
                    d.cmd_copy_image_to_buffer(
                        frame.commands,
                        image,
                        vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                        self.buffer,
                        &[copy],
                    );
                    d.cmd_pipeline_barrier(
                        frame.commands,
                        vk::PipelineStageFlags::TRANSFER,
                        vk::PipelineStageFlags::HOST,
                        vk::DependencyFlags::empty(),
                        &[visible],
                        &[],
                        &[],
                    );
                }
                self.state = State::Pending(frame.submission, quality);
            }
            State::Pending(submit, captured) if gpu::completed(submit, frame.submission) => {
                // SAFETY: the encoder waited for this timeline value before
                // recording the current frame. Copy out, then immediately unmap.
                let pixels = unsafe {
                    let mapped =
                        d.map_memory(self.memory, 0, BYTES, vk::MemoryMapFlags::empty())?;
                    let bytes =
                        std::slice::from_raw_parts(mapped.cast::<u8>(), BYTES as usize).to_vec();
                    d.unmap_memory(self.memory);
                    bytes
                };
                compare(&pixels, captured);
                self.state = State::Verified;
            }
            _ => {}
        }
        Ok(())
    }
}

struct Hit {
    distance: f32,
    normal: Vec3,
    color: Vec3,
    reflection: f32,
}

// Independent scalar control flow for the same scene as scene.wgsl.
fn trace(origin: Vec3, dir: Vec3) -> Option<Hit> {
    let mut closest = 100.0;
    let mut hit = None;
    for (center, radius, color, reflection) in [
        (vec3(-0.80, 0.83, 0.0), 0.83, vec3(0.97, 0.19, 0.055), 0.24),
        (vec3(0.85, 0.65, 0.23), 0.65, vec3(0.02, 0.53, 0.76), 0.59),
    ] {
        let to_center = center - origin;
        let projection = dir.dot(to_center);
        let radial = radius * radius - (to_center.length_squared() - projection * projection);
        if radial <= 0.0 {
            continue;
        }
        let distance = projection - radial.sqrt();
        if distance > 0.001 && distance < closest {
            closest = distance;
            hit = Some(Hit {
                distance,
                normal: (dir * distance - to_center).normalize(),
                color,
                reflection,
            });
        }
    }
    if dir.y < -0.001 {
        let distance = -origin.y / dir.y;
        if distance > 0.001 && distance < closest {
            let point = origin + dir * distance;
            let color = if ((point.x.floor() as i32 + point.z.floor() as i32) & 1) == 0 {
                vec3(0.6, 0.68, 0.77)
            } else {
                vec3(0.085, 0.12, 0.2)
            };
            return Some(Hit {
                distance,
                normal: Vec3::Y,
                color,
                reflection: 0.11,
            });
        }
    }
    hit
}

fn sample(x: f32, y: f32, bounces: u32) -> Vec3 {
    let x = (2.0 * x - WIDTH as f32) / HEIGHT as f32;
    let y = (HEIGHT as f32 - 2.0 * y) / HEIGHT as f32;
    let mut eye = vec3(0.0, 1.28, 3.85);
    let mut ray = vec3(x, y - 0.25, -1.76).normalize();
    let sun = vec3(-0.68, 0.91, 0.43).normalize();
    let mut color = Vec3::ZERO;
    let mut weight = 1.0;
    for _ in 0..=bounces {
        let Some(hit) = trace(eye, ray) else {
            color += weight
                * vec3(0.96, 0.84, 0.7).lerp(vec3(0.19, 0.48, 0.93), (ray.y * 2.3).clamp(0.0, 1.0));
            break;
        };
        eye += ray * hit.distance + hit.normal * 0.002;
        ray = ray.reflect(hit.normal);
        let mut lighting = hit.color * 0.16;
        if trace(eye, sun).is_none() {
            lighting += hit.color * (0.96 * hit.normal.dot(sun).max(0.0));
            lighting += Vec3::splat(0.89 * ray.dot(sun).max(0.0).powi(80));
        }
        color += lighting * (weight * (1.0 - hit.reflection));
        weight *= hit.reflection;
    }
    color
}

fn pixel(x: u32, y: u32, quality: Quality) -> [u8; 3] {
    let mut sum = Vec3::ZERO;
    let n = quality.rays;
    for i in 0..n {
        let (column, row) = match n {
            4 => ([1, 3, 0, 2][i as usize], i),
            16 => (i, (7 * i + 4) % 16),
            _ => (i, (3 * i + n / 4) % n),
        };
        let offset = |value| (value as f32 + 0.5) / n as f32;
        sum += sample(
            x as f32 + offset(column),
            y as f32 + offset(row),
            quality.bounces,
        );
    }
    (sum / n as f32)
        .to_array()
        .map(|value| (value.sqrt() * 255.0).round() as u8)
}

fn compare(data: &[u8], quality: Quality) {
    assert_eq!(data.len(), BYTES as usize);
    let mut outliers = 0u32;
    let mut error = 0u64;
    for (index, rgba) in data.as_chunks::<4>().0.iter().enumerate() {
        assert_eq!(rgba[3], 255);
        let rgb = pixel(index as u32 % WIDTH, index as u32 / WIDTH, quality);
        let differences = [0, 1, 2].map(|i| rgba[i].abs_diff(rgb[i]));
        outliers += u32::from(differences.iter().any(|&d| d > 2));
        error += differences.iter().copied().map(u64::from).sum::<u64>();
    }
    let mean = error as f64 / f64::from(WIDTH * HEIGHT * 3);
    println!(
        "RUST_RAYTRACE_COMPARE {quality:?} pixels={} outliers={outliers} mean_absolute_error={mean:.5}",
        WIDTH * HEIGHT
    );
    // The CPU reference uses analytic spheres. Grazing rays on the GPU's
    // inscribed triangle mesh may differ near silhouettes and reflections.
    assert!(outliers * 1000 < WIDTH * HEIGHT && mean < 0.15);
    println!("RUST_RAYTRACE_MATCH");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_allocations_and_partial_setup_count_until_drop() {
        let mut first = Allocation::default();
        first.record(12);
        {
            let _failed = Allocation::default();
            let mut second = Allocation::default();
            second.record(43);
            assert_eq!(LIVE.load(Ordering::Relaxed), 55);
        }
        assert_eq!(LIVE.load(Ordering::Relaxed), 12);
        drop(first);
        assert_eq!(LIVE.load(Ordering::Relaxed), 0);
        assert_eq!(PEAK.swap(0, Ordering::Relaxed), 55);
    }

    #[test]
    fn camera_sees_warm_and_cool_surfaces_and_sky() {
        let [r, _, b] = pixel(148, 108, Quality::DEFAULT);
        assert!(r > b);
        let [r, _, b] = pixel(238, 120, Quality::DEFAULT);
        assert!(r < b);
        assert!(pixel(50, 0, Quality::DEFAULT).into_iter().all(|c| c > 100));
    }

    #[test]
    #[should_panic]
    fn black_frame_fails_validation() {
        compare(
            &[0, 0, 0, 255].repeat((WIDTH * HEIGHT) as usize),
            Quality::DEFAULT,
        );
    }
}
