@group(0) @binding(0) var lighting: texture_storage_2d<rgba16float, write>;
@group(0) @binding(1) var terrain: acceleration_structure;
@group(0) @binding(4) var<storage, read> surfaces: array<u32>;
@group(0) @binding(5) var<storage, read> lamps: array<vec4u>;
@group(0) @binding(6) var<storage, read_write> ao_history: array<u32>;

const SUN = 1u;
const OCCLUSION = 2u;
const GLASS = 4u;
const WATER = 8u;
const SHAFTS = 16u;
const LOCAL_LIGHTS = 128u;
const STORE_AO = 256u;
const REUSE_AO = 512u;
const AIR = 0u;
const WINDOW = 2u;
const LAMP = 3u;
const LIQUID = 4u;
const DIM_LAMP = 5u;
const EPS = 0.002;
const TAU = 6.28318530718;

// Primary and optical rays exclude cutouts. The game owns their visible
// textures. Each pair of hardware triangles shares a surface record.
fn trace(p: vec3f, d: vec3f, limit: f32) -> vec2u {
    var q: ray_query;
    rayQueryInitialize(&q, terrain, RayDesc(RAY_FLAG_NONE, 1u, EPS, limit, p, d));
    while rayQueryProceed(&q) {}
    let hit = rayQueryGetCommittedIntersection(&q);
    if hit.kind == RAY_QUERY_INTERSECTION_NONE {
        return vec2u(bitcast<u32>(limit), 0u);
    }
    let index = hit.instance_custom_data + hit.primitive_index / 2u;
    return vec2u(bitcast<u32>(hit.t), surfaces[index]);
}

// One quad spans a rectangular run of identical leaf boundaries. Test
// the entering face and repeat its coverage once per world block.
fn leaf_covers(material: u32, p: vec3f, d: vec3f) -> bool {
    let axis = (material >> 29u) & 3u;
    let side = select(0u, 1u, d[axis] < 0.0);
    let id = (material >> (side * 12u)) & 0xfffu;
    if id == 0u { return false; }
    let texel = min(vec3u(fract(p) * 16.0), vec3u(15));
    let column = texel[(axis + 1u) % 3u];
    let row = texel[(axis + 2u) % 3u];
    let index = (id - 1u) * 48u + (axis * 2u + side) * 8u + row / 2u;
    return (surfaces[index] & (1u << (column + (row & 1u) * 16u))) != 0u;
}

fn trace_light(p: vec3f, d: vec3f, limit: f32, first_blocker: bool) -> vec2u {
    var q: ray_query;
    let flags = select(RAY_FLAG_NONE, RAY_FLAG_TERMINATE_ON_FIRST_HIT, first_blocker);
    rayQueryInitialize(&q, terrain, RayDesc(flags, 3u, EPS, limit, p, d));
    // Only leaf instances have non-opaque triangles. Other geometry
    // commits in hardware and keeps the normal glass and water logic.
    while rayQueryProceed(&q) {
        let leaf = rayQueryGetCandidateIntersection(&q);
        let face = surfaces[leaf.instance_custom_data + leaf.primitive_index / 2u];
        if leaf_covers(face, p + leaf.t * d, d) {
            rayQueryConfirmIntersection(&q);
        }
    }
    let hit = rayQueryGetCommittedIntersection(&q);
    if hit.kind == RAY_QUERY_INTERSECTION_NONE {
        return vec2u(bitcast<u32>(limit), 0u);
    }
    return vec2u(bitcast<u32>(hit.t), surfaces[hit.instance_custom_data + hit.primitive_index / 2u]);
}

fn occluded(p: vec3f, d: vec3f, limit: f32) -> bool {
    var q: ray_query;
    let flags = RAY_FLAG_TERMINATE_ON_FIRST_HIT;
    rayQueryInitialize(&q, terrain, RayDesc(flags, 1u, EPS, limit, p, d));
    while rayQueryProceed(&q) {}
    return rayQueryGetCommittedIntersection(&q).kind != RAY_QUERY_INTERSECTION_NONE;
}

fn kind(material: u32) -> u32 {
    return (material >> 24u) & 15u;
}

// See terrain/geometry.rs. Tags 5..12 encode three low emission bits.
// Bit 31 is the high bit on those lamps and marks water only on glass.
fn lamp_power(material: u32) -> f32 {
    let k = kind(material);
    if k == LAMP { return 1.0; }
    if k < DIM_LAMP || k > 12u { return 0.0; }
    return f32(((material >> 31u) << 3u) | (k - DIM_LAMP)) / 15.0;
}

fn tint(material: u32) -> vec3f {
    let channels = (vec3u(material) >> vec3u(16u, 8u, 0u)) & vec3u(255u);
    return vec3f(channels) / 255.0;
}

fn normal(material: u32) -> vec3f {
    let face = (material >> 28u) & 7u;
    let sign = select(-1.0, 1.0, (face & 1u) != 0u);
    return select(vec3f(0), vec3f(sign), vec3u(face / 2u) == vec3u(0u, 1u, 2u));
}

// Bit 31 marks a glass surface in contact with water. One oriented face
// represents both directions of travel, even exactly at a section seam.
fn exterior(material: u32) -> u32 {
    let wet_glass = kind(material) == WINDOW && (material & 0x80000000u) != 0u;
    return select(AIR, LIQUID, wet_glass && enabled(WATER));
}

fn interior(material: u32) -> u32 {
    let k = kind(material);
    return select(AIR, k, (k == WINDOW && enabled(GLASS)) || (k == LIQUID && enabled(WATER)));
}

fn noise(pixel: vec2u) -> f32 {
    var h = pixel.x * 0x8da6b343u ^ pixel.y * 0xd8163841u;
    h = (h ^ (h >> 16u)) * 0x7feb352du;
    h = (h ^ (h >> 15u)) * 0x846ca68bu;
    return f32(h >> 8u) / 16777216.0;
}

fn hemisphere(n: vec3f, angle: f32, radius_squared: f32) -> vec3f {
    let t = normalize(cross(n, select(vec3f(0,1,0), vec3f(1,0,0), abs(n.y) > 0.95)));
    let b = cross(t, n);
    return n * sqrt(1.0 - radius_squared) +
        (t * cos(angle) + b * sin(angle)) * sqrt(radius_squared);
}

// An initial pass is the original per-frame estimate. Four subsequent
// visits interleave the radial strata of a single denser cosine sample.
fn blocked_rays(p: vec3f, n: vec3f, rotation: f32, rays: u32, batch: u32) -> u32 {
    var count = 0u;
    let refine = batch < 4u;
    let total = select(rays, rays * 4u, refine);
    for (var i = 0u; i < rays; i++) {
        let lane = (i ^ batch) & 3u;
        let stratum = (lane & 1u) * 2u + (lane >> 1u);
        let index = select(i, i * 4u + stratum, refine);
        let radius = (0.5 + f32(index)) / f32(total);
        let d = hemisphere(n, rotation * TAU + f32(index) * 2.39996323, radius);
        if occluded(p, d, 1.65) { count++; }
    }
    return count;
}

// Each pixel owns one word. The high half stores reverse depth, matching
// the lighting image. Low bits hold completed batches (3), blocked rays
// (7), initial blocked rays (5) and a valid bit (1). No color is retained.
fn occlusion(p: vec3f, n: vec3f, rotation: f32, prior: u32, next: ptr<function, u32>) -> f32 {
    if !enabled(OCCLUSION) { return 1.0; }
    let rays = view.options.x;
    if (prior & 0x8000u) == 0u {
        let first = blocked_rays(p, n, rotation, rays, 4u);
        *next = 0x8000u | (first << 10u);
        return 1.0 - 0.43 * f32(first) / f32(rays);
    }
    let first = (prior >> 10u) & 31u;
    var batch = prior & 7u;
    var count = (prior >> 3u) & 127u;
    if batch < 4u {
        count += blocked_rays(p, n, rotation, rays, batch);
        batch++;
    }
    *next = 0x8000u | (first << 10u) | (count << 3u) | batch;
    let combined = count + (4u - batch) * first;
    return 1.0 - 0.43 * f32(combined) / f32(4u * rays);
}

fn sun_color() -> vec3f {
    return mix(vec3f(1.0, 0.52, 0.23), vec3f(1.0, 0.954, 0.86), smoothstep(0.0, 0.56, view.sun.y));
}

fn sky(ray: vec3f) -> vec3f {
    let horizon = mix(vec3f(0.75, 0.86, 0.99), vec3f(0.11, 0.36, 0.75), sqrt(max(ray.y, 0.0)));
    let disk = pow(max(dot(view.sun.xyz, ray), 0.0), 1200.0);
    return mix(vec3f(0.026, 0.046, 0.10), horizon, view.sun.w)
        + view.sun.w * sun_color() * disk * 4.0;
}
