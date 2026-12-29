//! Meshes the 3D model into `OUT_DIR` for the app to embed.

#[path = "model/mod.rs"]
mod model;

use std::fmt::Write as _;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=model");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let model = model::build();
    let indices: Vec<u8> = model.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
    std::fs::write(out.join("vertices.bin"), &model.vertices).expect("write the vertices");
    std::fs::write(out.join("indices.bin"), indices).expect("write the indices");

    let mut code = String::new();
    writeln!(code, "pub const STRIDE: u64 = {};", model::STRIDE).unwrap();
    for (part, (start, end)) in model::PARTS.iter().zip(&model.ranges) {
        let name = format!("{part:?}").to_uppercase();
        writeln!(code, "pub const {name}: std::ops::Range<u32> = {start}..{end};").unwrap();
    }
    std::fs::write(out.join("model.rs"), code).expect("write the model constants");
}
