//! Each replacement references immutable BLASes. Hold on to old material
//! tables and handles until the renderer's two-deep submission ring retires.
use super::{Changes, Pos, Worker, current};
use crate::{
    acceleration::{Acceleration, Batch, Structure},
    buffer::Buffer,
    gpu,
};
use fabric::client::vulkan::{Frame, ash::vk};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

struct Section {
    blas: Arc<Structure>,
    faces: Box<[u32]>,
}

pub struct Snapshot {
    acceleration: Acceleration,
    materials: Buffer,
    lights: Buffer,
    last_use: u64,
    // A Vulkan handle can be recycled. The submission creating this immutable
    // snapshot identifies a change even after a full unload at the same origin.
    pub created: u64,
    pub origin: Pos,
}

impl Snapshot {
    pub fn tlas(&self) -> vk::AccelerationStructureKHR {
        self.acceleration.tlas()
    }

    pub fn materials(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.materials.handle)
            .range(vk::WHOLE_SIZE)
    }

    pub fn lights(&self) -> vk::DescriptorBufferInfo {
        vk::DescriptorBufferInfo::default()
            .buffer(self.lights.handle)
            .range(vk::WHOLE_SIZE)
    }
}

pub struct Index {
    worker: Worker,
    epoch: u64,
    sections: BTreeMap<Pos, Arc<Section>>,
    active: Option<Snapshot>,
    retired: VecDeque<Snapshot>,
}

impl Index {
    pub fn start() -> Result<Self, vk::Result> {
        Ok(Self {
            worker: Worker::start().map_err(|_| vk::Result::ERROR_INITIALIZATION_FAILED)?,
            epoch: 0,
            sections: BTreeMap::new(),
            active: None,
            retired: VecDeque::new(),
        })
    }

    fn update(&mut self, frame: &Frame, changes: Changes) -> Result<(), vk::Result> {
        if changes.epoch != self.epoch {
            self.epoch = changes.epoch;
            self.sections.clear();
            self.retire(frame);
        }
        if changes.sections.is_empty() {
            return Ok(());
        }
        let mut batch = Batch::new(frame, frame.ray_query().expect("negotiated ray queries"));
        let mut sections = self.sections.clone();
        for (at, change) in changes.sections {
            match change {
                None => {
                    sections.remove(&at);
                }
                Some(surface) => {
                    let blas = batch.upload(surface.mesh)?;
                    let faces = surface.faces.into_boxed_slice();
                    sections.insert(at, Arc::new(Section { blas, faces }));
                }
            }
        }
        if sections.is_empty() {
            self.retire(frame);
            self.sections.clear();
            return Ok(());
        }
        let origin = changes.lights.origin;
        let mut table = Vec::new();
        for (at, section) in &sections {
            let offset = std::array::from_fn(|i| (at[i] * 16 - origin[i]) as f32);
            if table.len() + section.faces.len() > 0x00ff_ffff {
                return Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY);
            }
            batch.instance(&section.blas, table.len() as u32, 1., offset);
            table.extend_from_slice(&section.faces);
        }
        let materials = Buffer::mapped(frame, &table, vk::BufferUsageFlags::STORAGE_BUFFER)?;
        let lights = Buffer::mapped(
            frame,
            &changes.lights.entries,
            vk::BufferUsageFlags::STORAGE_BUFFER,
        )?;
        let acceleration = batch.finish()?;
        #[cfg(feature = "validation")]
        if self.active.is_none() {
            println!(
                "RUST_RAYTRACE_TERRAIN sections={} quads={}",
                sections.len(),
                table.len()
            );
        }
        self.retire(frame);
        self.sections = sections;
        self.active = Some(Snapshot {
            acceleration,
            materials,
            lights,
            last_use: frame.submission,
            created: frame.submission,
            origin,
        });
        Ok(())
    }

    fn retire(&mut self, frame: &Frame) {
        if let Some(old) = self.active.take()
            && !gpu::completed(old.last_use, frame.submission)
        {
            self.retired.push_back(old);
        }
    }

    pub fn prepare(&mut self, frame: &Frame) -> Result<Option<&Snapshot>, vk::Result> {
        while self
            .retired
            .front()
            .is_some_and(|old| gpu::completed(old.last_use, frame.submission))
        {
            self.retired.pop_front();
        }
        // Drop the region lock before uploading any data. A lost worker
        // should go through the normal disable/continue screen, even if it
        // exited between an empty poll and the next submission.
        let pending = self
            .worker
            .poll(self.epoch, &mut current())
            .map_err(|error| {
                eprintln!("Ray tracing terrain worker stopped: {error}");
                vk::Result::ERROR_INITIALIZATION_FAILED
            })?;
        if let Some(changes) = pending {
            self.update(frame, changes)?;
        }
        if let Some(snapshot) = &mut self.active {
            snapshot.last_use = frame.submission;
            snapshot.acceleration.prepare(frame);
        }
        Ok(self.active.as_ref())
    }
}
