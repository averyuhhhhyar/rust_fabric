//! Record triangle BLAS builds together, followed by one TLAS build. The
//! render queue owns all commands. Unchanged instances retain their BLAS.
use crate::{buffer::Buffer, mesh::Mesh};
use fabric::client::vulkan::{
    Frame,
    ash::{khr::acceleration_structure::Device, vk},
};
use std::sync::Arc;
use vk::{
    AccelerationStructureGeometryKHR as Geometry, AccelerationStructureTypeKHR as Level,
    AccessFlags as Access, BufferUsageFlags as Usage, PipelineStageFlags as Stage,
};

pub struct Structure {
    api: Device,
    handle: vk::AccelerationStructureKHR,
    _storage: Buffer,
}

impl Drop for Structure {
    fn drop(&mut self) {
        // SAFETY: before the backing buffer is freed, after shutdown or a
        // failed setup that recorded no work. The device is still alive.
        unsafe { self.api.destroy_acceleration_structure(self.handle, None) };
    }
}

#[derive(Clone, Copy)]
pub enum Visibility {
    Opaque,
    Leaves,
}

impl Structure {
    fn instance(
        &self,
        id: u32,
        scale: f32,
        [x, y, z]: [f32; 3],
        visibility: Visibility,
    ) -> vk::AccelerationStructureInstanceKHR {
        let info = vk::AccelerationStructureDeviceAddressInfoKHR::default()
            .acceleration_structure(self.handle);
        // SAFETY: query a live BLAS with device-addressable backing. The
        // referenced BLAS is built before the GPU consumes this instance.
        let address = unsafe { self.api.get_acceleration_structure_device_address(&info) };
        // Primary and AO rays select only bit zero. Light rays also see
        // bit one and confirm each non-opaque leaf against its texel mask.
        let (mask, flags) = match visibility {
            Visibility::Opaque => (1, 0),
            Visibility::Leaves => (
                2,
                vk::GeometryInstanceFlagsKHR::FORCE_NO_OPAQUE.as_raw() as u8,
            ),
        };
        vk::AccelerationStructureInstanceKHR {
            transform: vk::TransformMatrixKHR {
                matrix: [scale, 0., 0., x, 0., scale, 0., y, 0., 0., scale, z],
            },
            instance_custom_index_and_mask: vk::Packed24_8::new(id, mask),
            instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(0, flags),
            acceleration_structure_reference: vk::AccelerationStructureReferenceKHR {
                device_handle: address,
            },
        }
    }
}

struct Build {
    geometry: [Geometry<'static>; 1],
    level: Level,
    count: u32,
    _inputs: Vec<Buffer>,
}

impl Build {
    fn triangles(frame: &Frame, mesh: Mesh) -> Result<Self, vk::Result> {
        let vertices = Buffer::upload(frame, &mesh.vertices)?;
        let indices = Buffer::upload(frame, &mesh.triangles)?;
        let triangles = vk::AccelerationStructureGeometryTrianglesDataKHR::default()
            .vertex_format(vk::Format::R32G32B32_SFLOAT)
            .vertex_data(vertices.input())
            .vertex_stride(size_of::<[f32; 3]>() as u64)
            .max_vertex(mesh.vertices.len() as u32 - 1)
            .index_type(vk::IndexType::UINT32)
            .index_data(indices.input());
        let geometry = Geometry::default()
            .geometry_type(vk::GeometryTypeKHR::TRIANGLES)
            .flags(vk::GeometryFlagsKHR::OPAQUE)
            .geometry(vk::AccelerationStructureGeometryDataKHR { triangles });
        Ok(Self {
            geometry: [geometry],
            level: Level::BOTTOM_LEVEL,
            count: mesh.triangles.len() as u32,
            _inputs: vec![vertices, indices],
        })
    }

    fn instances(
        frame: &Frame,
        transforms: &[vk::AccelerationStructureInstanceKHR],
    ) -> Result<Self, vk::Result> {
        let data = Buffer::upload(frame, transforms)?;
        if !data.address.is_multiple_of(16) {
            return Err(vk::Result::ERROR_FEATURE_NOT_PRESENT);
        }
        let instances =
            vk::AccelerationStructureGeometryInstancesDataKHR::default().data(data.input());
        let geometry = Geometry::default()
            .geometry_type(vk::GeometryTypeKHR::INSTANCES)
            .geometry(vk::AccelerationStructureGeometryDataKHR { instances });
        Ok(Self {
            geometry: [geometry],
            level: Level::TOP_LEVEL,
            count: transforms.len() as u32,
            _inputs: vec![data],
        })
    }

    fn info(&self) -> vk::AccelerationStructureBuildGeometryInfoKHR<'_> {
        vk::AccelerationStructureBuildGeometryInfoKHR::default()
            .ty(self.level)
            .flags(vk::BuildAccelerationStructureFlagsKHR::PREFER_FAST_TRACE)
            .mode(vk::BuildAccelerationStructureModeKHR::BUILD)
            .geometries(&self.geometry)
    }

    fn allocate(
        &self,
        frame: &Frame,
        api: &Device,
        scratch: &mut u64,
    ) -> Result<Structure, vk::Result> {
        let mut sizes = vk::AccelerationStructureBuildSizesInfoKHR::default();
        // SAFETY: query precisely the same geometry, count and flags used to
        // record the build. Both the storage buffer and API outlive the handle.
        unsafe {
            api.get_acceleration_structure_build_sizes(
                vk::AccelerationStructureBuildTypeKHR::DEVICE,
                &self.info(),
                &[self.count],
                &mut sizes,
            );
            *scratch = sizes.build_scratch_size;
            let storage = Buffer::local(
                frame,
                sizes.acceleration_structure_size,
                Usage::ACCELERATION_STRUCTURE_STORAGE_KHR,
            )?;
            let info = vk::AccelerationStructureCreateInfoKHR::default()
                .ty(self.level)
                .buffer(storage.handle)
                .size(sizes.acceleration_structure_size);
            Ok(Structure {
                api: api.clone(),
                handle: api.create_acceleration_structure(&info, None)?,
                _storage: storage,
            })
        }
    }

    fn commands(
        &self,
        target: &Structure,
        scratch: u64,
    ) -> vk::AccelerationStructureBuildGeometryInfoKHR<'_> {
        self.info()
            .dst_acceleration_structure(target.handle)
            .scratch_data(vk::DeviceOrHostAddressKHR {
                device_address: scratch,
            })
    }

    fn range(&self) -> [vk::AccelerationStructureBuildRangeInfoKHR; 1] {
        [vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(self.count)]
    }
}

struct BottomBuild {
    build: Build,
    target: Arc<Structure>,
    offset: u64,
}

pub struct Batch<'a> {
    frame: &'a Frame,
    api: &'a Device,
    alignment: u64,
    bytes: u64,
    bottom: Vec<BottomBuild>,
    transforms: Vec<vk::AccelerationStructureInstanceKHR>,
    instances: Vec<Arc<Structure>>,
}

impl<'a> Batch<'a> {
    pub fn new(frame: &'a Frame, api: &'a Device) -> Self {
        let mut props = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut detail = vk::PhysicalDeviceProperties2::default().push_next(&mut props);
        // SAFETY: the device negotiated VK_KHR_acceleration_structure.
        unsafe {
            frame
                .instance
                .get_physical_device_properties2(frame.physical_device, &mut detail)
        };
        Self {
            frame,
            api,
            alignment: u64::from(props.min_acceleration_structure_scratch_offset_alignment),
            bytes: 0,
            bottom: Vec::new(),
            transforms: Vec::new(),
            instances: Vec::new(),
        }
    }

    pub fn upload(&mut self, mesh: Mesh) -> Result<Arc<Structure>, vk::Result> {
        let build = Build::triangles(self.frame, mesh)?;
        let mut size = 0;
        let target = Arc::new(build.allocate(self.frame, self.api, &mut size)?);
        let offset = self.bytes.next_multiple_of(self.alignment);
        self.bytes = offset + size;
        self.bottom.push(BottomBuild {
            build,
            target: target.clone(),
            offset,
        });
        Ok(target)
    }

    pub fn instance(
        &mut self,
        target: &Arc<Structure>,
        material: u32,
        scale: f32,
        offset: [f32; 3],
        visibility: Visibility,
    ) {
        assert!(material <= 0x00ff_ffff);
        self.transforms
            .push(target.instance(material, scale, offset, visibility));
        self.instances.push(target.clone());
    }

    pub fn finish(self) -> Result<Acceleration, vk::Result> {
        let build = Build::instances(self.frame, &self.transforms)?;
        let mut top_bytes = 0;
        let top = build.allocate(self.frame, self.api, &mut top_bytes)?;
        let bytes = top_bytes.max(self.bytes) + self.alignment - 1;
        let scratch = Buffer::local(self.frame, bytes, Usage::STORAGE_BUFFER)?;
        let address = scratch.address.next_multiple_of(self.alignment);
        Ok(Acceleration {
            top,
            _instances: self.instances,
            preparation: Some(Preparation {
                bottom: self.bottom,
                build,
                address,
                _scratch: scratch,
                submitted: None,
            }),
        })
    }
}

struct Preparation {
    bottom: Vec<BottomBuild>,
    build: Build,
    _scratch: Buffer,
    address: u64,
    submitted: Option<u64>,
}

pub struct Acceleration {
    // Drop in this order. Instances cannot outlive the BLASes they reference.
    top: Structure,
    _instances: Vec<Arc<Structure>>,
    preparation: Option<Preparation>,
}

impl Acceleration {
    pub fn demo(frame: &Frame, api: &Device) -> Result<Self, vk::Result> {
        let mut batch = Batch::new(frame, api);
        let sphere = batch.upload(Mesh::sphere())?;
        let floor = batch.upload(Mesh::ground())?;
        batch.instance(&sphere, 1, 0.83, [-0.80, 0.83, 0.], Visibility::Opaque);
        batch.instance(&sphere, 2, 0.65, [0.85, 0.65, 0.23], Visibility::Opaque);
        batch.instance(&floor, 3, 1., [0.; 3], Visibility::Opaque);
        let triangles: u32 = batch.bottom.iter().map(|part| part.build.count).sum();
        println!(
            "RUST_RAYTRACE_ACCELERATION triangles={triangles} instances=3 scratch_bytes={}",
            batch.bytes
        );
        batch.finish()
    }

    pub fn tlas(&self) -> vk::AccelerationStructureKHR {
        self.top.handle
    }

    pub fn prepare(&mut self, frame: &Frame) {
        let Some(build) = &mut self.preparation else {
            return;
        };
        if let Some(submitted) = build.submitted {
            if crate::gpu::completed(submitted, frame.submission) {
                self.preparation = None;
            }
            return;
        }
        let stage = Stage::ACCELERATION_STRUCTURE_BUILD_KHR;
        let read = Access::ACCELERATION_STRUCTURE_READ_KHR;
        let write = Access::ACCELERATION_STRUCTURE_WRITE_KHR;
        let barrier = |src, dst, before, after| {
            let memory = vk::MemoryBarrier::default()
                .src_access_mask(before)
                .dst_access_mask(after);
            // SAFETY: commands are recorded outside a render pass on the same
            // queue. Each dependency covers the preceding scratch and AS writes.
            unsafe {
                frame.device.cmd_pipeline_barrier(
                    frame.commands,
                    src,
                    dst,
                    vk::DependencyFlags::empty(),
                    &[memory],
                    &[],
                    &[],
                );
            }
        };
        let api = &self.top.api;
        barrier(Stage::HOST, stage, Access::HOST_WRITE, Access::SHADER_READ);
        if !build.bottom.is_empty() {
            let infos: Vec<_> = build
                .bottom
                .iter()
                .map(|b| b.build.commands(&b.target, build.address + b.offset))
                .collect();
            let ranges: Vec<_> = build.bottom.iter().map(|b| b.build.range()).collect();
            let slices: Vec<_> = ranges.iter().map(|r| r.as_slice()).collect();
            // SAFETY: all targets and scratch slices are disjoint. Vertex,
            // index and scratch buffers stay alive through the submission.
            unsafe { api.cmd_build_acceleration_structures(frame.commands, &infos, &slices) };
        }
        // Also cover pre-existing BLASes from previous submissions.
        barrier(stage, stage, write, read | write);
        let top = build.build.commands(&self.top, build.address);
        // SAFETY: the scratch area may be reused after the preceding barrier.
        // All referenced BLASes are built and retained in self._instances.
        unsafe {
            api.cmd_build_acceleration_structures(frame.commands, &[top], &[&build.build.range()])
        };
        barrier(stage, Stage::COMPUTE_SHADER, write, read);
        build.submitted = Some(frame.submission);
    }
}
