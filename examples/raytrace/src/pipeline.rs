//! Pipelines are created on the shader worker. Only the render thread
//! updates descriptors or records commands, once per pass and submission.
use fabric::client::vulkan::{
    Frame,
    ash::{self, vk},
};
use vk::{DescriptorType as Type, ShaderStageFlags as Shader};

pub enum Input {
    Storage(vk::ImageView),
    Read(vk::ImageView),
    Scene(vk::AccelerationStructureKHR),
    Table(vk::DescriptorBufferInfo),
}

impl Input {
    fn ty(&self) -> Type {
        match self {
            Self::Storage(_) => Type::STORAGE_IMAGE,
            Self::Read(_) => Type::SAMPLED_IMAGE,
            Self::Scene(_) => Type::ACCELERATION_STRUCTURE_KHR,
            Self::Table(_) => Type::STORAGE_BUFFER,
        }
    }
}

pub struct Pass {
    device: ash::Device,
    descriptor_layout: vk::DescriptorSetLayout,
    pool: vk::DescriptorPool,
    sets: [vk::DescriptorSet; 2],
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    bindings: &'static [Type],
    constants: u32,
    previous: Option<u64>,
}

impl Drop for Pass {
    fn drop(&mut self) {
        // SAFETY: a failed pipeline setup has never submitted commands. On
        // normal shutdown, RenderPearl waits for its graphics queue first.
        unsafe {
            let d = &self.device;
            d.destroy_pipeline(self.pipeline, None);
            d.destroy_pipeline_layout(self.layout, None);
            d.destroy_descriptor_pool(self.pool, None);
            d.destroy_descriptor_set_layout(self.descriptor_layout, None);
        }
    }
}

impl Pass {
    pub fn compile(
        d: &ash::Device,
        code: &[u8],
        bindings: &'static [Type],
        constants: u32,
    ) -> Result<Self, vk::Result> {
        let words = code
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect::<Vec<_>>();
        let entries = bindings
            .iter()
            .enumerate()
            .map(|(binding, &ty)| {
                vk::DescriptorSetLayoutBinding::default()
                    .binding(binding as u32)
                    .descriptor_type(ty)
                    .descriptor_count(1)
                    .stage_flags(Shader::COMPUTE)
            })
            .collect::<Vec<_>>();
        let sizes = bindings
            .iter()
            .map(|&ty| vk::DescriptorPoolSize {
                ty,
                descriptor_count: 2,
            })
            .collect::<Vec<_>>();
        let mut pass = Self {
            device: d.clone(),
            descriptor_layout: vk::DescriptorSetLayout::null(),
            pool: vk::DescriptorPool::null(),
            sets: [vk::DescriptorSet::null(); 2],
            layout: vk::PipelineLayout::null(),
            pipeline: vk::Pipeline::null(),
            bindings,
            constants,
            previous: None,
        };
        // SAFETY: the embedded SPIR-V is generated from the corresponding
        // WGSL at build time. Layouts, constants and entry point match it.
        // Handles become owned immediately, including partial creation.
        unsafe {
            pass.descriptor_layout = d.create_descriptor_set_layout(
                &vk::DescriptorSetLayoutCreateInfo::default().bindings(&entries),
                None,
            )?;
            pass.pool = d.create_descriptor_pool(
                &vk::DescriptorPoolCreateInfo::default()
                    .max_sets(2)
                    .pool_sizes(&sizes),
                None,
            )?;
            let layouts = [pass.descriptor_layout; 2];
            let sets = d.allocate_descriptor_sets(
                &vk::DescriptorSetAllocateInfo::default()
                    .descriptor_pool(pass.pool)
                    .set_layouts(&layouts),
            )?;
            pass.sets.copy_from_slice(&sets);
            let ranges = [vk::PushConstantRange::default()
                .stage_flags(Shader::COMPUTE)
                .size(constants)];
            pass.layout = d.create_pipeline_layout(
                &vk::PipelineLayoutCreateInfo::default()
                    .set_layouts(&layouts[..1])
                    .push_constant_ranges(&ranges),
                None,
            )?;
            let module =
                d.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&words), None)?;
            let stage = vk::PipelineShaderStageCreateInfo::default()
                .stage(Shader::COMPUTE)
                .module(module)
                .name(c"main");
            let info = vk::ComputePipelineCreateInfo::default()
                .stage(stage)
                .layout(pass.layout);
            let result = d.create_compute_pipelines(vk::PipelineCache::null(), &[info], None);
            d.destroy_shader_module(module, None);
            pass.pipeline = match result {
                Ok(pipelines) => pipelines[0],
                Err((partial, error)) => {
                    for handle in partial {
                        d.destroy_pipeline(handle, None);
                    }
                    return Err(error);
                }
            };
        }
        Ok(pass)
    }

    pub fn dispatch<const N: usize>(
        &mut self,
        frame: &Frame,
        size: vk::Extent2D,
        bindings: [Input; N],
        constants: &[u8],
    ) {
        assert_eq!(self.constants as usize, constants.len());
        assert!(
            bindings
                .iter()
                .map(Input::ty)
                .eq(self.bindings.iter().copied())
        );
        assert_ne!(self.previous, Some(frame.submission));
        self.previous = Some(frame.submission);
        let set = self.sets[(frame.submission & 1) as usize];
        let images = bindings.each_ref().map(|b| {
            let view = match b {
                Input::Storage(view) | Input::Read(view) => *view,
                _ => vk::ImageView::null(),
            };
            vk::DescriptorImageInfo::default()
                .image_view(view)
                .image_layout(vk::ImageLayout::GENERAL)
        });
        let handles = [bindings
            .iter()
            .find_map(|b| match b {
                Input::Scene(handle) => Some(*handle),
                _ => None,
            })
            .unwrap_or_default()];
        let mut link = vk::WriteDescriptorSetAccelerationStructureKHR::default()
            .acceleration_structures(&handles);
        let mut acceleration = Some(&mut link);
        let mut writes = [vk::WriteDescriptorSet::default(); N];
        for (i, input) in bindings.iter().enumerate() {
            let write = vk::WriteDescriptorSet::default()
                .dst_set(set)
                .dst_binding(i as u32)
                .descriptor_type(input.ty())
                .descriptor_count(1);
            writes[i] = match input {
                Input::Read(_) | Input::Storage(_) => write.image_info(&images[i..i + 1]),
                Input::Table(desc) => write.buffer_info(std::slice::from_ref(desc)),
                Input::Scene(_) => write.push_next(acceleration.take().expect("one TLAS")),
            };
        }
        let cmd = frame.commands;
        // SAFETY: the encoder has retired submission N-2 before we update the
        // corresponding set. Each image and buffer stays alive until then.
        unsafe {
            let d = &self.device;
            d.update_descriptor_sets(&writes, &[]);
            d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
            d.cmd_bind_descriptor_sets(
                cmd,
                vk::PipelineBindPoint::COMPUTE,
                self.layout,
                0,
                &[set],
                &[],
            );
            d.cmd_push_constants(cmd, self.layout, Shader::COMPUTE, 0, constants);
            d.cmd_dispatch(cmd, size.width.div_ceil(8), size.height.div_ceil(8), 1);
        }
    }
}
