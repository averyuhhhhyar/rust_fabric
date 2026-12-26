use ash::{vk, vk::Handle};

/// Live RenderPearl scene attachments, captured before the hand and HUD.
/// Image views and dimensions can change on resize. Sample in GENERAL, leave
/// both images in GENERAL, and never destroy these handles.
pub struct World {
    pub color_view: vk::ImageView,
    pub depth: vk::Image,
    pub depth_view: vk::ImageView,
    pub depth_format: vk::Format,
    /// Absolute double-precision camera coordinates, including interpolation.
    pub eye: [f64; 3],
    /// Column-major inverse projection *and* view rotation. Multiply it by
    /// (NDC x, NDC y, reverse depth, 1) and divide xyz by w to obtain a
    /// position relative to the camera. Includes hurt and walking bob.
    pub clip_to_world: [f32; 16],
    /// Radians from the overhead position, matching Minecraft's sky renderer.
    pub sun_angle: f32,
    pub has_sun: bool,
    pub rain_brightness: f32,
    /// Seconds modulo 4096, interpolated with the frame's partial tick.
    pub seconds: f32,
}

#[repr(C)]
struct ScenePacket {
    color_view: u64,
    depth: u64,
    depth_view: u64,
    eye: [f64; 3],
    clip_to_world: [f32; 16],
    sun_angle: f32,
    rain_brightness: f32,
    seconds: f32,
    depth_format: i32,
    has_sun: i32,
    reserved: i32,
}

const _: () = {
    assert!(size_of::<ScenePacket>() == 136);
    assert!(std::mem::offset_of!(ScenePacket, clip_to_world) == 48);
    assert!(std::mem::offset_of!(ScenePacket, sun_angle) == 112);
    assert!(std::mem::offset_of!(ScenePacket, has_sun) == 128);
};

impl World {
    pub(crate) unsafe fn read(address: u64) -> Option<Self> {
        let ptr = std::ptr::with_exposed_provenance::<ScenePacket>(address as usize);
        if ptr.is_null() || !ptr.is_aligned() {
            return None;
        }
        // SAFETY: the adapter owns an aligned 136-byte packet, initialized
        // for this invocation. Copy the fields before the downcall returns.
        let raw = unsafe { &*ptr };
        if [raw.color_view, raw.depth, raw.depth_view].contains(&0) || raw.depth_format <= 0 {
            return None;
        }
        Some(Self {
            color_view: vk::ImageView::from_raw(raw.color_view),
            depth: vk::Image::from_raw(raw.depth),
            depth_view: vk::ImageView::from_raw(raw.depth_view),
            depth_format: vk::Format::from_raw(raw.depth_format),
            eye: raw.eye,
            clip_to_world: raw.clip_to_world,
            sun_angle: raw.sun_angle,
            has_sun: raw.has_sun != 0,
            rain_brightness: raw.rain_brightness,
            seconds: raw.seconds,
        })
    }
}
