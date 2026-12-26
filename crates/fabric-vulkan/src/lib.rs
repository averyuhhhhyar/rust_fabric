//! A scoped borrow of Minecraft's Vulkan render pass boundary.
//!
//! All objects in [Frame] belong to RenderPearl. Record into `commands` only
//! during this callback. Do not end, reset, submit, or free that buffer, submit
//! work to the borrowed queue, or destroy the instance, device or color image.
//! Leave the color image in [vk::ImageLayout::GENERAL]. The raw ash API is
//! unsafe. Cloning a dispatch table does not extend any handle's lifetime.
mod callbacks;
mod world;
pub use ash;
use ash::{vk, vk::Handle};
pub use callbacks::{register, register_prepare, register_world};
use std::{
    any::{Any, TypeId},
    cell::RefCell,
    collections::HashMap,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Mutex,
};
pub use world::World;

/// Per-device state. Only the current render thread can borrow this value.
///
/// ```compile_fail
/// let escaped = fabric_vulkan::with_frame(|f| f);
/// ```
/// ```compile_fail
/// fabric_vulkan::with_frame(|f| std::thread::scope(|s| {
///     s.spawn(move || println!("{:?}", f.commands));
/// }));
/// ```
pub struct Frame {
    pub instance: ash::Instance,
    pub physical_device: vk::PhysicalDevice,
    pub device: ash::Device,
    pub queue: vk::Queue,
    pub queue_family: u32,
    pub commands: vk::CommandBuffer,
    pub color: vk::Image,
    pub format: vk::Format,
    pub extent: vk::Extent2D,
    /// The encoder has already waited for submissions up to this index minus two.
    pub submission: u64,
    ray_query: Option<ash::khr::acceleration_structure::Device>,
    resources: RefCell<HashMap<TypeId, Box<dyn Any + Send>>>,
}

impl Frame {
    /// Device dispatch for building acceleration structures and tracing rays
    /// in shaders. Present only if RenderPearl **enabled** the complete optional
    /// feature set, including buffer device addresses, on this logical device.
    pub fn ray_query(&self) -> Option<&ash::khr::acceleration_structure::Device> {
        self.ray_query.as_ref()
    }

    /// Initialize one resource per concrete type and device. It will be dropped
    /// at encoder shutdown, after the queue is idle and before device destruction.
    /// Use a distinct wrapper type per cache entry. Do not nest resource calls.
    pub fn with_resource<T: Send + 'static, R, E>(
        &self,
        create: impl FnOnce() -> Result<T, E>,
        draw: impl FnOnce(&mut T) -> Result<R, E>,
    ) -> Result<R, E> {
        use std::collections::hash_map::Entry;
        let mut resources = self.resources.borrow_mut();
        let resource = match resources.entry(TypeId::of::<T>()) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(Box::new(create()?)),
        };
        draw(resource.downcast_mut::<T>().expect("resource type key"))
    }

    unsafe fn load(raw: &Handles) -> Self {
        // SAFETY: the generated bridge borrows LWJGL's live loader and device
        // together. The supported targets use a 64-bit system ABI.
        let (instance, device) = unsafe {
            let loader = ash::StaticFn {
                get_instance_proc_addr: std::mem::transmute::<u64, vk::PFN_vkGetInstanceProcAddr>(
                    raw.proc,
                ),
            };
            let instance = ash::Instance::load(&loader, vk::Instance::from_raw(raw.instance));
            let device = ash::Device::load(instance.fp_v1_0(), vk::Device::from_raw(raw.device));
            (instance, device)
        };
        Self {
            ray_query: (raw.features & 1 != 0)
                .then(|| ash::khr::acceleration_structure::Device::new(&instance, &device)),
            instance,
            device,
            physical_device: vk::PhysicalDevice::from_raw(raw.physical),
            queue: vk::Queue::from_raw(raw.queue),
            queue_family: raw.family,
            commands: vk::CommandBuffer::null(),
            color: vk::Image::null(),
            format: vk::Format::UNDEFINED,
            extent: vk::Extent2D::default(),
            submission: 0,
            resources: RefCell::default(),
        }
    }
}

// The cached dispatch table and GPU resources survive thread teardown. Only
// the matching encoder close notification may run user destructors.
static CACHED: Mutex<Option<Box<Frame>>> = Mutex::new(None);
thread_local! {
    static ACTIVE: RefCell<Option<Box<Frame>>> = const { RefCell::new(None) };
}

/// Return `None` outside an active frame, on other threads and on OpenGL.
/// The lifetime of the returned value cannot depend on the borrow of the frame.
pub fn with_frame<R>(f: impl FnOnce(&Frame) -> R) -> Option<R> {
    ACTIVE.with_borrow(|slot| slot.as_deref().map(f))
}

struct Restore<'a>(&'a mut Option<Box<Frame>>);

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        *self.0 = ACTIVE.take();
    }
}

#[doc(hidden)]
#[derive(Default)]
pub struct Handles {
    pub proc: u64,
    pub instance: u64,
    pub physical: u64,
    pub device: u64,
    pub queue: u64,
    pub commands: u64,
    pub color: u64,
    pub submission: u64,
    pub family: u32,
    pub width: u32,
    pub height: u32,
    pub format: i32,
    pub features: u32,
    pub stage: u32,
    pub world: u64,
}

/// # Safety
/// Called exclusively from the generated Panama adapter. All nonzero handles
/// must belong to the same live Vulkan context. A close call must arrive after
/// queue idle, before device destruction, with only the device handle set.
/// A world call must include a live, aligned, initialized scene packet.
#[doc(hidden)]
pub unsafe fn enter(raw: Handles) -> i32 {
    catch_unwind(AssertUnwindSafe(|| {
        if raw.device == 0 {
            return -1;
        }
        let mut cached = match CACHED.try_lock() {
            Ok(state) => state,
            Err(std::sync::TryLockError::Poisoned(err)) => err.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return -2,
        };
        if cached
            .as_ref()
            .is_some_and(|f| f.device.handle().as_raw() != raw.device)
        {
            return -3;
        }
        if raw.commands == 0 && raw.proc == 0 {
            drop(cached.take());
            return 0;
        }
        if [
            raw.proc,
            raw.instance,
            raw.physical,
            raw.queue,
            raw.commands,
            raw.color,
        ]
        .contains(&0)
            || raw.width == 0
            || raw.height == 0
            || raw.format <= 0
        {
            return -1;
        }
        if raw.stage > 2 || (raw.stage == 1) != (raw.world != 0) {
            return -1;
        }
        // SAFETY: enter's caller owns all handles until the close notification.
        let frame = cached.get_or_insert_with(|| Box::new(unsafe { Frame::load(&raw) }));
        if frame.instance.handle().as_raw() != raw.instance
            || frame.physical_device.as_raw() != raw.physical
            || frame.queue.as_raw() != raw.queue
            || frame.queue_family != raw.family
            || frame.ray_query.is_some() != (raw.features & 1 != 0)
            || frame.submission > raw.submission
        {
            return -3;
        }
        frame.commands = vk::CommandBuffer::from_raw(raw.commands);
        frame.color = vk::Image::from_raw(raw.color);
        frame.format = vk::Format::from_raw(raw.format);
        frame.extent = vk::Extent2D {
            width: raw.width,
            height: raw.height,
        };
        frame.submission = raw.submission;
        ACTIVE.set(cached.take());
        let _restore = Restore(&mut cached);
        with_frame(|frame| match raw.stage {
            0 => {
                callbacks::draw(frame);
                0
            }
            1 => {
                // SAFETY: a world-stage call includes the borrowed scene packet.
                let Some(terrain) = (unsafe { World::read(raw.world) }) else {
                    return -1;
                };
                callbacks::world(frame, &terrain);
                0
            }
            2 => i32::from(callbacks::prepare(frame)),
            _ => -1,
        })
        .unwrap_or(-2)
    }))
    .unwrap_or(-4)
}

#[doc(hidden)]
#[macro_export]
macro_rules! export_vulkan {
    ($name:literal) => {
        // SAFETY: one per-mod, namespace-qualified downcall. Both sides use
        // eight u64 handles, six 32-bit fields and a u64 packet address.
        #[unsafe(export_name = $name)]
        pub unsafe extern "C" fn rustfabric_vulkan_frame(
            proc: u64,
            instance: u64,
            physical: u64,
            device: u64,
            queue: u64,
            commands: u64,
            color: u64,
            submission: u64,
            family: u32,
            width: u32,
            height: u32,
            format: i32,
            features: u32,
            stage: u32,
            world: u64,
        ) -> i32 {
            // SAFETY: only the generated adapter invokes this FFM entrypoint
            // while the matching RenderPearl device and encoder are live.
            unsafe {
                $crate::enter($crate::Handles {
                    proc,
                    instance,
                    physical,
                    device,
                    queue,
                    commands,
                    color,
                    submission,
                    family,
                    width,
                    height,
                    format,
                    features,
                    stage,
                    world,
                })
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inactive_and_incomplete_frames_do_not_resolve_any_symbols() {
        assert!(with_frame(|_| ()).is_none());
        // SAFETY: a missing required address is rejected before dispatch.
        unsafe {
            assert_eq!(enter(Handles::default()), -1);
            assert_eq!(
                enter(Handles {
                    device: 1,
                    commands: 1,
                    ..Handles::default()
                }),
                -1
            );
        }
    }
}
