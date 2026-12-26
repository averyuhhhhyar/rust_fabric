enable wgpu_ray_query;

// One immutable TLAS contains the floor and two instances of a sphere mesh.
// All intersections, including visibility rays, go through Vulkan ray queries.
@group(0) @binding(0) var output_image: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(1) var scene: acceleration_structure;

struct Quality {
    rays: u32,
    bounces: u32,
}
var<immediate> quality: Quality;

struct Surface {
    normal: vec3f,
    albedo: vec3f,
    gloss: f32,
}

fn surface(id: u32, p: vec3f) -> Surface {
    switch id {
        case 1u: {
            return Surface(normalize(p - vec3f(-0.80, 0.83, 0.0)), vec3f(0.97, 0.19, 0.055), 0.24);
        }
        case 2u: {
            return Surface(normalize(p - vec3f(0.85, 0.65, 0.23)), vec3f(0.02, 0.53, 0.76), 0.59);
        }
        default: {
            let light = ((i32(floor(p.x)) + i32(floor(p.z))) & 1) == 0;
            let color = select(vec3f(0.085, 0.12, 0.2), vec3f(0.6, 0.68, 0.77), light);
            return Surface(vec3f(0, 1, 0), color, 0.11);
        }
    }
}

// Return distance and material only. Keep the full RayIntersection internal
// to the query so no transform matrices cross the function boundary.
fn trace(eye: vec3f, ray: vec3f, flags: u32) -> vec2f {
    var query: ray_query;
    let desc = RayDesc(flags, 0xffu, 0.001, 100.0, eye, ray);
    rayQueryInitialize(&query, scene, desc);
    // Opaque triangles are committed automatically.
    while rayQueryProceed(&query) {}
    let hit = rayQueryGetCommittedIntersection(&query);
    if hit.kind == RAY_QUERY_INTERSECTION_NONE {
        return vec2f(-1.0);
    }
    return vec2f(hit.t, f32(hit.instance_custom_data));
}

fn shade(uv: vec2f) -> vec3f {
    var eye = vec3f(0.0, 1.28, 3.85);
    var ray = normalize(vec3f(uv.x, uv.y - 0.25, -1.76));
    let sun = normalize(vec3f(-0.68, 0.91, 0.43));
    var result = vec3f(0);
    var weight = 1.0;
    for (var bounce = 0u; bounce <= quality.bounces; bounce++) {
        let hit = trace(eye, ray, RAY_FLAG_NONE);
        if hit.x < 0.0 {
            let sky = mix(vec3f(0.96, 0.84, 0.7), vec3f(0.19, 0.48, 0.93), clamp(ray.y * 2.3, 0.0, 1.0));
            result += weight * sky;
            break;
        }
        let p = eye + ray * hit.x;
        let material = surface(u32(hit.y), p);
        eye = p + material.normal * 0.002;
        let shadow = trace(eye, sun, RAY_FLAG_TERMINATE_ON_FIRST_HIT);
        let visible = shadow.x < 0.0;
        let diffuse = select(0.0, max(0.0, dot(material.normal, sun)), visible);
        ray = reflect(ray, material.normal);
        let sparkle = select(0.0, pow(max(dot(sun, ray), 0.0), 80.0), visible);
        let color = material.albedo * (0.16 + 0.96 * diffuse) + vec3f(sparkle * 0.89);
        result += weight * (1.0 - material.gloss) * color;
        weight *= material.gloss;
    }
    return result;
}

// Symmetric stratified samples. The four-ray setting uses a rotated grid.
fn sample_offset(i: u32, count: u32) -> vec2f {
    if count == 4u {
        let column = (i % 2u) * 2u + 1u - i / 2u;
        return (vec2f(f32(column), f32(i)) + vec2f(0.5)) * 0.25;
    }
    let step = select(3u, 7u, count == 16u);
    let row = (i * step + count / 4u) % count;
    return (vec2f(f32(i), f32(row)) + vec2f(0.5)) / f32(count);
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(output_image));
    var color = vec3f(0);
    for (var i = 0u; i < quality.rays; i++) {
        let xy = vec2f(id.xy) + sample_offset(i, quality.rays);
        let uv = (xy * 2.0 - size) * vec2f(1.0, -1.0) / size.y;
        color += shade(uv);
    }
    textureStore(output_image, id.xy, vec4f(sqrt(color / f32(quality.rays)), 1.0));
}
