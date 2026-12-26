//! Only the offscreen image, its pipeline and optional validation buffer
//! belong to us. Minecraft owns the command buffer and does all submission.
use crate::{acceleration::Acceleration, settings::Quality};
use fabric::client::vulkan::{
    Frame,
    ash::{self, vk},
};
use vk::{AccessFlags as Access, ImageLayout as Layout, PipelineStageFlags as Stage};

pub const WIDTH: u32 = 384;
pub const HEIGHT: u32 = 216;
const FORMAT: vk::Format = vk::Format::R8G8B8A8_UNORM;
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

pub struct Scene {
    device: ash::Device,
    descriptor_layout: vk::DescriptorSetLayout,
    descriptor_pool: vk::DescriptorPool,
    descriptor: vk::DescriptorSet,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    acceleration: Acceleration,
    drawn: Option<Quality>,
    destination: Option<(vk::Format, bool)>,
    #[cfg(feature = "validation")]
    check: crate::validation::Readback,
}

impl Drop for Scene {
    fn drop(&mut self) {
        // SAFETY: creation either failed before recording, or RenderPearl has
        // waited for queue idle. Vulkan permits null handles on destruction.
        unsafe {
            let d = &self.device;
            d.destroy_pipeline(self.pipeline, None);
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_pool(self.descriptor_pool, None);
            d.destroy_descriptor_set_layout(self.descriptor_layout, None);
            d.destroy_image_view(self.view, None);
            d.destroy_image(self.image, None);
            d.free_memory(self.memory, None);
        }
        #[cfg(feature = "validation")]
        println!("RUST_RAYTRACE_RELEASED");
    }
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

impl Scene {
    pub fn create(frame: &Frame) -> Result<Option<Self>, vk::Result> {
        let d = &frame.device;
        let Some(api) = frame.ray_query() else {
            eprintln!(
                "Raytrace disabled. Vulkan acceleration structures and ray queries are required."
            );
            return Ok(None);
        };
        // SAFETY: physical_device belongs to the instance for this frame.
        unsafe {
            let families = frame
                .instance
                .get_physical_device_queue_family_properties(frame.physical_device);
            let format = frame
                .instance
                .get_physical_device_format_properties(frame.physical_device, FORMAT);
            let properties = frame
                .instance
                .get_physical_device_properties(frame.physical_device);
            let vertices = frame.instance.get_physical_device_format_properties(
                frame.physical_device,
                vk::Format::R32G32B32_SFLOAT,
            );
            if properties.device_type == vk::PhysicalDeviceType::CPU
                || !vertices
                    .buffer_features
                    .contains(vk::FormatFeatureFlags::ACCELERATION_STRUCTURE_VERTEX_BUFFER_KHR)
                || !families[frame.queue_family as usize]
                    .queue_flags
                    .contains(vk::QueueFlags::COMPUTE)
                || !format.optimal_tiling_features.contains(
                    vk::FormatFeatureFlags::STORAGE_IMAGE | vk::FormatFeatureFlags::BLIT_SRC,
                )
            {
                eprintln!(
                    "Raytrace disabled. A GPU with ray-query vertex, storage and compute support is required."
                );
                return Ok(None);
            }
            println!(
                "RUST_RAYTRACE_DEVICE {:?} KHR_ray_query KHR_acceleration_structure",
                properties.device_name_as_c_str()
            );
        }
        let mut scene = Self {
            device: d.clone(),
            descriptor_layout: vk::DescriptorSetLayout::null(),
            descriptor_pool: vk::DescriptorPool::null(),
            descriptor: vk::DescriptorSet::null(),
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            image: vk::Image::null(),
            memory: vk::DeviceMemory::null(),
            view: vk::ImageView::null(),
            acceleration: Acceleration::new(frame, api)?,
            drawn: None,
            destination: None,
            #[cfg(feature = "validation")]
            check: crate::validation::Readback::new(frame)?,
        };
        // SAFETY: valid storage format and queue were checked above. Handles
        // are recorded immediately so every failure unwinds through Scene.
        unsafe {
            scene.image = d.create_image(
                &vk::ImageCreateInfo::default()
                    .image_type(vk::ImageType::TYPE_2D)
                    .format(FORMAT)
                    .extent(EXTENT)
                    .mip_levels(1)
                    .array_layers(1)
                    .samples(vk::SampleCountFlags::TYPE_1)
                    .tiling(vk::ImageTiling::OPTIMAL)
                    .usage(vk::ImageUsageFlags::STORAGE | vk::ImageUsageFlags::TRANSFER_SRC)
                    .sharing_mode(vk::SharingMode::EXCLUSIVE),
                None,
            )?;
            let req = d.get_image_memory_requirements(scene.image);
            scene.memory = allocate(frame, req, vk::MemoryPropertyFlags::DEVICE_LOCAL)?;
            d.bind_image_memory(scene.image, scene.memory, 0)?;
            scene.view = d.create_image_view(
                &vk::ImageViewCreateInfo::default()
                    .image(scene.image)
                    .view_type(vk::ImageViewType::TYPE_2D)
                    .format(FORMAT)
                    .subresource_range(RANGE),
                None,
            )?;
        }
        scene.descriptors()?;
        scene.pipeline()?;
        Ok(Some(scene))
    }

    fn descriptors(&mut self) -> Result<(), vk::Result> {
        let d = &self.device;
        let storage = vk::DescriptorType::STORAGE_IMAGE;
        let tlas = vk::DescriptorType::ACCELERATION_STRUCTURE_KHR;
        let bindings = [(0, storage), (1, tlas)].map(|(binding, ty)| {
            vk::DescriptorSetLayoutBinding::default()
                .binding(binding)
                .descriptor_type(ty)
                .descriptor_count(1)
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
        });
        let sizes = [storage, tlas].map(|ty| vk::DescriptorPoolSize {
            ty,
            descriptor_count: 1,
        });
        // SAFETY: the storage image, TLAS and constants match the validated
        // shader. The image and TLAS outlive the descriptor set and pool.
        unsafe {
            self.descriptor_layout = d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&bindings),
                None,
            )?;
            self.descriptor_pool = d.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(1)
                    .pool_sizes(&sizes),
                None,
            )?;
            let layouts = [self.descriptor_layout];
            self.descriptor = d.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(self.descriptor_pool)
                    .set_layouts(&layouts),
            )?[0];
            let image = [vk::DescriptorImageInfo::default()
                .image_view(self.view)
                .image_layout(Layout::GENERAL)];
            let handles = [self.acceleration.tlas()];
            let mut acceleration = vk::WriteDescriptorSetAccelerationStructureKHR::default()
                .acceleration_structures(&handles);
            d.update_descriptor_sets(
                &[
                    vk::WriteDescriptorSet::default()
                        .dst_set(self.descriptor)
                        .dst_binding(0)
                        .descriptor_type(storage)
                        .image_info(&image),
                    vk::WriteDescriptorSet::default()
                        .dst_set(self.descriptor)
                        .dst_binding(1)
                        .descriptor_type(tlas)
                        .descriptor_count(1)
                        .push_next(&mut acceleration),
                ],
                &[],
            );
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(vk::ShaderStageFlags::COMPUTE)
                .size(8)];
            self.layout = d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts)
                    .push_constant_ranges(&ranges),
                None,
            )?;
        }
        Ok(())
    }

    fn pipeline(&mut self) -> Result<(), vk::Result> {
        let d = &self.device;
        let code = include_bytes!(concat!(env!("OUT_DIR"), "/scene.spv"))
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect::<Vec<_>>();
        // SAFETY: Naga validated and compiled this module during the build.
        // The shader entrypoint, workgroup size and layout match our bindings.
        unsafe {
            let shader =
                d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(vk::ShaderStageFlags::COMPUTE)
                .module(shader)
                .name(c"main");
            let pipelines = d.create_compute_pipelines(
                vk::PipelineCache::null(),
                &[vk::ComputePipelineCreateInfo::default()
                    .stage(stage)
                    .layout(self.layout)],
                None,
            );
            d.destroy_shader_module(shader, None);
            self.pipeline = match pipelines {
                Ok(pipelines) => pipelines[0],
                Err((partial, error)) => {
                    for handle in partial {
                        d.destroy_pipeline(handle, None);
                    }
                    return Err(error);
                }
            };
        }
        Ok(())
    }

    pub fn draw(&mut self, frame: &Frame) -> Result<(), vk::Result> {
        let d = &self.device;
        let cmd = frame.commands;
        let all = Access::MEMORY_WRITE | Access::MEMORY_READ;
        // SAFETY: device and queue are stable for the cached Scene. We are
        // recording outside a render pass. No implicit ownership transfers.
        unsafe {
            if self
                .destination
                .is_none_or(|(format, _)| format != frame.format)
            {
                let target = frame
                    .instance
                    .get_physical_device_format_properties(frame.physical_device, frame.format);
                let can_blit = target
                    .optimal_tiling_features
                    .contains(vk::FormatFeatureFlags::BLIT_DST);
                if !can_blit {
                    eprintln!(
                        "Raytrace disabled for unsupported destination format {:?}",
                        frame.format
                    );
                }
                self.destination = Some((frame.format, can_blit));
            }
            if let Some((_, false)) = self.destination {
                return Ok(());
            }
            self.acceleration.prepare(frame);
            let quality = Quality::read();
            let update = self.drawn != Some(quality);
            if update {
                let old = if self.drawn.is_some() {
                    Layout::TRANSFER_SRC_OPTIMAL
                } else {
                    Layout::UNDEFINED
                };
                let access = if self.drawn.is_some() {
                    Access::TRANSFER_READ
                } else {
                    Access::empty()
                };
                d.cmd_pipeline_barrier(
                    cmd,
                    Stage::TRANSFER,
                    Stage::COMPUTE_SHADER,
                    vk::DependencyFlags::empty(),
                    &[],
                    &[],
                    &[barrier(
                        self.image,
                        old,
                        Layout::GENERAL,
                        access,
                        Access::SHADER_WRITE,
                    )],
                );
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
                d.cmd_bind_descriptor_sets(
                    cmd,
                    vk::PipelineBindPoint::COMPUTE,
                    self.layout,
                    0,
                    &[self.descriptor],
                    &[],
                );
                d.cmd_push_constants(
                    cmd,
                    self.layout,
                    vk::ShaderStageFlags::COMPUTE,
                    0,
                    &quality.constants(),
                );
                d.cmd_dispatch(cmd, WIDTH / 8, HEIGHT / 8, 1);
                self.drawn = Some(quality);
            }
            let transitions = [
                barrier(
                    frame.color,
                    Layout::GENERAL,
                    Layout::TRANSFER_DST_OPTIMAL,
                    all,
                    Access::TRANSFER_WRITE,
                ),
                barrier(
                    self.image,
                    Layout::GENERAL,
                    Layout::TRANSFER_SRC_OPTIMAL,
                    Access::SHADER_WRITE,
                    Access::TRANSFER_READ,
                ),
            ];
            d.cmd_pipeline_barrier(
                cmd,
                Stage::ALL_COMMANDS,
                Stage::TRANSFER,
                vk::DependencyFlags::empty(),
                &[],
                &[],
                &transitions[..1 + usize::from(update)],
            );
            d.cmd_blit_image(
                cmd,
                self.image,
                Layout::TRANSFER_SRC_OPTIMAL,
                frame.color,
                Layout::TRANSFER_DST_OPTIMAL,
                &[blit(frame.extent)],
                vk::Filter::NEAREST,
            );
            d.cmd_pipeline_barrier(
                cmd,
                Stage::TRANSFER,
                Stage::ALL_COMMANDS,
                vk::DependencyFlags::empty(),
                &[],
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
        #[cfg(feature = "validation")]
        self.check
            .verify(frame, self.image, self.drawn.expect("rendered"))?;
        Ok(())
    }
}

fn barrier(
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

fn blit(extent: vk::Extent2D) -> vk::ImageBlit {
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
        .src_offsets([offset(0, 0, 0), offset(WIDTH, HEIGHT, 1)])
        .dst_offsets([offset(x, margin, 0), offset(x + width, margin + height, 1)])
}

#[cfg(test)]
mod tests {
    use super::*;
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
