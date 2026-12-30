//! Meshes each generation into `OUT_DIR` for the app to embed.

#[path = "model/mod.rs"]
mod model;

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=model");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let mut code = format!("pub const STRIDE: u64 = {};\n", model::STRIDE);
    code.push_str("pub fn for_generation(g: Generation) -> Mesh { match g {\n");
    for g in model::Generation::ALL {
        let model = model::build(g);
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
