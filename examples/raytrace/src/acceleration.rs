//! Build two triangle BLASes and their three TLAS instances on Minecraft's
//! existing graphics queue. No host-side traversal or private queue submission.
use crate::{buffer::Buffer, mesh::Mesh};
use fabric::client::vulkan::{
    Frame,
    ash::{khr::acceleration_structure::Device, vk},
};
use vk::{
    AccelerationStructureGeometryKHR as Geometry, AccelerationStructureTypeKHR as Level,
    AccessFlags as Access, BufferUsageFlags as Usage, PipelineStageFlags as Stage,
};

struct Structure {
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

impl Structure {
    fn instance(
        &self,
        id: u32,
        scale: f32,
        [x, y, z]: [f32; 3],
    ) -> vk::AccelerationStructureInstanceKHR {
        let info = vk::AccelerationStructureDeviceAddressInfoKHR::default()
            .acceleration_structure(self.handle);
        // SAFETY: query a live BLAS with device-addressable backing. The
        // referenced BLAS is built before the GPU consumes this instance.
        let address = unsafe { self.api.get_acceleration_structure_device_address(&info) };
        vk::AccelerationStructureInstanceKHR {
            transform: vk::TransformMatrixKHR {
                matrix: [scale, 0., 0., x, 0., scale, 0., y, 0., 0., scale, z],
            },
            instance_custom_index_and_mask: vk::Packed24_8::new(id, 0xff),
            instance_shader_binding_table_record_offset_and_flags: vk::Packed24_8::new(0, 0),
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

    fn instances(frame: &Frame, sphere: &Structure, floor: &Structure) -> Result<Self, vk::Result> {
        let transforms = [
            sphere.instance(1, 0.83, [-0.80, 0.83, 0.]),
            sphere.instance(2, 0.65, [0.85, 0.65, 0.23]),
            floor.instance(3, 1., [0.; 3]),
        ];
        let data = Buffer::upload(frame, &transforms)?;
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
            *scratch = (*scratch).max(sizes.build_scratch_size);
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

    fn record(&self, frame: &Frame, target: &Structure, scratch: u64) {
        let info = self
            .info()
            .dst_acceleration_structure(target.handle)
            .scratch_data(vk::DeviceOrHostAddressKHR {
                device_address: scratch,
            });
        let range =
            vk::AccelerationStructureBuildRangeInfoKHR::default().primitive_count(self.count);
        // SAFETY: recorded on the owning queue into the matching storage.
        // Scratch reuse and the BLAS/TLAS dependency are ordered below.
        unsafe {
            target
                .api
                .cmd_build_acceleration_structures(frame.commands, &[info], &[&[range]]);
        }
    }
}

struct Preparation {
    sphere: Build,
    floor: Build,
    scene: Build,
    _scratch: Buffer,
    address: u64,
    submitted: Option<u64>,
}

pub struct Acceleration {
    // Drop in this order. Instances cannot outlive the BLASes they reference.
    top: Structure,
    sphere: Structure,
    floor: Structure,
    preparation: Option<Preparation>,
}

impl Acceleration {
    pub fn new(frame: &Frame, api: &Device) -> Result<Self, vk::Result> {
        let mut props = vk::PhysicalDeviceAccelerationStructurePropertiesKHR::default();
        let mut detail = vk::PhysicalDeviceProperties2::default().push_next(&mut props);
        // SAFETY: the device negotiated VK_KHR_acceleration_structure.
        unsafe {
            frame
                .instance
                .get_physical_device_properties2(frame.physical_device, &mut detail)
        };
        let alignment = u64::from(props.min_acceleration_structure_scratch_offset_alignment);
        let mut bytes = 0;
        let ball = Build::triangles(frame, Mesh::sphere())?;
        let ground = Build::triangles(frame, Mesh::ground())?;
        let sphere = ball.allocate(frame, api, &mut bytes)?;
        let floor = ground.allocate(frame, api, &mut bytes)?;
        let scene = Build::instances(frame, &sphere, &floor)?;
        let top = scene.allocate(frame, api, &mut bytes)?;
        let scratch = Buffer::local(frame, bytes + alignment - 1, Usage::STORAGE_BUFFER)?;
        let address = scratch.address.next_multiple_of(alignment);
        println!(
            "RUST_RAYTRACE_ACCELERATION triangles={} instances={} scratch_bytes={bytes}",
            ball.count + ground.count,
            scene.count
        );
        Ok(Self {
            top,
            sphere,
            floor,
            preparation: Some(Preparation {
                sphere: ball,
                floor: ground,
                scene,
                address,
                _scratch: scratch,
                submitted: None,
            }),
        })
    }

    pub fn tlas(&self) -> vk::AccelerationStructureKHR {
        self.top.handle
    }

    pub fn prepare(&mut self, frame: &Frame) {
        let Some(build) = &mut self.preparation else {
            return;
        };
        if let Some(submitted) = build.submitted {
            if frame.submission >= submitted + 2 {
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
        barrier(Stage::HOST, stage, Access::HOST_WRITE, Access::SHADER_READ);
        build.sphere.record(frame, &self.sphere, build.address);
        barrier(stage, stage, write, read | write);
        build.floor.record(frame, &self.floor, build.address);
        barrier(stage, stage, write, read | write);
        build.scene.record(frame, &self.top, build.address);
        barrier(stage, Stage::COMPUTE_SHADER, write, read);
        build.submitted = Some(frame.submission);
    }
}
