//! Writes the pieces of the 3D model as PLY files, for Blender and other 3D software.
//!
//!     cargo run --release --example mesh -- DIR [xm3|xm4|xm5|xm6]
//!
//! Each piece is in its own space, in centimeters: see `model/sdf.rs`.

#[allow(dead_code)] // The build script uses the rest.
#[path = "../model/mod.rs"]
mod model;

use std::path::PathBuf;

/// How much finer than the app's own mesh.
const DETAIL: f32 = 0.45;

fn main() -> std::io::Result<()> {
    let dir = PathBuf::from(std::env::args().nth(1).expect("say where to write the meshes"));
    let variant = std::env::args().nth(2).unwrap_or_else(|| "xm3".into());
    let generation = model::Generation::ALL
        .into_iter()
        .find(|g| format!("{g:?}").eq_ignore_ascii_case(&variant))
        .expect("choose xm3, xm4, xm5 or xm6");
    std::fs::create_dir_all(&dir)?;
    for (name, points, triangles) in model::meshes(generation, DETAIL) {
        let mut ply = format!(
            "ply\nformat binary_little_endian 1.0\nelement vertex {}\nproperty float x\nproperty float y\nproperty float z\n\
             element face {}\nproperty list uchar uint vertex_indices\nend_header\n",
            points.len(),
            triangles.len() / 3
        )
        .into_bytes();
        points.iter().flatten().for_each(|c| ply.extend(c.to_le_bytes()));
        for triangle in triangles.as_chunks::<3>().0 {
            ply.push(3);
            triangle.iter().for_each(|i| ply.extend(i.to_le_bytes()));
        }
        std::fs::write(dir.join(format!("{name}.ply")), ply)?;
    }
    Ok(())
}
