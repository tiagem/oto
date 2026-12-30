<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/icon-dark.png" />
    <img src="docs/icon.png" alt="Oto's icon: one cup of black headphones seen from the side, edged in orange and blue light" width="128" />
  </picture>
</p>

<h1 align="center">Oto</h1>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-7a35d8?style=flat" alt="License: MIT" />
  <img src="https://img.shields.io/badge/macOS-14%2B-110d1a?style=flat&logo=apple&logoColor=white" alt="macOS 14 or later" />
  <img src="https://img.shields.io/badge/Rust-Rune-e0653a?style=flat&logo=rust&logoColor=white" alt="Written in Rust with Rune" />
  <a href="https://github.com/tiagem/oto/actions/workflows/ci.yml"><img src="https://github.com/tiagem/oto/actions/workflows/ci.yml/badge.svg" alt="CI status" /></a>
</p>

<h2 align="center">Your Sony headphones, on your Mac, in 3D.</h2>

<p align="center">
  Noise control, equalizer and every other setting, around a model you can turn, open and press like the real thing. No phone, no account, no cloud.
</p>

<h3 align="center"><a href="#get-started"><ins>Get started</ins></a> &nbsp;·&nbsp; <a href="#which-headphones"><ins>Which headphones</ins></a> &nbsp;·&nbsp; <a href="CONTRIBUTING.md"><ins>Contribute →</ins></a></h3>

<p align="center">
  <img src="docs/screenshots/hero.png" alt="Oto's window: a 3D model of the headphones with labels on its parts, a noise control dock below and a glass panel with the equalizer and settings" width="960" />
</p>

## Features

<table>
<tr>
<td width="50%" valign="middle">

### A model you can use

Drag to turn it. Open a cushion to see the driver, or fold the cups flat. The parts work, too: press the NC/AMBIENT button to switch modes, swipe the touch panel for volume and tracks, tap it to pause.

</td>
<td width="50%" align="center">
  <img src="docs/screenshots/model.gif" alt="A cushion opening on its hinge to show the driver, then the cups folding flat" width="380" />
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Noise control you can see

Sound waves reach the cups and die out with noise canceling on, or pass through in Ambient Sound, more of them the higher the level. Change the mode on the headphones and the app follows.

</td>
<td width="50%" align="center">
  <img src="docs/screenshots/ambient.png" alt="Ambient Sound selected in the dock, with its level slider and the Voice switch" width="380" />
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### An equalizer with a curve

Presets, Clear Bass and five bands, or ten on the models that have them. Double-click a band to center it.

</td>
<td width="50%" align="center">
  <img src="docs/screenshots/equalizer.png" alt="A ten-band equalizer with its curve" width="380" />
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### At home on the Mac

Liquid Glass, SF Symbols, native menus and light and dark appearances. The battery and the noise modes sit in the menu bar, and the app uses no CPU while nothing moves.

</td>
<td width="50%" align="center">
  <img src="docs/screenshots/xm6.png" alt="The app with silver headphones and a ten-band equalizer" width="380" />
</td>
</tr>
<tr>
<td width="50%" valign="middle">

### Your colors, your way

The model takes the color of your headphones, or any of six you pick in Settings (<kbd>⌘</kbd> <kbd>,</kbd>). Choose a light or dark theme, open Oto at login, or hide the labels, the sound waves and the menu bar icon. Oto speaks English and European Portuguese, and follows your Mac unless you pick one.

</td>
<td width="50%" align="center">
  <img src="docs/screenshots/colors.png" alt="The model in black, silver, midnight blue, forest green, burgundy and smoky pink" width="380" />
</td>
</tr>
</table>

**Also in the box:** DSEE, surround and sound position, LDAC or a stable connection, Speak-to-Chat, pause when taken off, the touch panel, what the NC/AMBIENT button does, the NC Optimizer, voice guidance, automatic power off, and keyboard and VoiceOver support. Names like DSEE HX come with an ⓘ that says what they do. You only see what your model has.

## Automate it

Launchers, Shortcuts and scripts can control Oto with AppleScript. macOS asks you before an app does so for the first time.

```applescript
tell application "Oto"
    set noise mode to ambient sound
    set ambient level to 12
    get battery level
end tell
```

From a launcher extension or a shell, everything Oto knows comes as JSON:

```bash
osascript -l JavaScript -e 'JSON.stringify(Application("Oto").properties())'
```

Script Editor shows every setting and command: choose File › Open Dictionary, then Oto. A script that names Oto also opens it, so check `application "Oto" is running` first if you don't want that. A setting your model doesn't have is `missing value`, or `null` in JSON.

## Get started

On a Mac with Apple silicon, with [Homebrew](https://brew.sh):

```bash
brew install --cask tiagem/tap/oto
```

Or download the latest zip from the [releases](https://github.com/tiagem/oto/releases/latest) and move Oto to your Applications folder.

Oto isn't notarized by Apple, so macOS blocks it the first time. Open it once, then press **Open Anyway** in System Settings › Privacy & Security. Pair your headphones in System Settings › Bluetooth, and allow Oto to use Bluetooth when macOS asks.

### Build it yourself

You need Xcode's command line tools and Rust:

```bash
brew install rustup
export PATH="$(brew --prefix rustup)/bin:$PATH"

git clone https://github.com/tiagem/oto.git
cd oto
./scripts/bundle.sh
open dist/Oto.app
```

The first build downloads [Rune](https://github.com/anomalyco/rune) with its history, so give it a few minutes. The first time you open Oto, it helps you allow Bluetooth and connect your headphones, and shows you around the model. **Help › Welcome to Oto** brings that back, and so does **Welcome Tour** in Settings.

No headphones around? Look at it with sample data:

```bash
cargo run -- --scene hero   # or xm3, xm4, xm5, xm6, ambient, open, flat, buttons, port, ldac, settings, waiting, welcome
```

## Which headphones

Sony has two control protocols, and Oto speaks both. It asks the headphones what they support instead of keeping a list of models.

| Protocol | Models | Status |
| --- | --- | --- |
| v1 | WH-1000XM2, XM3 and XM4, WF-1000XM3 | Written from protocol notes checked on a WH-1000XM3. **Not tried on hardware with Oto yet.** |
| v2 | WH-1000XM5 and XM6, WF-1000XM4 and later, LinkBuds, ULT WEAR | Written from other open source clients. **Not tried on hardware with Oto yet.** |

Oto doesn't update firmware: that takes Sony's phone app. For the WH-1000XM2, WH-1000XM3 and WI-1000X it tells you if you have the last version, 4.5.2.

Have a pair? [Tell us how it went](https://github.com/tiagem/oto/issues/new?template=headphones.yml). It's the most useful contribution there is right now. Oto uses a separate 3D model for each of the WH-1000XM3, XM4, XM5 and XM6. Other devices use the XM3 shape.

<details>
<summary><b>How it works</b></summary>

<br />

- **The window** is drawn by [Rune](https://github.com/anomalyco/rune), a GPU-rendered Rust UI framework, over the system's own glass.
- **The model** has no 3D files. `model/sdf.rs` describes each part as a signed distance field; the build turns them into a mesh with baked ambient occlusion, and the app uses the same fields to know which part is under the pointer.
- **The stage** is a small physically based renderer in `src/render`, painted inside Rune's own frame. It only draws when something moves.
- **The headphones** are reached over Bluetooth Classic (RFCOMM) with IOBluetooth, from a thread that sleeps until there's something to say.

| Path | What's there |
| --- | --- |
| `model/` | The headphones as distance fields, and the mesher |
| `src/protocol/` | Framing, both command sets and the conversation, with no Bluetooth in it |
| `src/bluetooth.rs` | The link |
| `src/scene.rs`, `src/render/` | Camera, poses and drawing |
| `src/app.rs`, `src/ui.rs`, `src/menus.rs` | State, gestures, the window and the menu bar |
| `src/welcome.rs` | The first launch, step by step |
| `src/settings.rs`, `src/prefs.rs` | The Settings window, and what it keeps |
| `src/shade.rs`, `src/help.rs` | The model's colors, and the help texts |
| `src/language.rs`, `src/portuguese.rs` | The interface's language, and the Portuguese texts |
| `src/scripting.rs`, `assets/Oto.sdef` | AppleScript, and its dictionary |

</details>

<details>
<summary><b>Privacy</b></summary>

<br />

Oto talks to your headphones over Bluetooth and to nothing else. It makes no network requests and collects nothing.

</details>

## Contributing

Bug reports, headphone reports and pull requests are all welcome. [CONTRIBUTING.md](CONTRIBUTING.md) has what you need.

## Credits

The protocol was worked out by others: [SonyHeadphonesClient](https://github.com/Plutoberth/SonyHeadphonesClient), [omarchy-sony-xm3](https://github.com/kevincardwell/omarchy-sony-xm3) and [sound-connect](https://github.com/aecca/sound-connect). Their notices are in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## License

[MIT](LICENSE). Oto is an independent project, not affiliated with or endorsed by Sony. Product names belong to their owners and are used only to say what the app works with.
