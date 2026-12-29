//! Draws the app's icon: one cup of the headphones in glass, with its copper driver inside.
//! It ray-marches the same distance fields the 3D model is made of.
//!
//!     cargo run --release --example icon -- icon.png
//!
//! `scripts/icon.sh` turns the result into `assets/AppIcon.icns` and `docs/icon.png`.

#[allow(dead_code)] // The app and the build script use the rest.
#[path = "../model/sdf.rs"]
mod sdf;

use std::f32::consts::FRAC_PI_2;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use sdf::{Matrix, P, Part, Piece, Region};

/// Apple's grid: an 824 pixel tile in a 1024 pixel canvas.
const SIZE: usize = 1024;
const TILE: f32 = 412.0;
/// Samples per pixel along each axis.
const SAMPLES: usize = 3;

/// The camera: behind the right cup, which is laid flat with its cushion to the front.
const YAW: f32 = -2.62;
const PITCH: f32 = 0.10;
const DISTANCE: f32 = 40.0;
const FOCUS: P = [7.15, -7.2, 0.0];
const LENS: f32 = 0.140;

struct Light {
    dir: P,
    /// Angular radius.
    size: f32,
    color: P,
}

const LIGHTS: [Light; 3] = [
    Light { dir: [0.468, 0.749, -0.468], size: 0.30, color: [2.6, 2.5, 2.4] },
    Light { dir: [-0.766, 0.287, -0.575], size: 0.25, color: [1.8, 2.0, 2.6] },
    Light { dir: [0.094, -0.656, -0.749], size: 0.22, color: [1.2, 0.7, 0.6] },
];

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "icon.png".into());
    let scene = Scene::new();
    let (next, image) = (AtomicUsize::new(0), Mutex::new(vec![0u8; SIZE * SIZE * 4]));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            scope.spawn(|| {
                loop {
                    let y = next.fetch_add(1, Ordering::Relaxed);
                    if y >= SIZE {
                        break;
                    }
                    let row: Vec<u8> = (0..SIZE).flat_map(|x| scene.pixel(x, y)).collect();
                    image.lock().expect("no thread panicked")[y * SIZE * 4..][..SIZE * 4].copy_from_slice(&row);
                }
            });
        }
    });
    std::fs::write(&path, png(&image.into_inner().expect("no thread panicked"))).expect("write the icon");
}

// ---- Vectors ----

/// `a + b * k`.
fn add(a: P, b: P, k: f32) -> P {
    std::array::from_fn(|i| a[i] + b[i] * k)
}

fn mul(a: P, b: P) -> P {
    std::array::from_fn(|i| a[i] * b[i])
}

fn dot(a: P, b: P) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: P) -> P {
    a.map(|c| c / dot(a, a).sqrt())
}

fn mix(a: P, b: P, t: f32) -> P {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn angle(a: P, b: P) -> f32 {
    dot(a, b).clamp(-1.0, 1.0).acos()
}

// ---- The scene ----

/// The colors behind the glass, at a point of the tile from -1 to 1.
fn backdrop(x: f32, y: f32) -> P {
    let sunset = mix([0.98, 0.16, 0.10], [0.13, 0.04, 0.62], smoothstep(-1.0, 1.0, x * 0.5 + y * 0.8));
    let sun = (-((x + 0.8).powi(2) + (y + 0.9).powi(2)) * 1.5).exp();
    add(sunset, [0.8, 0.42, 0.06], sun)
}

struct Scene {
    pieces: Vec<(Piece, Matrix)>,
}

struct Hit {
    at: P,
    index: usize,
}

impl Scene {
    fn new() -> Scene {
        const BAND: Matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];
        let cup = sdf::cup_matrix(1.0, FRAC_PI_2);
        let clear = |piece: &Piece| {
            // The cloth would hide the driver.
            !matches!(piece.part, Part::Left | Part::Right) && !matches!(piece.region, Region::Fabric | Region::Lip)
        };
        let pieces = sdf::pieces().into_iter().filter(clear);
        Scene { pieces: pieces.map(|piece| if piece.part == Part::Band { (piece, BAND) } else { (piece, cup) }).collect() }
    }

    fn region(&self, hit: &Hit) -> Region {
        self.pieces[hit.index].0.region
    }

    /// The distance to the nearest piece, or only to the driver.
    fn distance(&self, p: P, driver_only: bool) -> (f32, usize) {
        let mut best = (f32::MAX, 0);
        for (i, (piece, matrix)) in self.pieces.iter().enumerate() {
            if driver_only && piece.region != Region::Driver {
                continue;
            }
            let q = sdf::into_local(matrix, p);
            // Outside a piece's box, the box is close enough.
            let outside: P = std::array::from_fn(|k| (piece.min[k] - q[k]).max(q[k] - piece.max[k]).max(0.0));
            let away = dot(outside, outside).sqrt();
            let d = if away > 0.4 { away + 0.05 } else { (piece.field)(q) };
            if d < best.0 {
                best = (d, i);
            }
        }
        best
    }

    fn trace(&self, from: P, dir: P, driver_only: bool) -> Option<Hit> {
        let mut along = 0.0;
        for _ in 0..220 {
            let at = add(from, dir, along);
            let (d, index) = self.distance(at, driver_only);
            if d < 0.0025 {
                return Some(Hit { at, index });
            }
            along += (d * 0.86).max(0.002);
            if along > 110.0 {
                break;
            }
        }
        None
    }

    /// The surface's direction, and the point in its piece's own space.
    fn normal(&self, hit: &Hit) -> (P, P) {
        let (piece, m) = &self.pieces[hit.index];
        let q = sdf::into_local(m, hit.at);
        let slope = |k: usize, h: f32| {
            let mut p = q;
            p[k] += h;
            (piece.field)(p)
        };
        let n = unit(std::array::from_fn(|k| slope(k, 0.006) - slope(k, -0.006)));
        (std::array::from_fn(|k| m[k] * n[0] + m[4 + k] * n[1] + m[8 + k] * n[2]), q)
    }

    fn occlusion(&self, p: P, n: P) -> f32 {
        let shut: f32 = (1..=5)
            .map(|i| {
                let h = i as f32 * 0.28;
                (h - self.distance(add(p, n, h), false).0) / 1.8f32.powi(i)
            })
            .sum();
        (1.0 - shut * 0.85).clamp(0.0, 1.0)
    }

    fn sample(&self, x: f32, y: f32) -> P {
        let ((sy, cy), (sp, cp)) = (YAW.sin_cos(), PITCH.sin_cos());
        let forward = [-sy * cp, -sp, -cy * cp];
        let (right, up) = ([cy, 0.0, -sy], [-sy * sp, cp, -cy * sp]);
        let eye = add(FOCUS, forward, -DISTANCE);
        let dir = unit(add(add(forward, right, x * LENS), up, y * LENS));
        match self.trace(eye, dir, false) {
            None => backdrop(x, y),
            Some(hit) if self.region(&hit) == Region::Driver => self.driver(&hit, dir),
            Some(hit) => self.glass(&hit, dir, right, [x, y]),
        }
    }

    /// Glass bends what's behind it, the most at its rim and each color a little differently.
    fn glass(&self, hit: &Hit, dir: P, right: P, [x, y]: [f32; 2]) -> P {
        let (n, _) = self.normal(hit);
        let facing = -dot(n, dir).min(0.0);
        let bend = (1.0 - facing).powf(1.4) * 1.9 + 0.16;
        let through: P = std::array::from_fn(|k| {
            let bend = bend * (1.0 + 0.16 * k as f32);
            backdrop(x - dot(n, right) * bend, y - n[1] * bend)[k]
        });
        let soft = self.region(hit) == Region::Cushion;
        let mut color = mix(through, [1.0, 0.98, 0.98], if soft { 0.26 } else { 0.10 });
        // It darkens where it's seen through its thickness.
        let depth = (0.50 + 0.62 * self.occlusion(hit.at, n)) * (0.78 + 0.34 * facing);
        color = color.map(|c| c * depth);
        if let Some(inside) = self.trace(add(hit.at, dir, 0.05), dir, true) {
            color = mix(color, self.driver(&inside, dir), if soft { 0.35 } else { 0.85 });
        }
        let mirror = add(dir, n, -2.0 * dot(n, dir));
        for light in &LIGHTS {
            let shine = smoothstep(light.size + 0.06, light.size - 0.06, angle(mirror, light.dir));
            color = add(color, light.color, shine * (0.10 + 0.50 * (1.0 - facing).powi(3)));
        }
        add(color, [1.0, 0.97, 0.95], (1.0 - facing).powi(4) * 0.75)
    }

    /// A copper rim, a ribbed cone and a bright cap.
    fn driver(&self, hit: &Hit, dir: P) -> P {
        let (n, q) = self.normal(hit);
        let r = q[0].hypot(q[1]);
        let cone = (0.63..1.62).contains(&r);
        let base = if cone {
            let ribs = 0.5 + 0.5 * (q[1].atan2(q[0]) * 30.0).cos();
            mix([0.10, 0.018, 0.05], [0.62, 0.16, 0.10], ribs * smoothstep(0.6, 1.5, r))
        } else if r < 0.63 {
            [1.0, 0.72, 0.50]
        } else {
            [1.0, 0.50, 0.24]
        };
        let mirror = add(dir, n, -2.0 * dot(n, dir));
        let mut color = mul(base, [0.55, 0.52, 0.55]);
        for light in &LIGHTS {
            let shine = smoothstep(light.size + 0.35, light.size - 0.10, angle(mirror, light.dir));
            color = add(color, mul(base, light.color), shine * 0.55 + dot(n, light.dir).max(0.0) * 0.16);
        }
        // The cone sinks into shade toward the cap.
        let shade = if cone { 0.55 + 0.45 * smoothstep(0.6, 1.6, r) } else { 1.0 };
        color.map(|c| c * shade)
    }

    fn pixel(&self, px: usize, py: usize) -> [u8; 4] {
        let half = SIZE as f32 / 2.0;
        let (x, y) = (px as f32 + 0.5 - half, half - py as f32 - 0.5);
        let edge = tile(x, y);
        let inside = (0.5 - edge).clamp(0.0, 1.0);
        let shadow = 0.30 * smoothstep(26.0, -14.0, tile(x, y + 10.0));
        let mut color = [0.0f32; 3];
        if inside > 0.0 {
            let at = |k: usize| (k as f32 + 0.5) / SAMPLES as f32 - 0.5;
            for i in 0..SAMPLES * SAMPLES {
                let light = self.sample((x + at(i % SAMPLES)) / TILE, (y + at(i / SAMPLES)) / TILE);
                // Toned one by one, so bright edges stay smooth.
                color = add(color, light.map(tone), 1.0 / (SAMPLES * SAMPLES) as f32);
            }
            // The tile's top edge catches the light.
            let rim = smoothstep(-5.0, -1.0, edge) * (0.04 + 0.22 * (y / TILE).max(0.0));
            color = color.map(|c| c + (1.0 - c) * rim);
        }
        // Straight alpha over a black shadow.
        let alpha = inside + shadow * (1.0 - inside);
        let share = if alpha > 0.0 { inside / alpha } else { 0.0 };
        let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        [byte(color[0] * share), byte(color[1] * share), byte(color[2] * share), byte(alpha)]
    }
}

fn tone(c: f32) -> f32 {
    (c * (2.51 * c + 0.03) / (c * (2.43 * c + 0.59) + 0.14)).clamp(0.0, 1.0).powf(1.0 / 2.2)
}

/// Pixels from the tile's edge: a superellipse close to the system's shape.
fn tile(x: f32, y: f32) -> f32 {
    (((x / TILE).abs().powi(5) + (y / TILE).abs().powi(5)).powf(0.2) - 1.0) * TILE
}

// ---- PNG ----

/// An uncompressed PNG, which saves a dependency; `sips` packs it later.
fn png(rgba: &[u8]) -> Vec<u8> {
    let crc = |bytes: &[u8]| {
        let step = |c: u32, _| if c & 1 == 1 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
        !bytes.iter().fold(!0u32, |crc, &byte| (0..8).fold(crc ^ u32::from(byte), step))
    };
    // Every row starts with its filter: none.
    let raw: Vec<u8> =
        rgba.as_chunks::<{ SIZE * 4 }>().0.iter().flat_map(|row| std::iter::once(0).chain(row.iter().copied())).collect();
    let mut data = vec![0x78, 0x01];
    let last = raw.len().div_ceil(0xffff) - 1;
    for (i, block) in raw.chunks(0xffff).enumerate() {
        let length = block.len() as u16;
        data.push(u8::from(i == last));
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend(block);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), &byte| {
        let a = (a + u32::from(byte)) % 65521;
        (a, (b + a) % 65521)
    });
    data.extend((b << 16 | a).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |kind: &[u8; 4], body: &[u8]| {
        let tagged = [kind.as_slice(), body].concat();
        out.extend((body.len() as u32).to_be_bytes());
        out.write_all(&tagged).expect("a Vec takes everything");
        out.extend(crc(&tagged).to_be_bytes());
    };
    let side = (SIZE as u32).to_be_bytes();
    chunk(b"IHDR", &[&side[..], &side[..], &[8, 6, 0, 0, 0]].concat());
    chunk(b"IDAT", &data);
    chunk(b"IEND", &[]);
    out
}
