//! Builds the headphone mesh from its distance fields: surface nets for the triangles, the
//! fields' gradients for smooth normals, and ray-marched ambient occlusion baked per vertex.
//!
//! This runs in `build.rs`, so the app starts with finished geometry.

mod sdf;
pub use sdf::{Generation, Region};

use sdf::{P, Part, Sdf};

pub const PARTS: [Part; 5] = [Part::Cup, Part::Cushion, Part::Left, Part::Right, Part::Band];

/// Bytes per vertex: position `f32 x 3`, normal and occlusion `snorm16 x 4`, region `u32`.
pub const STRIDE: usize = 24;

#[derive(Default)]
pub struct Model {
    pub vertices: Vec<u8>,
    pub indices: Vec<u32>,
    /// Index ranges, in the order of [`PARTS`].
    pub ranges: Vec<(u32, u32)>,
}

pub fn build(g: Generation) -> Model {
    let pieces = sdf::pieces(g);
    let mut model = Model::default();
    for part in PARTS {
        let start = model.indices.len() as u32;
        for piece in pieces.iter().filter(|piece| piece.part == part) {
            let (points, triangles) = surface_net(&piece.field, piece.min, piece.max, piece.cell);
            let base = (model.vertices.len() / STRIDE) as u32;
            for (position, normal, occlusion) in shade(g, piece, &points) {
                position.iter().for_each(|c| model.vertices.extend(c.to_le_bytes()));
                for c in [normal[0], normal[1], normal[2], occlusion] {
                    model.vertices.extend(((c.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
                }
                model.vertices.extend((piece.region as u32).to_le_bytes());
            }
            model.indices.extend(triangles.iter().map(|i| base + i));
        }
        model.ranges.push((start, model.indices.len() as u32));
    }
    model
}

/// Every piece on its own as points and triangles, with cells `detail` times the usual size.
#[allow(dead_code)] // Only `examples/mesh.rs` uses it.
pub fn meshes(g: Generation, detail: f32) -> impl Iterator<Item = (String, Vec<P>, Vec<u32>)> {
    sdf::pieces(g).into_iter().map(move |piece| {
        let (points, triangles) = surface_net(&piece.field, piece.min, piece.max, piece.cell * detail);
        (format!("{:?}", piece.region), points, triangles)
    })
}

/// Runs `f` over `0..n` on every core, keeping the order.
fn parallel<T: Send>(n: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let chunk = n.div_ceil(threads).max(1);
    std::thread::scope(|scope| {
        let f = &f;
        let workers: Vec<_> = (0..n)
            .step_by(chunk)
            .map(|start| scope.spawn(move || (start..(start + chunk).min(n)).map(f).collect::<Vec<T>>()))
            .collect();
        workers.into_iter().flat_map(|w| w.join().expect("a meshing thread panicked")).collect()
    })
}

fn gradient(f: impl Fn(P) -> f32, p: P, h: f32) -> P {
    let g: P = std::array::from_fn(|axis| {
        let (mut a, mut b) = (p, p);
        a[axis] += h;
        b[axis] -= h;
        f(a) - f(b)
    });
    let len = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt().max(1e-9);
    g.map(|c| c / len)
}

/// Naive surface nets: one vertex per cell the surface crosses, pulled onto the surface.
fn surface_net(field: &Sdf, min: P, max: P, cell: f32) -> (Vec<P>, Vec<u32>) {
    let n: [usize; 3] = std::array::from_fn(|i| ((max[i] - min[i]) / cell).ceil() as usize + 1);
    let at = |x: usize, y: usize, z: usize| -> P { [min[0] + x as f32 * cell, min[1] + y as f32 * cell, min[2] + z as f32 * cell] };
    let slab = n[0] * n[1];
    let values: Vec<f32> = parallel(n[2], |z| (0..slab).map(|i| field(at(i % n[0], i / n[0], z))).collect::<Vec<_>>()).concat();
    let value = |x: usize, y: usize, z: usize| values[z * slab + y * n[0] + x];

    let mut vertex_of = vec![u32::MAX; values.len()];
    let mut points: Vec<P> = Vec::new();
    for z in 0..n[2] - 1 {
        for y in 0..n[1] - 1 {
            for x in 0..n[0] - 1 {
                let corner = |i: usize| (x + (i & 1), y + ((i >> 1) & 1), z + (i >> 2));
                let v: [f32; 8] = std::array::from_fn(|i| {
                    let (cx, cy, cz) = corner(i);
                    value(cx, cy, cz)
                });
                if v.iter().all(|&v| v < 0.0) || v.iter().all(|&v| v >= 0.0) {
                    continue;
                }
                let (mut sum, mut crossings) = ([0.0f32; 3], 0.0);
                for a in 0..8usize {
                    for axis in 0..3 {
                        let b = a | (1 << axis);
                        if b == a || (v[a] < 0.0) == (v[b] < 0.0) {
                            continue;
                        }
                        let t = v[a] / (v[a] - v[b]);
                        let (cx, cy, cz) = corner(a);
                        let mut p = at(cx, cy, cz);
                        p[axis] += t * cell;
                        (0..3).for_each(|i| sum[i] += p[i]);
                        crossings += 1.0;
                    }
                }
                let mut p = sum.map(|c| c / crossings);
                for _ in 0..3 {
                    let g = gradient(field, p, cell * 0.1);
                    let d = field(p).clamp(-cell, cell) * 0.9;
                    (0..3).for_each(|i| p[i] -= g[i] * d);
                }
                vertex_of[z * slab + y * n[0] + x] = points.len() as u32;
                points.push(p);
            }
        }
    }

    // One quad for every grid edge the surface crosses, joining the four cells around it.
    let mut triangles = Vec::new();
    let step = [1, n[0], slab];
    for z in 0..n[2] - 1 {
        for y in 0..n[1] - 1 {
            for x in 0..n[0] - 1 {
                let here = [x, y, z];
                let i = z * slab + y * n[0] + x;
                for axis in 0..3 {
                    let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                    if here[b] == 0 || here[c] == 0 || (values[i] < 0.0) == (values[i + step[axis]] < 0.0) {
                        continue;
                    }
                    let quad = [i, i - step[b], i - step[b] - step[c], i - step[c]].map(|i| vertex_of[i]);
                    if quad.contains(&u32::MAX) {
                        continue;
                    }
                    // Counterclockwise from outside, whichever way the edge leaves the surface.
                    let [a, b, c, d] = if values[i] < 0.0 { quad } else { [quad[3], quad[2], quad[1], quad[0]] };
                    triangles.extend([a, b, c, a, c, d]);
                }
            }
        }
    }
    (points, triangles)
}

/// Positions with smooth normals and occlusion.
fn shade(g: Generation, piece: &sdf::Piece, points: &[P]) -> Vec<(P, P, f32)> {
    let cups = [g.cup_matrix(1.0, 0.0), g.cup_matrix(-1.0, 0.0)];
    let m = match piece.part {
        Part::Left => cups[1],
        Part::Band => std::array::from_fn(|i| if i % 5 == 0 { 1.0 } else { 0.0 }),
        Part::Cup | Part::Cushion | Part::Right => cups[0],
    };
    let turn = |v: P| -> P { std::array::from_fn(|i| m[i] * v[0] + m[4 + i] * v[1] + m[8 + i] * v[2]) };
    parallel(points.len(), |i| {
        let p = points[i];
        let normal = gradient(&piece.field, p, 0.012);
        let q = turn(p);
        let world = [q[0] + m[12], q[1] + m[13], q[2] + m[14]];
        // The cushion covers the driver and its baffle, but they only show once it's open.
        let covered = piece.region == Region::Driver || (piece.region == Region::Shell && p[2] < -0.2);
        // The cushion's back shows too, and only then.
        if piece.part == Part::Cushion && normal[2] > 0.3 {
            return (p, normal, 0.7);
        }
        (p, normal, openness(g, &cups, world, turn(normal), !covered))
    })
}

/// How much of the sky a surface point sees, from 0 to 1.
fn openness(g: Generation, cups: &[sdf::Matrix; 2], p: P, n: P, cushioned: bool) -> f32 {
    const RAYS: usize = 40;
    const REACH: f32 = 5.0;
    let helper = if n[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let cross = |a: P, b: P| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross(helper, n);
    let len = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
    let t = t.map(|c| c / len);
    let b = cross(n, t);
    let mut open = 0.0;
    for i in 0..RAYS {
        // A cosine-weighted spiral over the hemisphere.
        let r = ((i as f32 + 0.5) / RAYS as f32).sqrt();
        let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
        let up = (1.0 - r * r).sqrt();
        let dir: P = std::array::from_fn(|k| t[k] * r * cos + b[k] * r * sin + n[k] * up);
        let (mut along, mut seen) = (0.06, 1.0f32);
        for _ in 0..24 {
            let q: P = std::array::from_fn(|k| p[k] + n[k] * 0.03 + dir[k] * along);
            let d = g.solid(q, cups, cushioned);
            if d < 0.004 {
                seen = (along / REACH).min(1.0).powf(0.7);
                break;
            }
            along += d.max(0.03);
            if along > REACH {
                break;
            }
        }
        open += seen;
    }
    open / RAYS as f32
}
