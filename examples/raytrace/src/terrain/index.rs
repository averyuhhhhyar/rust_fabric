//! Each replacement references immutable BLASes. Hold on to old material
//! tables and handles until the renderer's two-deep submission ring retires.
use super::{Changes, Pos, Surface, Worker, current};
use crate::{
    acceleration::{Acceleration, Batch, Structure, Visibility},
    buffer::Buffer,
    gpu,
};
use fabric::client::vulkan::{Frame, ash::vk};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::Arc,
};

struct Section {
    opaque: Option<Part>,
    leaves: Option<Part>,
}

struct Part {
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
        for (at, opaque, leaves) in changes.sections {
            if opaque.is_none() && leaves.is_none() {
                sections.remove(&at);
                continue;
            }
            let mut upload = |surface: Surface| -> Result<Part, vk::Result> {
                let blas = batch.upload(surface.mesh)?;
                let faces = surface.faces.into_boxed_slice();
                Ok(Part { blas, faces })
            };
            let section = Section {
                opaque: opaque.map(&mut upload).transpose()?,
                leaves: leaves.map(upload).transpose()?,
            };
            sections.insert(at, Arc::new(section));
        }
        if sections.is_empty() {
            self.retire(frame);
            self.sections.clear();
            return Ok(());
        }
        let origin = changes.lights.origin;
        // Prepend the masks to the existing immutable material buffer.
        // Per-instance custom indices still point to the first face word.
        let mut table = changes.masks;
        #[cfg(feature = "validation")]
        let mask_words = table.len();
        for (at, section) in &sections {
            let offset = std::array::from_fn(|i| (at[i] * 16 - origin[i]) as f32);
            for (visibility, part) in [
                (Visibility::Opaque, &section.opaque),
                (Visibility::Leaves, &section.leaves),
            ] {
                let Some(part) = part else { continue };
                if table.len() + part.faces.len() > 0x00ff_ffff {
                    return Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY);
                }
                batch.instance(&part.blas, table.len() as u32, 1., offset, visibility);
                table.extend_from_slice(&part.faces);
            }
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
                table.len() - mask_words
            );
        }
        #[cfg(feature = "validation")]
        if mask_words != 0 && !self.sections.values().any(|s| s.leaves.is_some()) {
            let quads: usize = sections
                .values()
                .filter_map(|s| s.leaves.as_ref())
                .map(|part| part.faces.len())
                .sum();
            if quads != 0 {
                println!(
                    "RUST_RAYTRACE_LEAVES masks={} quads={quads}",
                    mask_words / 48
                );
            }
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
