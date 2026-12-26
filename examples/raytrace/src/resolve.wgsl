@group(0) @binding(0) var lit: texture_2d<f32>;
@group(0) @binding(1) var output_image: texture_storage_2d<rgba8unorm, write>;

// Joint bilateral upsampling. Reject a neighbor across a depth discontinuity
// and never average a light multiplier with a refracted color.
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    if any(id.xy >= textureDimensions(output_image)) { return; }
    let pixel = vec2i(id.xy);
    let original = textureLoad(raster, pixel, 0);
    let z = max(textureLoad(depth, pixel, 0), 0.0001);
    let coarse = vec2i(id.xy / view.options.w);
    let center = textureLoad(lit, coarse, 0);
    let limit = vec2i(textureDimensions(lit)) - vec2i(1);
    let uv = (vec2f(id.xy) - vec2f(f32(view.options.w / 2u))) / f32(view.options.w);
    var sum = vec3f(0);
    var total = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = clamp(coarse + vec2i(x, y), vec2i(0), limit);
            let s = textureLoad(lit, c, 0);
            if s.w * center.w <= 0.0 { continue; }
            let d = uv - vec2f(c);
            let dz = abs(abs(s.w) - z) / z;
            let weight = exp2(-dot(d,d) * select(0.95, 2.8, s.w < 0.0) - dz * 58.0);
            sum += s.rgb * weight;
            total += weight;
        }
    }
    let light = sum / max(0.0001, total);
    // Reveal highlight detail on snow and quartz. Leave unlit pixels and
    // shadow texture unchanged. Compress only the extra light above raster.
    let extra = max(light - vec3f(1), vec3f(0));
    let room = max(vec3f(0.002), vec3f(1) - original.rgb);
    let diffuse = original.rgb * min(light, vec3f(1))
        + room * (vec3f(1) - exp(-original.rgb * extra / room));
    let color = select(diffuse, light, center.w < 0.0);
    textureStore(output_image, pixel, vec4f(mix(original.rgb, color, smoothstep(0.005, 0.18, total)), original.a));
}
