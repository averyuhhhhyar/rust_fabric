//! The live world and the optional ray-query demonstration. Color and depth
//! stay in Minecraft's device. A submission slot owns all resizeable outputs.
use crate::{
    acceleration::Acceleration,
    buffer::Buffer,
    gpu::{self, Image},
    history::{self, History, View},
    pipeline::{Input, Pass},
    settings::Quality,
    terrain::Index,
};
use fabric::client::vulkan::{Frame, World, ash::vk};
use vk::{AccessFlags as Access, ImageLayout as Layout, PipelineStageFlags as Stage};

pub struct Demo {
    acceleration: Acceleration,
    image: Image,
    drawn: Option<Quality>,
    last: Option<u64>,
    #[cfg(feature = "validation")]
    check: crate::validation::Readback,
}

impl Demo {
    pub fn new(frame: &Frame) -> Result<Self, vk::Result> {
        Ok(Self {
            acceleration: Acceleration::demo(frame, frame.ray_query().expect("ray query device"))?,
            image: Image::new(
                frame,
                vk::Extent2D {
                    width: gpu::EXTENT.width,
                    height: gpu::EXTENT.height,
                },
                gpu::FORMAT,
            )?,
            drawn: None,
            last: None,
            #[cfg(feature = "validation")]
            check: crate::validation::Readback::new(frame)?,
        })
    }

    pub fn draw(
        &mut self,
        frame: &Frame,
        pass: &mut Pass,
        quality: Quality,
    ) -> Result<(), vk::Result> {
        if self.last == Some(frame.submission) {
            return Ok(());
        }
        self.last = Some(frame.submission);
        self.acceleration.prepare(frame);
        let changed = self
            .drawn
            .is_none_or(|q| q.constants() != quality.constants());
        if changed {
            gpu::transition(
                frame,
                Stage::TRANSFER,
                Stage::COMPUTE_SHADER,
                &[],
                &[self.image.writable(self.drawn.is_some())],
            );
            pass.dispatch(
                frame,
                self.image.size,
                [
                    Input::Storage(self.image.view),
                    Input::Scene(self.acceleration.tlas()),
                ],
                &quality.constants(),
            );
            self.drawn = Some(quality);
        }
        gpu::composite(frame, &self.image, changed, gpu::blit(frame.extent));
        #[cfg(feature = "validation")]
        self.check.verify(frame, self.image.handle, quality)?;
        Ok(())
    }
}

struct Targets {
    lit: Image,
    final_image: Image,
    visibility: Buffer,
    can_accumulate: bool,
}

impl Targets {
    fn visibility(frame: &Frame, size: vk::Extent2D) -> Result<(Buffer, bool), vk::Result> {
        let allocate = |bytes| Buffer::local(frame, bytes, vk::BufferUsageFlags::STORAGE_BUFFER);
        if let Some(bytes) = history::bytes(size.width, size.height) {
            match allocate(bytes) {
                Ok(buffer) => return Ok((buffer, true)),
                Err(vk::Result::ERROR_OUT_OF_DEVICE_MEMORY) => {}
                Err(error) => return Err(error),
            }
        }
        // The descriptor must remain valid even when the shader skips all
        // history accesses. Keep the original per-frame hardware rays.
        Ok((allocate(4)?, false))
    }

    fn get<'a>(
        slot: &'a mut Option<Self>,
        frame: &Frame,
        scale: u32,
    ) -> Result<&'a Self, vk::Result> {
        let reduced = vk::Extent2D {
            width: frame.extent.width.div_ceil(scale),
            height: frame.extent.height.div_ceil(scale),
        };
        if slot
            .as_ref()
            .is_none_or(|t| t.final_image.size != frame.extent || t.lit.size != reduced)
        {
            // The slot's previous use has already retired, even on resize.
            let lit = Image::new(frame, reduced, gpu::LIGHT)?;
            let final_image = Image::new(frame, frame.extent, gpu::FORMAT)?;
            let (visibility, can_accumulate) = Self::visibility(frame, reduced)?;
            *slot = Some(Self {
                lit,
                final_image,
                visibility,
                can_accumulate,
            });
        }
        Ok(slot.as_ref().expect("allocated targets"))
    }
}

pub struct Lighting {
    targets: [Option<Targets>; 2],
    #[cfg(feature = "validation")]
    timer: Option<crate::timing::Timer>,
    terrain: Index,
    last: Option<u64>,
    history: History,
}

impl Lighting {
    pub fn new(_frame: &Frame) -> Result<Self, vk::Result> {
        Ok(Self {
            targets: [None, None],
            #[cfg(feature = "validation")]
            timer: crate::timing::Timer::new(_frame)?,
            terrain: Index::start()?,
            last: None,
            history: History::default(),
        })
    }

    pub fn draw(
        &mut self,
        frame: &Frame,
        world: &World,
        rays: &mut Pass,
        resolve: &mut Pass,
        quality: Quality,
    ) -> Result<(), vk::Result> {
        if self.last == Some(frame.submission) {
            return Ok(());
        }
        self.last = Some(frame.submission);
        let Some(snapshot) = self.terrain.prepare(frame)? else {
            return Ok(());
        };
        let targets = Targets::get(
            &mut self.targets[(frame.submission & 1) as usize],
            frame,
            quality.scale,
        )?;
        let view = View {
            scene: snapshot.created,
            eye: world.eye,
            clip_to_world: world.clip_to_world,
            extent: [frame.extent.width, frame.extent.height],
            quality,
        };
        let history = self
            .history
            .flags(frame.submission, view, targets.can_accumulate);
        let params = constants(world, snapshot.origin, quality, history);
        // Submission N-2 has retired. Make its per-pixel visibility words
        // available to this slot before reading or replacing any of them.
        let ready = vk::MemoryBarrier::default()
            .src_access_mask(Access::MEMORY_WRITE | Access::HOST_WRITE)
            .dst_access_mask(Access::SHADER_READ | Access::SHADER_WRITE);
        gpu::transition(
            frame,
            Stage::ALL_COMMANDS | Stage::HOST,
            Stage::COMPUTE_SHADER,
            &[ready],
            &[
                targets.lit.writable(false),
                targets.final_image.writable(false),
            ],
        );
        #[cfg(feature = "validation")]
        if let Some(timer) = &mut self.timer {
            timer.start(frame, quality)?;
        }
        rays.dispatch(
            frame,
            targets.lit.size,
            [
                Input::Storage(targets.lit.view),
                Input::Scene(snapshot.tlas()),
                Input::Read(world.color_view),
                Input::Read(world.depth_view),
                Input::Table(snapshot.materials()),
                Input::Table(snapshot.lights()),
                Input::Table(
                    vk::DescriptorBufferInfo::default()
                        .buffer(targets.visibility.handle)
                        .range(vk::WHOLE_SIZE),
                ),
            ],
            &params,
        );
        gpu::transition(
            frame,
            Stage::COMPUTE_SHADER,
            Stage::COMPUTE_SHADER,
            &[],
            &[gpu::barrier(
                targets.lit.handle,
                Layout::GENERAL,
                Layout::GENERAL,
                Access::SHADER_WRITE,
                Access::SHADER_READ,
            )],
        );
        resolve.dispatch(
            frame,
            frame.extent,
            [
                Input::Read(targets.lit.view),
                Input::Storage(targets.final_image.view),
                Input::Read(world.color_view),
                Input::Read(world.depth_view),
            ],
            &params,
        );
        let offsets = [
            vk::Offset3D::default(),
            vk::Offset3D {
                x: frame.extent.width as i32,
                y: frame.extent.height as i32,
                z: 1,
            },
        ];
        let copy = vk::ImageBlit::default()
            .src_subresource(gpu::LAYER)
            .dst_subresource(gpu::LAYER)
            .src_offsets(offsets)
            .dst_offsets(offsets);
        gpu::composite(frame, &targets.final_image, true, copy);
        #[cfg(feature = "validation")]
        if let Some(timer) = &self.timer {
            timer.end(frame);
        }
        Ok(())
    }
}

fn constants(world: &World, origin: [i32; 3], quality: Quality, history: u32) -> [u8; 128] {
    let mut words = [0u32; 32];
    words[..16].copy_from_slice(&world.clip_to_world.map(f32::to_bits));
    for i in 0..3 {
        words[16 + i] = ((world.eye[i] - f64::from(origin[i])) as f32).to_bits();
    }
    words[19] = world.seconds.to_bits();
    let (sine, cosine) = world.sun_angle.sin_cos();
    let strength = if world.has_sun {
        ((cosine + 0.03) * 6.0).clamp(0., 1.) * world.rain_brightness
    } else {
        0.
    };
    words[20..24].copy_from_slice(&[-sine, cosine, 0., strength].map(f32::to_bits));
    words[24..28].copy_from_slice(&[
        quality.rays,
        quality.bounces,
        quality.flags | history,
        quality.scale,
    ]);
    words[28..].copy_from_slice(
        &[
            origin[0].rem_euclid(128) as f32,
            origin[2].rem_euclid(128) as f32,
            24.,
            32.,
        ]
        .map(f32::to_bits),
    );
    let mut bytes = [0u8; 128];
    for (dst, word) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(words) {
        *dst = word.to_ne_bytes();
    }
    bytes
}
