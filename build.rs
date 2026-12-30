//! Meshes each generation into `OUT_DIR` for the app to embed.

#[path = "model/mod.rs"]
mod model;

use std::fmt::Write as _;
use std::path::PathBuf;

use meshopt::{SimplifyOptions, VertexDataAdapter};
use model::Region;

/// How far the surface may move, in centimeters: under a pixel with the camera all the way in.
const TOLERANCE: f32 = 0.005;
/// What a change in the normal or the occlusion counts for, as a distance. Highlights give away
/// a normal that's off long before the outline shows a thing.
const NORMAL: f32 = 0.4;
const OCCLUSION: f32 = 0.08;
/// Regions that mirror the lights: the driver and the rings around the ports.
const METAL: [Region; 3] = [Region::Driver, Region::JackRing, Region::UsbRing];
/// How much more shading counts there.
const POLISH: f32 = 5.0;

fn main() {
    println!("cargo:rerun-if-changed=model");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let mut code = format!("pub const STRIDE: u64 = {};\n", model::STRIDE);
    code.push_str("pub fn for_generation(g: Generation) -> Mesh { match g {\n");
    for g in model::Generation::ALL {
        let model = simplify(model::build(g));
        writeln!(code, "Generation::{g:?} => Mesh {{").unwrap();
        let indices: Vec<u8> = model.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        for (field, bytes) in [("vertices", model.vertices), ("indices", indices)] {
            let file = format!("{g:?}-{field}.bin");
            std::fs::write(out.join(&file), bytes).expect("write mesh");
            writeln!(code, r#"{field}: include_bytes!(concat!(env!("OUT_DIR"), "/{file}")),"#).unwrap();
        }
        for (part, (start, end)) in model::PARTS.iter().zip(&model.ranges) {
            let name = format!("{part:?}").to_lowercase();
            writeln!(code, "{name}: {start}..{end},").unwrap();
        }
        code.push_str("},\n");
    }
    code.push_str("} }\n");
    std::fs::write(out.join("model.rs"), code).expect("write the model constants");
}

/// Drops the triangles nobody can see. The grid the mesh comes from is as fine on a flat plate as
/// around a button, and every triangle takes memory on the GPU for as long as the model moves.
fn simplify(model: model::Model) -> model::Model {
    type Vertex = [u8; model::STRIDE];
    let positions = VertexDataAdapter::new(&model.vertices, model::STRIDE, 0).expect("whole vertices");
    let vertices: Vec<Vertex> = model.vertices.as_chunks().0.to_vec();
    let shading: Vec<f32> = vertices
        .iter()
        .flat_map(|v| {
            let polish = if METAL.iter().any(|metal| *metal as u8 == v[20]) { POLISH } else { 1.0 };
            [12, 14, 16, 18].map(|at| f32::from(i16::from_le_bytes([v[at], v[at + 1]])) / 32767.0 * polish)
        })
        .collect();
    let free = vec![false; vertices.len()];
    let (mut indices, mut ranges) = (Vec::new(), Vec::new());
    for (start, end) in model.ranges {
        let from = indices.len() as u32;
        let part = meshopt::simplify_with_attributes_and_locks(
            &model.indices[start as usize..end as usize],
            &positions,
            &shading,
            &[NORMAL, NORMAL, NORMAL, OCCLUSION],
            4 * size_of::<f32>(),
            &free,
            0,
            TOLERANCE,
            SimplifyOptions::ErrorAbsolute | SimplifyOptions::Sparse,
            None,
        );
        indices.extend(meshopt::optimize_vertex_cache(&part, vertices.len()));
        ranges.push((from, indices.len() as u32));
    }
    let vertices = meshopt::optimize_vertex_fetch(&mut indices, &vertices);
    model::Model { vertices: vertices.concat(), indices, ranges }
}
