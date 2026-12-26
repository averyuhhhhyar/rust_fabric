// All resources are borrowed for the current submission. RenderPearl's
// offscreen origin is bottom left. It flips Y when it presents the image.
struct Parameters {
    clip_to_world: mat4x4f,
    eye: vec4f,     // Region-relative camera position, seconds.
    sun: vec4f,     // Direction to the sun, clear-sky visibility.
    options: vec4u, // Samples, bounces, feature flags, resolution divisor.
    phase: vec4f,   // Absolute wave phase, far fade start and end.
}
var<immediate> view: Parameters;

@group(0) @binding(2) var raster: texture_2d<f32>;
@group(0) @binding(3) var depth: texture_depth_2d;

fn enabled(bit: u32) -> bool {
    return (view.options.z & bit) != 0u;
}

fn screen_color(pixel: vec2i) -> vec3f {
    return textureLoad(raster, pixel, 0).rgb;
}

fn relative_position(pixel: vec2i, z: f32) -> vec3f {
    let ndc = (vec2f(pixel) + vec2f(0.5)) * 2.0 / vec2f(textureDimensions(depth)) - vec2f(1.0);
    let p = view.clip_to_world * vec4f(ndc, z, 1.0);
    return p.xyz / max(1e-7, p.w);
}
