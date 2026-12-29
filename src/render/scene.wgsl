// The headphones in a small studio: soft boxes fixed to the camera, a glossy-to-matte
// reflection model, and the product's markings drawn as distance fields on its surfaces.

struct Scene {
    view_projection: mat4x4<f32>,
    // Right cup, left cup, right cushion, left cushion, headband.
    parts: array<mat4x4<f32>, 5>,
    eye: vec4<f32>,
    right: vec4<f32>,
    up: vec4<f32>,
    forward: vec4<f32>,
    // Region, side, amount; w: presence.
    highlight: vec4<f32>,
    // Region, amount; z: finish (0 black, 1 silver); w: dark appearance.
    press: vec4<f32>,
    // Mode, time, strength, level.
    waves: vec4<f32>,
    // Cup coordinates and age (0 to 1, negative when there's none).
    ripple: vec4<f32>,
    accent: vec4<f32>,
}
@group(0) @binding(0) var<uniform> scene: Scene;

const PLATE: u32 = 1u;
const YOKE: u32 = 2u;
const CUSHION: u32 = 3u;
const LIP: u32 = 4u;
const FABRIC: u32 = 5u;
const DRIVER: u32 = 6u;
const POWER_BUTTON: u32 = 7u;
const NOISE_BUTTON: u32 = 8u;
const JACK_RING: u32 = 9u;
const JACK: u32 = 10u;
const USB_PORT: u32 = 11u;
const USB_RING: u32 = 12u;
const CROWN: u32 = 13u;
const PAD: u32 = 14u;
const ARM: u32 = 15u;
const SPRING: u32 = 16u;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) local: vec3<f32>,
    @location(3) occlusion: f32,
    @location(4) @interpolate(flat) region: u32,
    @location(5) @interpolate(flat) side: f32,
}

@vertex
fn vs(
    @location(0) position: vec3<f32>,
    @location(1) normal: vec4<f32>,
    @location(2) region: u32,
    @builtin(instance_index) part: u32,
) -> Varying {
    let m = scene.parts[part];
    var local = position;
    if f32(region) == scene.press.x {
        // Into the housing, against the outline's normal.
        let out = normalize(vec3<f32>(position.x / 14.06, position.y / 20.7, 0.0));
        local -= out * scene.press.y * 0.075;
    }
    let world = m * vec4<f32>(local, 1.0);
    var v: Varying;
    v.position = scene.view_projection * world;
    v.world = world.xyz;
    v.normal = (m * vec4<f32>(normal.xyz, 0.0)).xyz;
    v.local = position;
    v.occlusion = normal.w;
    v.region = region;
    v.side = select(1.0, -1.0, part == 1u || part == 3u || (part == 4u && position.x < 0.0));
    return v;
}

// ---- Markings ----

fn box2(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>) -> f32 {
    let q = abs(p - c) - h;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

fn oval(p: vec2<f32>, r: vec2<f32>) -> f32 {
    let k0 = length(p / r);
    let k1 = max(length(p / (r * r)), 1e-4);
    return k0 * (k0 - 1.0) / k1;
}

fn stroke(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, half: f32) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / dot(ab, ab), 0.0, 1.0);
    return length(p - a - ab * t) - half;
}

fn capsule(p: vec2<f32>, half: f32, r: f32) -> f32 {
    return length(vec2<f32>(max(abs(p.x) - half, 0.0), p.y)) - r;
}

fn band(outer: f32, inner: f32) -> f32 {
    return max(outer, -inner);
}

// The L and R printed inside the cups.
fn ear_letter(p: vec2<f32>, side: f32) -> f32 {
    var d = box2(p, vec2<f32>(-0.38, 0.0), vec2<f32>(0.09, 0.7));
    if side < 0.0 {
        return min(d, box2(p, vec2<f32>(0.0, -0.61), vec2<f32>(0.44, 0.09)));
    }
    let bowl = p - vec2<f32>(0.02, 0.31);
    let ring = abs(length(vec2<f32>(max(bowl.x, 0.0), bowl.y)) - 0.30) - 0.09;
    d = min(d, max(ring, -0.42 - p.x));
    return min(d, stroke(p, vec2<f32>(0.05, 0.0), vec2<f32>(0.42, -0.64), 0.09));
}

// Coverage of the inside of a distance field, one pixel soft.
fn cover(d: f32) -> f32 {
    return clamp(0.5 - d / max(fwidth(d), 1e-5), 0.0, 1.0);
}

// ---- Studio ----

fn hash(p: vec3<f32>) -> f32 {
    var q = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    q += dot(q, q.yxz + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn noise(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(mix(hash(i), hash(i + vec3<f32>(1.0, 0.0, 0.0)), u.x), mix(hash(i + vec3<f32>(0.0, 1.0, 0.0)), hash(i + vec3<f32>(1.0, 1.0, 0.0)), u.x), u.y);
    let b = mix(mix(hash(i + vec3<f32>(0.0, 0.0, 1.0)), hash(i + vec3<f32>(1.0, 0.0, 1.0)), u.x), mix(hash(i + vec3<f32>(0.0, 1.0, 1.0)), hash(i + vec3<f32>(1.0, 1.0, 1.0)), u.x), u.y);
    return mix(a, b, u.z);
}

// A rectangular soft box seen along `r`, blurred by the surface's roughness.
fn soft_box(r: vec3<f32>, dir: vec3<f32>, half: vec2<f32>, rough: f32) -> f32 {
    let facing = dot(r, dir);
    let side = normalize(cross(vec3<f32>(0.0, 1.0, 0.001), dir));
    let top = cross(dir, side);
    let p = vec2<f32>(dot(r, side), dot(r, top)) / max(facing, 0.05);
    let blur = 0.05 + rough * rough * 2.1;
    let q = (half + blur - abs(p)) / (2.0 * blur);
    let s = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), q);
    // A blurred box spreads the same light over a wider area.
    let dim = (half.x / (half.x + blur * 0.6)) * (half.y / (half.y + blur * 0.6));
    return s.x * s.y * dim * smoothstep(0.0, 0.25, facing);
}

const KEY: vec3<f32> = vec3<f32>(-0.46, 0.70, 0.545);
const STRIP: vec3<f32> = vec3<f32>(0.90, 0.28, 0.335);
const RIM_LEFT: vec3<f32> = vec3<f32>(-0.80, 0.26, -0.54);
const RIM_RIGHT: vec3<f32> = vec3<f32>(0.62, 0.42, -0.66);

fn reflected(r: vec3<f32>, rough: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(0.055, 0.058, 0.065), vec3<f32>(0.34, 0.36, 0.40), smoothstep(-0.5, 1.0, r.y));
    c += vec3<f32>(1.0, 0.985, 0.96) * 7.4 * soft_box(r, KEY, vec2<f32>(0.62, 0.40), rough);
    c += vec3<f32>(0.90, 0.95, 1.0) * 6.2 * soft_box(r, STRIP, vec2<f32>(0.20, 1.10), rough);
    c += vec3<f32>(0.86, 0.93, 1.0) * 8.0 * soft_box(r, RIM_LEFT, vec2<f32>(0.26, 1.0), rough);
    c += vec3<f32>(1.0, 0.95, 0.88) * 6.0 * soft_box(r, RIM_RIGHT, vec2<f32>(0.34, 0.8), rough);
    return c;
}

fn diffused(n: vec3<f32>) -> vec3<f32> {
    var c = mix(vec3<f32>(0.16, 0.165, 0.18), vec3<f32>(0.62, 0.64, 0.68), n.y * 0.5 + 0.5);
    c += vec3<f32>(1.0, 0.98, 0.95) * 1.75 * max(dot(n, KEY), 0.0);
    c += vec3<f32>(0.90, 0.95, 1.0) * 0.75 * max(dot(n, STRIP), 0.0);
    c += vec3<f32>(0.86, 0.93, 1.0) * 0.55 * max(dot(n, RIM_LEFT), 0.0);
    c += vec3<f32>(1.0, 0.95, 0.88) * 0.45 * max(dot(n, RIM_RIGHT), 0.0);
    return c;
}

fn tone(c: vec3<f32>) -> vec3<f32> {
    let x = c * 0.92;
    let mapped = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
    return pow(mapped, vec3<f32>(1.0 / 2.2));
}

@fragment
fn fs(v: Varying) -> @location(0) vec4<f32> {
    let silver = scene.press.z;
    // Reading left to right from outside the cup, and from inside it.
    let uv = vec2<f32>(-v.local.x * v.side, v.local.y);
    let inside = vec2<f32>(-uv.x, uv.y);
    var n = normalize(v.normal);

    // Soft-touch plastic unless the region says otherwise.
    var base = mix(vec3<f32>(0.0215, 0.0220, 0.0235), vec3<f32>(0.385, 0.350, 0.300), silver);
    var rough = 0.47;
    var metal = 0.0;
    var grain = 0.010;
    var scale = 95.0;
    let copper = mix(vec3<f32>(0.86, 0.46, 0.255), vec3<f32>(0.50, 0.22, 0.10), silver);

    switch v.region {
        case PLATE: { rough = 0.43; base *= 0.92; }
        case YOKE, ARM: { rough = 0.45; base *= 0.96; }
        case CUSHION, PAD: {
            base = mix(vec3<f32>(0.0135, 0.0136, 0.0142), vec3<f32>(0.300, 0.268, 0.226), silver);
            rough = 0.50; grain = 0.075; scale = 17.0;
        }
        case CROWN: {
            base = mix(vec3<f32>(0.0165, 0.0168, 0.0178), vec3<f32>(0.330, 0.298, 0.254), silver);
            rough = 0.49; grain = 0.040; scale = 26.0;
        }
        case LIP: { base = mix(vec3<f32>(0.012), vec3<f32>(0.10, 0.095, 0.085), silver); rough = 0.55; }
        case JACK, USB_PORT: { base = vec3<f32>(0.004); rough = 0.7; }
        case FABRIC: {
            let weave = 0.5 + 0.5 * sin(v.local.x * 62.0) * sin(v.local.y * 62.0);
            base = mix(vec3<f32>(0.012), vec3<f32>(0.10, 0.09, 0.08), silver) * (0.55 + 0.9 * weave);
            rough = 0.92; grain = 0.0;
            let letter = cover(ear_letter(inside / 1.5, v.side) * 1.5) * step(v.local.z, -0.98);
            base = mix(base, vec3<f32>(0.20, 0.20, 0.205), letter);
        }
        case DRIVER: {
            let r = length(v.local.xy);
            let ribs = 0.5 + 0.5 * cos(atan2(v.local.y, v.local.x) * 36.0);
            base = vec3<f32>(0.055, 0.056, 0.060);
            rough = 0.34;
            if r > 1.64 {
                base = copper; metal = 1.0; rough = 0.30;
            } else if r > 0.64 {
                base *= 0.55 + 0.75 * ribs * smoothstep(0.64, 1.0, r);
            } else {
                base = vec3<f32>(0.60, 0.59, 0.58); metal = 1.0; rough = 0.24;
            }
        }
        case JACK_RING, SPRING: { base = vec3<f32>(0.42, 0.43, 0.45); metal = 1.0; rough = 0.32; }
        case USB_RING: { base *= 0.7; rough = 0.36; }
        default: {}
    }

    // The baffle behind the cushion: a gasket, vents and the clips' slots.
    if v.region == 0u && v.local.z < -0.2 {
        let d = oval(v.local.xy, vec2<f32>(3.75, 4.55));
        let gasket = cover(abs(d + 0.50) - 0.09);
        base *= 1.0 - 0.75 * gasket;
        rough = mix(rough, 0.75, gasket);
        let angle = atan2(v.local.y / 4.55, v.local.x / 3.75) / 6.2832;
        let clip = max(abs(fract(angle * 8.0) - 0.5) * 2.4 - 0.22, abs(d + 0.92) - 0.09);
        let vent = max(abs(d + 1.42) - 0.05, 0.30 - abs(fract(angle * 40.0) - 0.5));
        base *= 1.0 - 0.88 * max(cover(clip), cover(vent));
    }

    // Markings, on the outside of the cups only.
    if v.local.z > 0.4 {
        if (v.region == 0u || v.region == PLATE) && v.local.z > 1.5 {
            // The microphone slot under the yoke.
            let slot = uv - vec2<f32>(0.0, 3.33);
            let outer = capsule(slot, 0.40, 0.150);
            let inner = capsule(slot, 0.40, 0.088);
            let ring = cover(outer) * (1.0 - cover(inner));
            base = mix(base, copper, ring);
            metal = mix(metal, 1.0, ring);
            rough = mix(rough, 0.28, ring);
            let mesh = 0.4 + 0.6 * step(0.5, fract(slot.x * 9.0));
            base = mix(base, vec3<f32>(0.004) + copper * 0.03 * mesh, cover(inner));
        }
    }

    // Leather and plastic grain. It fades out before it would shimmer.
    if grain > 0.0 {
        let p = v.local * scale;
        let fade = grain * (1.0 - smoothstep(0.35, 1.1, length(fwidth(p))));
        if fade > 0.0 {
            let e = 0.35;
            let h = noise(p);
            let bump = vec3<f32>(noise(p + vec3<f32>(e, 0.0, 0.0)) - h, noise(p + vec3<f32>(0.0, e, 0.0)) - h, noise(p + vec3<f32>(0.0, 0.0, e)) - h) / e;
            n = normalize(n - bump * fade);
        }
    }

    let eye = normalize(scene.eye.xyz - v.world);
    if dot(n, eye) < 0.0 {
        n = normalize(n - eye * dot(n, eye) * 1.02);
    }

    // The studio turns with the camera, so the product is always lit from its good side.
    let turn = mat3x3<f32>(
        vec3<f32>(scene.right.x, 0.0, scene.right.z),
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(-scene.right.z, 0.0, scene.right.x),
    );
    let ln = n * turn;
    let lr = reflect(-eye, n) * turn;
    let facing = clamp(dot(n, eye), 0.0, 1.0);

    let ao = clamp(v.occlusion, 0.0, 1.0);
    let f0 = mix(vec3<f32>(0.042), base, metal);
    let fresnel = f0 + (max(vec3<f32>(1.0 - rough), f0) - f0) * pow(1.0 - facing, 5.0);
    // Reflections see less of the room in creases, more so on smooth surfaces.
    let shut = clamp(pow(facing + ao, exp2(-14.0 * rough - 1.0)) - 1.0 + ao, 0.0, 1.0);
    var color = base * (1.0 - metal) * diffused(ln) * ao + reflected(lr, rough) * fresnel * shut;

    // The driver breathes in the accent color while its cup is open.
    if v.region == DRIVER {
        let r = length(v.local.xy);
        color += scene.accent.rgb * 0.10 * smoothstep(1.7, 0.4, r) * ao;
    }

    // A finger's ripple on the touch plate.
    if v.region == PLATE && scene.ripple.z >= 0.0 && v.side > 0.0 {
        let age = scene.ripple.z;
        let r = distance(v.local.xy, scene.ripple.xy);
        let ring = exp(-pow((r - age * 3.0) * 3.2, 2.0)) * (1.0 - age);
        color += scene.accent.rgb * (ring * 0.55 + exp(-r * r * 3.0) * 0.35 * (1.0 - age));
    }

    // The hovered piece lights up from its edges.
    var lit = f32(v.region) == scene.highlight.x;
    lit = lit || (scene.highlight.x == f32(CUSHION) && v.region == FABRIC);
    lit = lit || (scene.highlight.x == f32(FABRIC) && v.region == CUSHION);
    lit = lit || (scene.highlight.x == f32(USB_PORT) && v.region == USB_RING);
    if lit && v.side == scene.highlight.y {
        let edge = pow(1.0 - facing, 2.2);
        color += scene.accent.rgb * scene.highlight.z * (0.055 + edge * 0.85) * (0.35 + 0.65 * ao);
    }

    // Asleep until they connect.
    let presence = scene.highlight.w;
    let gray = dot(color, vec3<f32>(0.3, 0.6, 0.1));
    color = mix(vec3<f32>(gray) * 0.55, color, 0.25 + 0.75 * presence);
    return vec4<f32>(tone(color), 1.0);
}

// ---- Ground shadow ----

struct Flat {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
}

@vertex
fn ground_vs(@builtin(vertex_index) i: u32) -> Flat {
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let at = corner * vec2<f32>(15.0, 11.0);
    var v: Flat;
    v.position = scene.view_projection * vec4<f32>(at.x, -12.75, at.y, 1.0);
    v.at = at;
    return v;
}

@fragment
fn ground_fs(v: Flat) -> @location(0) vec4<f32> {
    // Two soft blobs, one per cup, wherever the cups are.
    let a = (v.at - vec2<f32>(scene.parts[0][3].x, scene.parts[0][3].z)) / vec2<f32>(3.6, 4.6);
    let b = (v.at - vec2<f32>(scene.parts[1][3].x, scene.parts[1][3].z)) / vec2<f32>(3.6, 4.6);
    let shade = exp(-dot(a, a)) + exp(-dot(b, b));
    let strength = mix(0.30, 0.52, scene.press.w) * smoothstep(0.02, 0.22, scene.eye.w * -scene.forward.y);
    return vec4<f32>(0.0, 0.0, 0.0, min(shade, 1.0) * strength);
}

// ---- Sound waves ----

struct Wave {
    @builtin(position) position: vec4<f32>,
    @location(0) at: vec2<f32>,
    @location(1) @interpolate(flat) travel: f32,
    @location(2) @interpolate(flat) seed: f32,
}

const RINGS: u32 = 7u;

@vertex
fn wave_vs(@builtin(vertex_index) i: u32, @builtin(instance_index) ring: u32) -> Wave {
    let cup = ring / RINGS;
    let n = ring % RINGS;
    // 0 far out, 1 at the ear.
    let travel = fract(scene.waves.y * 0.20 + f32(n) / f32(RINGS));
    let through = scene.waves.x == 3.0;
    let end = select(3.1, -1.0, through);
    let w = mix(10.5, end, travel);
    let corner = vec2<f32>(f32(i & 1u), f32(i >> 1u)) * 2.0 - 1.0;
    let at = corner * 6.0;
    var v: Wave;
    v.position = scene.view_projection * scene.parts[cup] * vec4<f32>(at.x, at.y - 0.3, w, 1.0);
    v.at = at;
    v.travel = travel;
    v.seed = f32(n);
    return v;
}

@fragment
fn wave_fs(v: Wave) -> @location(0) vec4<f32> {
    let mode = scene.waves.x;
    var p = v.at;
    if mode == 2.0 {
        let gust = scene.waves.y * 2.2 + v.seed * 3.1;
        p += vec2<f32>(sin(p.y * 1.4 + gust), cos(p.x * 1.2 + gust * 0.8)) * 0.28;
    }
    let size = mix(1.25, 0.80, v.travel);
    let d = oval(p, vec2<f32>(3.3, 4.0) * size);
    let line = max(fwidth(d), 0.012);
    var alpha = clamp(1.0 - (abs(d) - 0.022) / line, 0.0, 1.0) + 0.16 * exp(-abs(d) * 4.0);
    alpha *= smoothstep(0.0, 0.25, v.travel);
    var tint = scene.accent.rgb;
    if mode == 3.0 {
        // More of the waves get in the higher the level.
        alpha *= (0.25 + 0.75 * scene.waves.w) * (1.0 - smoothstep(0.86, 1.0, v.travel));
        alpha *= step(v.seed, 1.0 + scene.waves.w * 6.0);
    } else {
        // Canceled: the wave flattens out on its way in.
        alpha *= 1.0 - smoothstep(0.45, 0.95, v.travel);
    }
    alpha *= scene.waves.z * 0.75;
    return vec4<f32>(tint * alpha, alpha * 0.6);
}
