// Trace at a selectable resolution. Preserve native-resolution texture detail
// by storing a light multiplier or (negative alpha) a refracted radiance.
fn shafts(ray: vec3f, limit: f32, jitter: f32) -> vec3f {
    if !enabled(SHAFTS) || view.sun.w < 0.01 { return vec3f(0); }
    let angle = max(dot(ray, view.sun.xyz), 0.0);
    let scatter = (0.012 + pow(angle, 5.0) * 0.14) * view.sun.w;
    let distance = min(limit, 22.0);
    let count = min(view.options.x, select(1u, 4u, angle > 0.54));
    var visible = vec3f(0);
    for (var i = 0u; i < count; i++) {
        let t = distance * (f32(i) + jitter) / f32(count);
        visible += direct(view.eye.xyz + t * ray, view.sun.xyz);
    }
    return sun_color() * (scatter * distance * visible / (22.0 * f32(count)));
}

fn illuminate(pixel: vec2i, z: f32, jitter: f32, prior: u32, next: ptr<function, u32>) -> vec4f {
    let delta = relative_position(pixel, z);
    let distance = length(delta);
    let ray = delta / max(distance, EPS);
    let hit = trace(view.eye.xyz, ray, view.phase.w + 1.0);
    let t = bitcast<f32>(hit.x);
    let point = view.eye.xyz + ray * t;
    let layer = kind(hit.y);
    let air = shafts(ray, min(t, distance), jitter);
    let base = vec3f(1.0) + air;
    let fade = 1.0 - smoothstep(view.phase.z, view.phase.w, t);
    let key = max(z, 0.0001);
    if layer == AIR || t > distance + 0.11 || fade < 0.001 {
        return vec4f(base, key);
    }

    // A negative key replaces full-resolution raster detail with traced color.
    if view.options.y != 0u && (interior(hit.y) != AIR || exterior(hit.y) != AIR) {
        let original = screen_color(pixel);
        let traced = dielectric(point, ray, hit.y, original);
        let blend = select(0.79, 0.70, layer == LIQUID);
        return vec4f(mix(original, traced + air, blend * fade), -key);
    }

    // Avoid projecting terrain shadows onto nearer mobs, particles and
    // non-cube meshes. A mismatch leaves the underlying scene intact.
    if layer != 1u || abs(distance - t) > 0.065 + 0.004 * t {
        return vec4f(base, key);
    }
    let n = normal(hit.y);
    let p = point + 0.004 * n;
    var multiplier = vec3f(occlusion(p, n, jitter, prior, next));
    if enabled(SUN) && view.sun.w > 0.001 && dot(n, view.sun.xyz) > 0.0 {
        let light = hemisphere(view.sun.xyz, jitter * TAU, 0.0001 * fract(17.33 * jitter));
        let visibility = direct(p, light);
        let exposure = 0.13 + 0.25 * max(0.0, dot(n, light));
        let daylight = vec3f(0.695, 0.715, 0.735) + exposure * sun_color() * visibility;
        multiplier *= mix(vec3f(1.0), daylight, view.sun.w);
    }
    multiplier += local_lighting(p, n, false);
    return vec4f(mix(vec3f(1), multiplier, fade) + air, key);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= textureDimensions(lighting)) { return; }
    let dims = textureDimensions(depth);
    let pixel = vec2i(min(id.xy * view.options.w + vec2u(view.options.w / 2u), dims - vec2u(1)));
    let z = textureLoad(depth, pixel, 0);
    let key = pack2x16float(vec2f(0.0, z));
    let index = id.y * textureDimensions(lighting).x + id.x;
    var prior = 0u;
    if enabled(REUSE_AO) {
        let old = ao_history[index];
        if (old & 0xffff0000u) == key { prior = old; }
    }
    // A nearer entity, sky, glass or water leaves next at zero, so newly
    // exposed terrain always starts with a fresh hardware visibility query.
    var next = 0u;
    let result = illuminate(pixel, z, noise(id.xy), prior, &next);
    if enabled(STORE_AO) { ao_history[index] = select(0u, key | next, next != 0u); }
    textureStore(lighting, vec2i(id.xy), result);
}
