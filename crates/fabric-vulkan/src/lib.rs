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
    cell::{Cell, RefCell},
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
    refresh: Cell<bool>,
    resources: RefCell<HashMap<TypeId, Box<dyn Any + Send>>>,
}

impl Frame {
    /// Device dispatch for building acceleration structures and tracing rays
    /// in shaders. Present only if RenderPearl **enabled** the complete optional
    /// feature set, including buffer device addresses, on this logical device.
    pub fn ray_query(&self) -> Option<&ash::khr::acceleration_structure::Device> {
        self.ray_query.as_ref()
    }

    /// Report a new failure to the mod's startup screen after initialization.
    /// The existing frame result carries the request, so a healthy renderer
    /// never has to poll the mod for errors. Render passes are suspended
    /// until the screen finishes. Call only with a startup screen installed.
    pub fn request_startup(&self) {
        self.refresh.set(true);
    }

    fn pass_result(&self) -> i32 {
        if self.refresh.replace(false) { 2 } else { 0 }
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

    unsafe fn load(raw: &DeviceHandles) -> Self {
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
            refresh: Cell::new(false),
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
pub struct DeviceHandles {
    pub proc: u64,
    pub instance: u64,
    pub physical: u64,
    pub device: u64,
    pub queue: u64,
    pub family: u32,
    pub features: u32,
}

#[doc(hidden)]
#[derive(Default)]
pub struct FrameHandles {
    pub commands: u64,
    pub color: u64,
    pub submission: u64,
    pub world: u64,
    pub width: u32,
    pub height: u32,
    pub format: i32,
    pub stage: u32,
}

fn exclusive(f: impl FnOnce(&mut Option<Box<Frame>>) -> i32) -> i32 {
    match catch_unwind(AssertUnwindSafe(|| {
        let mut cached = match CACHED.try_lock() {
            Ok(state) => state,
            Err(std::sync::TryLockError::Poisoned(err)) => err.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return -2,
        };
        f(&mut cached)
    })) {
        Ok(status) => status,
        Err(payload) => {
            // A user panic payload may itself panic in Drop. Never unwind into FFM.
            std::mem::forget(payload);
            -4
        }
    }
}

/// # Safety
/// Open once with matching handles for the live device and loader. Retain
/// them until a close call with only `device` set, after waiting for the
/// graphics queue to drain and before destroying the device.
#[doc(hidden)]
pub unsafe fn device(raw: DeviceHandles) -> i32 {
    exclusive(|cached| {
        if raw.device == 0 {
            return -1;
        }
        if raw.proc == 0 {
            if cached
                .as_ref()
                .is_none_or(|f| f.device.handle().as_raw() != raw.device)
            {
                return -3;
            }
            drop(cached.take());
            return 0;
        }
        if cached.is_some() {
            return -3;
        }
        if [raw.instance, raw.physical, raw.queue].contains(&0) || raw.features & !1 != 0 {
            return -1;
        }
        // SAFETY: the caller retains this device and loader until close.
        *cached = Some(Box::new(unsafe { Frame::load(&raw) }));
        0
    })
}

/// # Safety
/// Called synchronously from the render thread of the active encoder.
/// Commands and color must belong to the opened device. A world call must
/// include a live, aligned, initialized scene packet for this call only.
#[doc(hidden)]
pub unsafe fn enter(raw: FrameHandles) -> i32 {
    if raw.commands == 0
        || raw.color == 0
        || raw.width == 0
        || raw.height == 0
        || raw.format <= 0
        || raw.stage > 2
        || (raw.stage == 1) != (raw.world != 0)
    {
        return -1;
    }
    exclusive(|cached| {
        let Some(frame) = cached.as_mut() else {
            return -3;
        };
        if frame.submission > raw.submission {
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
        frame.refresh.set(false);
        ACTIVE.set(cached.take());
        let _restore = Restore(cached);
        with_frame(|frame| match raw.stage {
            0 => {
                callbacks::draw(frame);
                frame.pass_result()
            }
            1 => {
                // SAFETY: a world-stage call includes the borrowed scene packet.
                let Some(terrain) = (unsafe { World::read(raw.world) }) else {
                    return -1;
                };
                callbacks::world(frame, &terrain);
                frame.pass_result()
            }
            2 => i32::from(callbacks::prepare(frame)),
            _ => -1,
        })
        .unwrap_or(-2)
    })
}

#[doc(hidden)]
#[macro_export]
macro_rules! export_vulkan {
    ($name:literal) => {
        // SAFETY: per-mod symbols. The setup descriptor is five 64-bit handles
        // followed by two 32-bit fields. Only the device survives into close.
        #[unsafe(export_name = concat!($name, "_device"))]
        pub unsafe extern "C" fn rustfabric_vulkan_device(
            proc: u64,
            instance: u64,
            physical: u64,
            device: u64,
            queue: u64,
            family: u32,
            features: u32,
        ) -> i32 {
            // SAFETY: the generated adapter pairs setup and teardown.
            unsafe {
                $crate::device($crate::DeviceHandles {
                    proc,
                    instance,
                    physical,
                    device,
                    queue,
                    family,
                    features,
                })
            }
        }

        // SAFETY: the pass descriptor is four 64-bit and four 32-bit fields.
        #[unsafe(export_name = $name)]
        pub unsafe extern "C" fn rustfabric_vulkan_frame(
            commands: u64,
            color: u64,
            submission: u64,
            world: u64,
            width: u32,
            height: u32,
            format: i32,
            stage: u32,
        ) -> i32 {
            // SAFETY: scoped render-thread call from the matching encoder.
            unsafe {
                $crate::enter($crate::FrameHandles {
                    commands,
                    color,
                    submission,
                    world,
                    width,
                    height,
                    format,
                    stage,
                })
            }
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_frames_cannot_open_a_device_or_resolve_symbols() {
        assert!(with_frame(|_| ()).is_none());
        // SAFETY: no complete device handles, so no loader or pointer access.
        unsafe {
            assert_eq!(device(DeviceHandles::default()), -1);
            assert_eq!(
                device(DeviceHandles {
                    device: 1,
                    proc: 1,
                    ..DeviceHandles::default()
                }),
                -1
            );
            assert_eq!(
                device(DeviceHandles {
                    device: 1,
                    ..DeviceHandles::default()
                }),
                -3
            );
            assert_eq!(enter(FrameHandles::default()), -1);
            let mut frame = FrameHandles {
                commands: 1,
                color: 2,
                width: 10,
                height: 10,
                format: 37,
                ..FrameHandles::default()
            };
            frame.stage = 1;
            assert_eq!(enter(frame), -1);
            assert_eq!(
                enter(FrameHandles {
                    commands: 1,
                    color: 2,
                    width: 10,
                    height: 10,
                    format: 37,
                    ..FrameHandles::default()
                }),
                -3
            );
        }
        assert_eq!(exclusive(|_| exclusive(|_| unreachable!())), -2);
        assert_eq!(
            exclusive(|_| panic!("simulate driver callback failure")),
            -4
        );
        assert_eq!(exclusive(|_| 0), 0);
    }
}
