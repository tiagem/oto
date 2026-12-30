# Notes for coding agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. In short:

- `cargo test`, `cargo fmt` and `cargo clippy --all-targets -- -D warnings` must pass.
- Check the interface with `cargo run -- --snap out.png --scene NAME --scale 2`; the scenes are in `src/demo.rs`.
- Every Rune crate shares one git URL and `rev` in `Cargo.toml`. Its API moves: read the source of that revision rather than guessing.
- `src/render/scene.wgsl` shares its `Scene` layout with `Uniforms` in `src/scene.rs`, and its region numbers with `Region` in `model/sdf.rs`.
- Settings are `None` until the headset reports them, and the interface shows only those that aren't.
- Interface text goes through `tr` or `fill` in `src/language.rs`, with its Portuguese in `src/portuguese.rs`. Names used as ids stay in English.
- Never send commands to real headphones without the user's say-so.
- No logos or brand names on the model or the icon.
