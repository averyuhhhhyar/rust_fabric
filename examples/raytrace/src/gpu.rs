//! Frame resources and transitions. Minecraft records subsequent render passes
//! and retains exclusive ownership of queue submission.

use fabric::client::vulkan::{
    Frame,
    ash::{self, vk},
};
use vk::{AccessFlags as Access, ImageLayout as Layout, PipelineStageFlags as Stage};

pub const WIDTH: u32 = 384;
pub const HEIGHT: u32 = 216;
pub const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
pub const EXTENT: vk::Extent3D = vk::Extent3D {
    width: WIDTH,
    height: HEIGHT,
    depth: 1,
};
const RANGE: vk::ImageSubresourceRange = vk::ImageSubresourceRange {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    base_mip_level: 0,
    level_count: 1,
    base_array_layer: 0,
    layer_count: 1,
};
pub const LAYER: vk::ImageSubresourceLayers = vk::ImageSubresourceLayers {
    aspect_mask: vk::ImageAspectFlags::COLOR,
    mip_level: 0,
    base_array_layer: 0,
    layer_count: 1,
};

/// The encoder waits for submission N-2 before recording N. A paused pass
/// can skip submissions, so use the last actual use of each resource.
pub fn completed(last_use: u64, current: u64) -> bool {
    current.saturating_sub(last_use) >= 2
}

pub fn allocation<'a>(
    frame: &Frame,
    req: vk::MemoryRequirements,
    flags: vk::MemoryPropertyFlags,
) -> Result<vk::MemoryAllocateInfo<'a>, vk::Result> {
    // SAFETY: the physical and logical devices belong to this active frame.
    let properties = unsafe {
        frame
            .instance
            .get_physical_device_memory_properties(frame.physical_device)
    };
    let index = (0..properties.memory_type_count)
        .find(|&i| {
            req.memory_type_bits & (1 << i) != 0
                && properties.memory_types[i as usize]
                    .property_flags
                    .contains(flags)
        })
        .ok_or(vk::Result::ERROR_FEATURE_NOT_PRESENT)?;
    Ok(vk::MemoryAllocateInfo::default()
        .allocation_size(req.size)
        .memory_type_index(index))
}

pub fn allocate(
    frame: &Frame,
    req: vk::MemoryRequirements,
    flags: vk::MemoryPropertyFlags,
) -> Result<vk::DeviceMemory, vk::Result> {
    // SAFETY: the index is allowed by the resource's requirements and our
    // allocation is bound once at offset zero, satisfying any alignment.
    unsafe {
        frame
            .device
            .allocate_memory(&allocation(frame, req, flags)?, None)
    }
}

pub fn barrier(
    image: vk::Image,
    from: Layout,
    to: Layout,
    before: Access,
    after: Access,
) -> vk::ImageMemoryBarrier<'static> {
    vk::ImageMemoryBarrier::default()
        .image(image)
        .subresource_range(RANGE)
        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
        .old_layout(from)
        .new_layout(to)
        .src_access_mask(before)
        .dst_access_mask(after)
}

pub fn blit(extent: vk::Extent2D) -> vk::ImageBlit {
    let width = WIDTH
        .min(extent.width / 2)
        .min(extent.height.saturating_mul(8) / 9)
        .max(1);
    let height = (width * HEIGHT / WIDTH).max(1);
    let margin = 16.min(extent.width - width).min(extent.height - height);
    let x = extent.width - margin - width;
    let offset = |x, y, z| vk::Offset3D {
        x: x as i32,
        y: y as i32,
        z,
    };
    vk::ImageBlit::default()
        .src_subresource(LAYER)
        .dst_subresource(LAYER)
        .src_offsets([offset(0, HEIGHT, 0), offset(WIDTH, 0, 1)])
        .dst_offsets([offset(x, margin, 0), offset(x + width, margin + height, 1)])
}

pub const LIGHT: vk::Format = vk::Format::R16G16B16A16_SFLOAT;

pub fn supported(frame: &Frame) -> bool {
    if frame.ray_query().is_none() {
        return false;
    }
    // SAFETY: the instance and physical device belong to this active frame.
    unsafe {
        let i = &frame.instance;
        let device = frame.physical_device;
        let props = i.get_physical_device_properties(device);
        let gpu = props
            .device_name_as_c_str()
            .unwrap_or(c"unknown")
            .to_string_lossy();
        let families = i.get_physical_device_queue_family_properties(device);
        let props_of = |format| i.get_physical_device_format_properties(device, format);
        use vk::FormatFeatureFlags as Feature;
        let supported = props.device_type != vk::PhysicalDeviceType::CPU
            && families[frame.queue_family as usize]
                .queue_flags
                .contains(vk::QueueFlags::COMPUTE)
            && props_of(vk::Format::R32G32B32_SFLOAT)
                .buffer_features
                .contains(Feature::ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR)
            && props_of(FORMAT)
                .optimal_tiling_features
                .contains(Feature::STORAGE_IMAGE | Feature::BLIT_SRC)
            && props_of(LIGHT)
                .optimal_tiling_features
                .contains(Feature::STORAGE_IMAGE | Feature::SAMPLED_IMAGE)
            && props_of(frame.format)
                .optimal_tiling_features
                .contains(Feature::BLIT_DST | Feature::SAMPLED_IMAGE);
        if supported {
            println!("RUST_RAYTRACE_DEVICE {gpu} KHR_ray_query KHR_acceleration_structure");
        }
        supported
    }
}

pub struct Image {
    device: ash::Device,
    pub handle: vk::Image,
    memory: vk::DeviceMemory,
    #[cfg(feature = "validation")]
    allocation: crate::validation::Allocation,
    pub view: vk::ImageView,
    pub size: vk::Extent2D,
}

impl Drop for Image {
    fn drop(&mut self) {
        // SAFETY: creation failed before recording or these resources belong
        // to a retired submission. Null handles are valid for destruction.
        unsafe {
            self.device.destroy_image_view(self.view, None);
            self.device.destroy_image(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
    }
}

impl Image {
    pub fn new(frame: &Frame, size: vk::Extent2D, format: vk::Format) -> Result<Self, vk::Result> {
        let d = &frame.device;
        let usage = if format == LIGHT {
            vk::ImageUsageFlags::SAMPLED
        } else {
            vk::ImageUsageFlags::TRANSFER_SRC
        };
        let info = vk::ImageCreateInfo::default()
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D {
                width: size.width,
                height: size.height,
                depth: 1,
            })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::OPTIMAL)
            .usage(vk::ImageUsageFlags::STORAGE | usage)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: compatible storage image and queue were checked at startup.
        // Each successful allocation immediately becomes owned by Image.
        unsafe {
            let mut image = Self {
                device: d.clone(),
                handle: d.create_image(&info, None)?,
                view: vk::ImageView::null(),
                memory: vk::DeviceMemory::null(),
                #[cfg(feature = "validation")]
                allocation: crate::validation::Allocation::default(),
                size,
            };
            let req = d.get_image_memory_requirements(image.handle);
            image.memory = allocate(frame, req, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            #[cfg(feature = "validation")]
            image.allocation.record(req.size);
            d.bind_image_memory(image.handle, image.memory, 0)?;
            image.view = d.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(image.handle)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(format)
                    .subresource_range(RANGE),
                None,
            )?;
            Ok(image)
        }
    }

    pub fn writable(&self, sampled: bool) -> vk::ImageMemoryBarrier<'static> {
        barrier(
            self.handle,
            if sampled {
                Layout::TRANSFER_SRC_OPTIMAL
            } else {
                Layout::UNDEFINED
            },
            Layout::GENERAL,
            if sampled {
                Access::TRANSFER_READ
            } else {
                Access::empty()
            },
            Access::SHADER_WRITE,
        )
    }

    pub fn for_transfer(&self) -> vk::ImageMemoryBarrier<'static> {
        barrier(
            self.handle,
            Layout::GENERAL,
            Layout::TRANSFER_SRC_OPTIMAL,
            Access::SHADER_WRITE,
            Access::TRANSFER_READ,
        )
    }
}

pub fn transition(
    frame: &Frame,
    from: Stage,
    to: Stage,
    memory: &[vk::MemoryBarrier<'_>],
    images: &[vk::ImageMemoryBarrier<'_>],
) {
    // SAFETY: outside a render pass on one graphics queue. Callers supply
    // the layouts accumulated during this frame and compatible access flags.
    unsafe {
        frame.device.cmd_pipeline_barrier(
            frame.commands,
            from,
            to,
            vk::DependencyFlags::empty(),
            memory,
            &[],
            images,
        );
    }
}

pub fn composite(frame: &Frame, image: &Image, newly_written: bool, region: vk::ImageBlit) {
    let all = Access::MEMORY_WRITE | Access::MEMORY_READ;
    let barriers = [
        barrier(
            frame.color,
            Layout::GENERAL,
            Layout::TRANSFER_DST_OPTIMAL,
            all,
            Access::TRANSFER_WRITE,
        ),
        image.for_transfer(),
    ];
    transition(
        frame,
        Stage::ALL_COMMANDS,
        Stage::TRANSFER,
        &[],
        &barriers[..1 + usize::from(newly_written)],
    );
    // SAFETY: both images have the required transfer usage, the destination
    // rectangle is within the current extent, and the source is fully written.
    unsafe {
        frame.device.cmd_blit_image(
            frame.commands,
            image.handle,
            Layout::TRANSFER_SRC_OPTIMAL,
            frame.color,
            Layout::TRANSFER_DST_OPTIMAL,
            &[region],
            vk::Filter::NEAREST,
        );
    }
    transition(
        frame,
        Stage::TRANSFER,
        Stage::ALL_COMMANDS,
        &[],
        &[barrier(
            frame.color,
            Layout::TRANSFER_DST_OPTIMAL,
            Layout::GENERAL,
            Access::TRANSFER_WRITE,
            all,
        )],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submission_retirement_handles_pauses_and_the_timeline_limit() {
        assert!(!completed(0, 0));
        assert!(!completed(0, 1));
        assert!(completed(0, 2));
        assert!(completed(22, 400));
        assert!(completed(u64::MAX - 2, u64::MAX));
        assert!(!completed(u64::MAX - 1, u64::MAX));
        assert!(!completed(u64::MAX, 1));
    }

    #[test]
    fn resized_inset_never_blits_past_the_attachment() {
        for (width, height) in [(1, 1), (1, 450), (3000, 1), (129, 77), (1920, 1080)] {
            let [a, b] = blit(vk::Extent2D { width, height }).dst_offsets;
            assert!(a.x >= 0 && a.y >= 0 && a.x < b.x && a.y < b.y);
            assert!(b.x as u32 <= width && b.y as u32 <= height);
        }
        assert_eq!(WIDTH % 8 + HEIGHT % 8, 0);
    }
}
