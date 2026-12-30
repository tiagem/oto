# Contributing to Oto

Thanks for helping. Be kind, assume good faith, and keep it about the work.

## Tell us about your headphones

The most useful thing you can do is try Oto with your pair and open a [headphone report](https://github.com/tiagem/oto/issues/new?template=headphones.yml), also when everything works. No code needed.

## Report a bug or suggest something

Search the [issues](https://github.com/tiagem/oto/issues) first, then open a [new one](https://github.com/tiagem/oto/issues/new/choose). For anything bigger than a fix, open an issue before writing code, so we agree on where it's going.

## Work on the code

```bash
brew install rustup                                # once
export PATH="$(brew --prefix rustup)/bin:$PATH"
cargo run -- --scene hero                          # the app with sample data
cargo test
cargo fmt && cargo clippy --all-targets -- -D warnings
```

`rust-toolchain.toml` picks the compiler. macOS only lets a program use Bluetooth from an app bundle, so to try real headphones build one: `./scripts/bundle.sh --debug && open dist/Oto.app`.

You can check the interface without opening a window:

```bash
cargo run -- --snap out.png --scene ambient --scale 2
```

`src/demo.rs` lists the scenes. Liquid Glass only shows in a real window.

### Adding or fixing a setting

1. Add the messages for each protocol to `src/protocol/command.rs`: the question, the change and the reply.
2. Add a test with bytes captured from a headset, or say where the layout comes from.
3. Keep the value in `Headset` as an `Option`. It stays `None` until the headset reports it, and the interface only shows what's there.
4. If its name doesn't say what it does, explain it in `src/help.rs`. The ⓘ shows up by itself.
5. Let scripts reach it: add a property to `assets/Oto.sdef` and to the table in `src/scripting.rs`. A test checks that they match.

### Changing or translating text

The code has every text in English. `tr` turns it into the current language where it's shown, and `fill` does the same for a text with a value in it. Add the Portuguese to `src/portuguese.rs`; the tests fail if any is missing. Tables like `PRESETS` stay in English and are translated when shown.

Add `-AppleLanguages "(pt-PT)"` to see Oto in Portuguese, and check that the text fits:

```bash
cargo run -- --snap out.png --scene hero --scale 2 -AppleLanguages "(pt-PT)"
```

For another language, add it to `Language` in `src/language.rs` and the choices in `src/settings.rs`, give it a file like `src/portuguese.rs`, and add what macOS says for Oto to `scripts/bundle.sh`.

### Changing the 3D model

Edit `model/sdf.rs` and build. The mesh and the hit testing both come from there. `build.rs` then drops the triangles nobody can see; its constants say how much may change, so compare snapshots after touching them. `cargo run --release --example mesh -- DIR` writes the XM3 as PLY files for other 3D software. Append `xm4`, `xm5` or `xm6` after `DIR` to export another generation. Use `--scene xm3`, `--scene xm4`, `--scene xm5` or `--scene xm6` to check the models in the app.

Please don't add logos, brand names on the model, or files taken from a manufacturer.

### Changing the icon

Open `assets/AppIcon.icon` in Icon Composer, which comes with Xcode, then run `./scripts/icon.sh`. It has a picture for the light appearance, one for the dark one, and a white one that macOS turns into glass or tints. The background stays separate, so the glass is see-through.

The pictures are renders of the 3D model. To change them, edit `scripts/icon.py` and run `./scripts/icon.sh --render`. It needs [uv](https://docs.astral.sh/uv/), which fetches Blender, and takes about a minute.

## Pull requests

- One change per pull request, with a short description of what changes for the person using it.
- A screenshot or a clip if it shows.
- Say which headphones you tried it with, or that you didn't.
- CI runs the formatter, the linter and the tests.

## Releases

Set the version in `Cargo.toml`, merge it, then tag that commit: `git tag v0.1.0 && git push origin v0.1.0`. The release workflow builds the app, publishes the zip and updates the cask in [homebrew-tap](https://github.com/tiagem/homebrew-tap).

Write code, comments and interface text in US English, with the interface translated into European Portuguese too. By contributing you agree to license your work under the [MIT license](LICENSE).
