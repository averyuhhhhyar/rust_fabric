//! Small dedicated allocations for building one immutable scene.
use fabric::client::vulkan::{
    Frame,
    ash::{self, vk},
};
use vk::{BufferUsageFlags as Usage, MemoryPropertyFlags as Memory};

pub struct Buffer {
    device: ash::Device,
    pub handle: vk::Buffer,
    memory: vk::DeviceMemory,
    #[cfg(feature = "validation")]
    allocation: crate::validation::Allocation,
    pub address: vk::DeviceAddress,
}

impl Buffer {
    pub fn local(frame: &Frame, size: u64, usage: Usage) -> Result<Self, vk::Result> {
        Self::new(frame, size, usage, Memory::DEVICE_LOCAL)
    }

    pub fn upload<T: Copy>(frame: &Frame, data: &[T]) -> Result<Self, vk::Result> {
        Self::mapped(
            frame,
            data,
            Usage::ACCELERATION_STRUCTURE_BUILD_INPUT_READ_ONLY_KHR,
        )
    }

    pub fn mapped<T: Copy>(frame: &Frame, data: &[T], usage: Usage) -> Result<Self, vk::Result> {
        let size = size_of_val(data) as u64;
        let buffer = Self::new(
            frame,
            size,
            usage,
            Memory::HOST_VISIBLE | Memory::HOST_COHERENT,
        )?;
        // SAFETY: this freshly allocated coherent buffer has exactly enough
        // room for the slice. No GPU work references it before it is unmapped.
        unsafe {
            let mapped =
                frame
                    .device
                    .map_memory(buffer.memory, 0, size, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), mapped.cast(), size as usize);
            frame.device.unmap_memory(buffer.memory);
        }
        Ok(buffer)
    }

    fn new(frame: &Frame, size: u64, usage: Usage, flags: Memory) -> Result<Self, vk::Result> {
        let d = &frame.device;
        let info = vk::BufferCreateInfo::default()
            .size(size)
            .usage(usage | Usage::SHADER_DEVICE_ADDRESS)
            .sharing_mode(vk::SharingMode::EXCLUSIVE);
        // SAFETY: the negotiated feature set includes bufferDeviceAddress.
        // Bind at offset zero to a compatible dedicated allocation. Each
        // handle is immediately owned, even when a later operation fails.
        unsafe {
            let mut result = Self {
                device: d.clone(),
                handle: d.create_buffer(&info, None)?,
                memory: vk::DeviceMemory::null(),
                #[cfg(feature = "validation")]
                allocation: crate::validation::Allocation::default(),
                address: 0,
            };
            let req = d.get_buffer_memory_requirements(result.handle);
            let mut address = vk::MemoryAllocateFlagsInfo::default()
                .flags(vk::MemoryAllocateFlags::DEVICE_ADDRESS);
            let allocation = crate::gpu::allocation(frame, req, flags)?.push_next(&mut address);
            result.memory = d.allocate_memory(&allocation, None)?;
            #[cfg(feature = "validation")]
            result.allocation.record(req.size);
            d.bind_buffer_memory(result.handle, result.memory, 0)?;
            result.address = d.get_buffer_device_address(
                &vk::BufferDeviceAddressInfo::default().buffer(result.handle),
            );
            Ok(result)
        }
    }

    pub fn input(&self) -> vk::DeviceOrHostAddressConstKHR {
        vk::DeviceOrHostAddressConstKHR {
            device_address: self.address,
        }
    }
}

impl Drop for Buffer {
    fn drop(&mut self) {
        // SAFETY: the owning scene retires these after its submission is
        // complete, on queue idle, or before any submission on setup failure.
        unsafe {
            self.device.destroy_buffer(self.handle, None);
            self.device.free_memory(self.memory, None);
        }
    }
}
