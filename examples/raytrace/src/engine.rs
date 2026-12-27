//! Per-device lifetime. No queue or command buffer ever crosses to the
//! compiler worker. It receives the device dispatch table for creation only.
use crate::{
    gpu,
    pipeline::Pass,
    render::{Demo, Lighting},
    settings::Quality,
};
use fabric::client::ui::{Progress, Renderer, Startup};
use fabric::client::vulkan::{
    Frame, World,
    ash::{self, vk},
};
use std::{
    sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use vk::DescriptorType as Type;

const READY: i32 = 4;
const UNAVAILABLE: i32 = -1;
const COMPILE_FAILED: i32 = -2;
const DRAW_FAILED: i32 = -3;
static REQUESTED: AtomicBool = AtomicBool::new(false);
static STATUS: AtomicI32 = AtomicI32::new(0);
static MILLIS: AtomicU64 = AtomicU64::new(0);

// Validation builds count actual transitions before testing any Rust guards.
#[cfg(feature = "validation")]
static CALLS: AtomicU64 = AtomicU64::new(0);

#[cfg(feature = "validation")]
#[fabric::java_export(
    class = "dev.rustfabric.raytrace.Native",
    name = "renderCalls",
    abi = "panama"
)]
fn render_calls() -> i64 {
    CALLS.load(Ordering::Relaxed) as i64
}

pub fn install() {
    Startup {
        title: "Vulkan ray tracing",
        waiting: "Checking device",
        stages: &[
            "Compiling world lighting",
            "Compiling upsampling",
            "Compiling the demo scene",
        ],
        finished: "Shaders compiled",
        unavailable: "Ray tracing unavailable",
        errors: &[
            "This device could not enable Vulkan ray queries.",
            "The GPU could not compile the shaders.",
            "The renderer could not finish the frame.",
            "Select Vulkan in Video Settings and restart.",
        ],
        continue_hint: "Continue to play without ray tracing.",
    }
    .install(progress);
}

fn status() -> i32 {
    STATUS.load(Ordering::Acquire)
}

fn progress(renderer: Renderer) -> Progress {
    if renderer != Renderer::Vulkan {
        return Progress::Failed(3);
    }
    REQUESTED.store(true, Ordering::Release);
    let stage = status();
    let elapsed = Duration::from_millis(MILLIS.load(Ordering::Acquire));
    match stage {
        READY => Progress::Ready(elapsed),
        1..=3 => Progress::Working((stage - 1) as usize, elapsed),
        UNAVAILABLE => Progress::Failed(0),
        COMPILE_FAILED => Progress::Failed(1),
        DRAW_FAILED => Progress::Failed(2),
        _ => Progress::Waiting,
    }
}

struct Programs {
    light: Pass,
    resolve: Pass,
    preview: Pass,
}

impl Programs {
    fn compile(device: &ash::Device) -> Result<Self, vk::Result> {
        const WRITE: Type = Type::STORAGE_IMAGE;
        const READ: Type = Type::SAMPLED_IMAGE;
        const TLAS: Type = Type::ACCELERATION_STRUCTURE_KHR;
        let start = Instant::now();
        STATUS.store(1, Ordering::Release);
        let light = Pass::compile(
            device,
            include_bytes!(concat!(env!("OUT_DIR"), "/world.spv")),
            &[
                WRITE,
                TLAS,
                READ,
                READ,
                Type::STORAGE_BUFFER,
                Type::STORAGE_BUFFER,
                Type::STORAGE_BUFFER,
            ],
            128,
        )?;
        MILLIS.store(start.elapsed().as_millis() as u64, Ordering::Release);
        STATUS.store(2, Ordering::Release);
        let resolve = Pass::compile(
            device,
            include_bytes!(concat!(env!("OUT_DIR"), "/resolve.spv")),
            &[READ, WRITE, READ, READ],
            128,
        )?;
        MILLIS.store(start.elapsed().as_millis() as u64, Ordering::Release);
        STATUS.store(3, Ordering::Release);
        let preview = Pass::compile(
            device,
            include_bytes!(concat!(env!("OUT_DIR"), "/scene.spv")),
            &[WRITE, TLAS],
            8,
        )?;
        let elapsed = start.elapsed().as_millis().max(1) as u64;
        MILLIS.store(elapsed, Ordering::Release);
        println!("RUST_RAYTRACE_PIPELINES count=3 ms={elapsed}");
        Ok(Self {
            light,
            resolve,
            preview,
        })
    }
}

type Job = JoinHandle<Result<Programs, vk::Result>>;

pub struct Engine {
    worker: Option<Job>,
    programs: Option<Programs>,
    lighting: Option<Lighting>,
    demo: Option<Demo>,
    failed: bool,
}

impl Drop for Engine {
    fn drop(&mut self) {
        // The borrowed VkDevice must outlive all pipeline creation, including
        // a user closing the game during startup.
        if let Some(worker) = self.worker.take() {
            drop(worker.join());
        }
        // The next startup screen can poll before the new device's first
        // frame. Join first so no old compiler can publish another stage.
        REQUESTED.store(false, Ordering::Release);
        MILLIS.store(0, Ordering::Release);
        STATUS.store(0, Ordering::Release);
        #[cfg(feature = "validation")]
        if self.programs.is_some() {
            // Verify the device cache after the same ordered destruction
            // the regular build performs on return from this method.
            drop(self.programs.take());
            drop(self.lighting.take());
            drop(self.demo.take());
            crate::validation::report_memory();
            println!("RUST_RAYTRACE_RELEASED");
        }
    }
}

impl Engine {
    fn new(frame: &Frame) -> Self {
        let supported = gpu::supported(frame);
        MILLIS.store(0, Ordering::Release);
        STATUS.store(if supported { 0 } else { UNAVAILABLE }, Ordering::Release);
        if !supported {
            eprintln!(
                "Raytrace disabled. Vulkan hardware ray queries and acceleration structures are required."
            );
        }
        Self {
            worker: None,
            programs: None,
            lighting: None,
            demo: None,
            failed: !supported,
        }
    }

    fn prepare(&mut self, frame: &Frame) -> Result<(), vk::Result> {
        if self.programs.is_some() || !REQUESTED.load(Ordering::Acquire) {
            return Ok(());
        }
        if self.worker.is_none() {
            let device = frame.device.clone();
            self.worker = Some(
                thread::Builder::new()
                    .name("raytrace-pipelines".into())
                    .spawn(move || Programs::compile(&device))
                    .map_err(|_| vk::Result::ERROR_INITIALIZATION_FAILED)?,
            );
        }
        if self.worker.as_ref().is_some_and(JoinHandle::is_finished) {
            let worker = self.worker.take().expect("completed");
            self.programs = Some(
                worker
                    .join()
                    .map_err(|_| vk::Result::ERROR_INITIALIZATION_FAILED)??,
            );
            STATUS.store(READY, Ordering::Release);
        }
        Ok(())
    }

    fn with(frame: &Frame, action: impl FnOnce(&mut Self) -> Result<(), vk::Result>) {
        let result: Result<(), std::convert::Infallible> = frame.with_resource(
            || Ok(Self::new(frame)),
            |engine| {
                if !engine.failed
                    && let Err(error) = action(engine)
                {
                    eprintln!("Disabling ray tracing after Vulkan error {error:?}");
                    engine.failed = true;
                    if engine.programs.is_some() {
                        frame.request_startup();
                    }
                    STATUS.store(
                        if engine.programs.is_some() {
                            DRAW_FAILED
                        } else {
                            COMPILE_FAILED
                        },
                        Ordering::Release,
                    );
                }
                Ok(())
            },
        );
        let Ok(()) = result;
    }

    pub fn startup(frame: &Frame) -> bool {
        Self::with(frame, |engine| engine.prepare(frame));
        matches!(status(), READY | ..=-1)
    }

    pub fn world(frame: &Frame, world: &World) {
        #[cfg(feature = "validation")]
        CALLS.fetch_add(1 << 32, Ordering::Relaxed);
        let quality = Quality::read();
        if !quality.world_lighting() || status() != READY {
            return;
        }
        Self::with(frame, |engine| {
            let Some(programs) = engine.programs.as_mut() else {
                return Ok(());
            };
            if engine.lighting.is_none() {
                engine.lighting = Some(Lighting::new(frame)?);
            }
            engine.lighting.as_mut().expect("initialized").draw(
                frame,
                world,
                &mut programs.light,
                &mut programs.resolve,
                quality,
            )
        });
    }

    pub fn preview(frame: &Frame) {
        #[cfg(feature = "validation")]
        CALLS.fetch_add(1, Ordering::Relaxed);
        let quality = Quality::read();
        if !quality.show_demo() || status() != READY {
            return;
        }
        Self::with(frame, |engine| {
            let Some(programs) = engine.programs.as_mut() else {
                return Ok(());
            };
            if engine.demo.is_none() {
                engine.demo = Some(Demo::new(frame)?);
            }
            engine
                .demo
                .as_mut()
                .expect("initialized")
                .draw(frame, &mut programs.preview, quality)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encoder_shutdown_clears_progress_before_the_next_device_poll() {
        for stage in [READY, UNAVAILABLE, COMPILE_FAILED, DRAW_FAILED, 2] {
            REQUESTED.store(true, Ordering::Release);
            MILLIS.store(42, Ordering::Release);
            STATUS.store(stage, Ordering::Release);
            let worker = (stage == 2).then(|| {
                thread::spawn(|| {
                    MILLIS.store(83, Ordering::Release);
                    STATUS.store(3, Ordering::Release);
                    Err(vk::Result::ERROR_INITIALIZATION_FAILED)
                })
            });
            drop(Engine {
                worker,
                programs: None,
                lighting: None,
                demo: None,
                failed: stage < 0,
            });
            assert!(!REQUESTED.load(Ordering::Acquire));
            assert_eq!(MILLIS.load(Ordering::Acquire), 0);
            assert_eq!(progress(Renderer::Vulkan), Progress::Waiting);
            assert!(REQUESTED.load(Ordering::Acquire));
        }
        REQUESTED.store(false, Ordering::Release);
    }
}
