// Four travelling waves, evaluated in world space so the pattern never
// swims with the camera or jumps at a section boundary.
fn wave_slope(p: vec2f) -> vec2f {
    let xz = p + view.phase.xy;
    let t = view.eye.w;
    let uv = xz * (TAU / 128.0);
    return vec2f(0.052, 0.021) * cos(dot(uv, vec2f(42, 17)) + t * 1.82)
         + vec2f(-0.017, 0.032) * cos(dot(uv, vec2f(-39, 73)) - t * 2.13)
         + vec2f(0.017, -0.006) * cos(dot(uv, vec2f(122, -43)) + t * 2.72)
         + vec2f(0.004, 0.012) * cos(dot(uv, vec2f(67, 195)) - t * 3.42);
}

fn optical_normal(p: vec3f, material: u32) -> vec3f {
    let n = normal(material);
    if kind(material) == LIQUID && n.y > 0.5 {
        let slope = wave_slope(p.xz);
        return normalize(vec3f(-slope.x, 1.0, -slope.y));
    }
    return n;
}

fn ior(medium: u32) -> f32 {
    if medium == WINDOW { return 1.52; }
    if medium == LIQUID { return 1.333; }
    return 1.0;
}

// Average the two polarizations. The transmitted angle matters most near
// the critical angle when looking up through the surface from underwater.
fn fresnel(incident: f32, transmitted: f32, ratio: f32) -> f32 {
    let a = vec2f(ratio * incident, incident);
    let b = vec2f(transmitted, ratio * transmitted);
    let r = (a - b) / max(a + b, vec2f(1e-6));
    return 0.5 * dot(r, r);
}

fn transmission(medium: u32, material: u32, path: f32) -> vec3f {
    if medium == AIR { return vec3f(1); }
    if medium == LIQUID {
        return exp(-vec3f(0.27, 0.124, 0.072) * path);
    }
    let absorption = vec3f(0.015) + (vec3f(1) - tint(material)) * 1.45;
    return exp(-absorption * path);
}

fn inscatter(medium: u32) -> vec3f {
    if medium != LIQUID { return vec3f(0); }
    return vec3f(0.034, 0.24, 0.40) * (0.18 + 0.82 * view.sun.w);
}

// Approximate the area of a narrow bundle of sun rays refracted through
// adjacent points of the wave surface. Limit amplification at a focus.
fn caustic(surface: vec3f, path: f32) -> f32 {
    let gap = 0.09;
    let center = wave_slope(surface.xz);
    let scale = min(path, 4.0) * 0.25 / gap;
    let x = (wave_slope(surface.xz + vec2f(gap, 0.0)) - center) * scale;
    let z = (wave_slope(surface.xz + vec2f(0.0, gap)) - center) * scale;
    let area = abs((1.0 + x.x) * (1.0 + z.y) - x.y * z.x);
    return 1.0 / clamp(area, 0.44, 1.85);
}

// See stained light through windows. Sun visibility ends at an opaque
// blocker. Crossing a liquid also modulates the light by wave curvature.
fn visible_light(p: vec3f, direction: vec3f, reach: f32) -> vec3f {
    var origin = p;
    var light = vec3f(1);
    var remaining = reach;
    for (var i = 0; i < 5; i++) {
        if remaining <= EPS { return light; }
        let h = trace(origin, direction, remaining);
        let k = kind(h.y);
        if k == AIR { return light; }
        if k != WINDOW && k != LIQUID { return vec3f(0); }
        let distance = bitcast<f32>(h.x);
        origin += direction * (distance + EPS);
        remaining -= distance + EPS;
        let n = normal(h.y);
        let incoming = select(exterior(h.y), interior(h.y), dot(n, direction) > 0.0);
        light *= transmission(incoming, h.y, distance);
        if k == LIQUID && incoming == LIQUID && n.y > 0.5 {
            light *= caustic(origin, distance);
        }
    }
    return light;
}

fn direct(p: vec3f, direction: vec3f) -> vec3f {
    return visible_light(p, direction, 36.0);
}

fn local_lighting(p: vec3f, n: vec3f, secondary: bool) -> vec3f {
    if !enabled(LOCAL_LIGHTS) || arrayLength(&lamps) < 4u { return vec3f(0); }
    let bin = clamp(vec3u(max(p, vec3f(0)) / 8.0), vec3u(0), vec3u(9));
    let start = 4u * (bin.x + 10u * (bin.z + 10u * bin.y));
    var color = vec3f(0);
    for (var i = 0u; i < 4u; i++) {
        let light = lamps[start + i];
        if light.w == 0u { break; }
        let delta = bitcast<vec3f>(light.xyz) - p;
        let d2 = dot(delta, delta);
        if dot(n, delta) <= 0.0 || d2 > 144.0 || d2 < 0.0001 { continue; }
        let distance = sqrt(d2);
        let dir = delta / distance;
        let extent = max(max(abs(dir.x), abs(dir.z)), abs(dir.y));
        let radius = select(0.04, 0.505 / extent, (light.w & 0x10000000u) != 0u);
        let power = f32((light.w >> 24u) & 15u) / 15.0;
        let falloff = (1.0 - smoothstep(6.0, 12.0, distance)) / (1.0 + 0.36 * d2);
        let strength = dot(n, dir) * falloff * power;
        if strength < 0.009 { continue; }
        // End just outside the luminous block. Secondary surfaces can
        // terminate at the first blocker instead of tracing further layers.
        let reach = distance - radius;
        var throughput = vec3f(1);
        if secondary {
            if reach > EPS && occluded(p, dir, reach) { continue; }
        } else {
            throughput = visible_light(p, dir, reach);
        }
        color += tint(light.w) * throughput * strength;
    }
    return color * (1.25 - 0.8 * view.sun.w);
}

// Use the visible Minecraft texture when it agrees with the hit point.
// Offscreen hits use the block material, never a clamped screen edge.
fn surface_color(p: vec3f, material: u32) -> vec3f {
    let delta = p - view.eye.xyz;
    let matrix = view.clip_to_world;
    let forward = normalize(matrix[3].xyz);
    let z = dot(forward, delta);
    if z > 0.05 {
        let x = matrix[0].xyz;
        let y = matrix[1].xyz;
        let uv = vec2f(dot(delta, x) / dot(x, x), dot(delta, y) / dot(y, y)) * (0.5 / z) + vec2f(0.5);
        if all(uv >= vec2f(0.0)) && all(uv < vec2f(1.0)) {
            let pixel = vec2i(uv * vec2f(textureDimensions(depth)));
            let actual = relative_position(pixel, textureLoad(depth, pixel, 0));
            if length(actual - delta) < 0.05 + 0.005 * z {
                return screen_color(pixel);
            }
        }
    }
    let n = normal(material);
    let diffuse = max(dot(n, view.sun.xyz), 0.0);
    var ambient = vec3f(0.20 + 0.46 * view.sun.w);
    if enabled(SUN) && diffuse * view.sun.w > 0.0 {
        let incoming = direct(p + n * 0.004, view.sun.xyz);
        ambient += sun_color() * (0.43 * diffuse * view.sun.w) * incoming;
    }
    // The raster sample above already includes Minecraft's lighting. Add
    // self-emission only to offscreen estimates, independently of sunlight.
    let emission = vec3f(0.65 * lamp_power(material));
    return tint(material) * (ambient + local_lighting(p + n * 0.004, n, true) + emission);
}

fn radiance(p: vec3f, ray: vec3f, hit: vec2u) -> vec3f {
    if hit.y == 0u { return sky(ray); }
    return surface_color(p + bitcast<f32>(hit.x) * ray, hit.y);
}

fn dielectric(point: vec3f, incident: vec3f, material: u32, original: vec3f) -> vec3f {
    if view.options.y == 0u { return original; }
    var ray = incident;
    var p = point;
    var face = material;
    var medium = select(exterior(face), interior(face), dot(ray, normal(face)) > 0.0);
    // The first segment may already be underwater, including when looking
    // through the glass wall of a pool from below the waterline.
    var weight = transmission(medium, face, length(point - view.eye.xyz));
    var color = (vec3f(1) - weight) * inscatter(medium);
    for (var i = 0u; i < view.options.y; i++) {
        let geometric = normal(face);
        let entering = dot(ray, geometric) < 0.0;
        let next = select(exterior(face), interior(face), entering);
        if medium != next {
            let outward = select(-geometric, geometric, entering);
            let wave = optical_normal(p, face);
            var n = select(-wave, wave, entering);
            let ratio = ior(medium) / ior(next);
            var transmitted = refract(ray, n, ratio);
            var reflected = reflect(ray, n);
            // The wave is a shading normal. At a grazing angle keep both
            // rays on the correct side of the actual triangle.
            if dot(reflected, outward) <= 0.0 || dot(transmitted, outward) > 0.0 {
                n = outward;
                reflected = reflect(ray, n);
                transmitted = refract(ray, n, ratio);
            }
            if dot(transmitted, transmitted) < 0.00001 {
                // Total internal reflection. Remain inside the current medium.
                ray = reflected;
            } else {
                let f = fresnel(dot(-ray, n), dot(-transmitted, n), ratio);
                let r = trace(p, reflected, 42.0);
                var bounce = radiance(p, reflected, r);
                // The reflected ray stays in the incident medium. Its path
                // back through the water or glass also absorbs light.
                if medium != AIR {
                    let attenuation = transmission(medium, face, bitcast<f32>(r.x));
                    bounce = mix(inscatter(medium), bounce, attenuation);
                }
                color += weight * f * bounce;
                weight *= 1.0 - f;
                ray = transmitted;
                medium = next;
            }
        }
        let hit = trace(p, ray, 42.0);
        let path = bitcast<f32>(hit.x);
        if medium != AIR {
            let absorb = transmission(medium, face, path);
            color += weight * (vec3f(1) - absorb) * inscatter(medium);
            weight *= absorb;
        }
        let k = kind(hit.y);
        if k != WINDOW && k != LIQUID {
            return color + weight * radiance(p, ray, hit);
        }
        p += path * ray;
        face = hit.y;
    }
    return color + weight * original;
}
