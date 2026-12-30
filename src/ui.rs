//! The window: the headphones on a glass backdrop, a dock for noise control and a panel with
//! everything else.

use std::rc::Rc;

use rune::tok::motion;
use rune::{
    Color, Cursor, Cx, El, HelpLook, Key, PopupMenu, ScrollSpec, Shape, ShapeGradient, SystemMaterial, TextStyle, Transition, Tx,
    canvas, col, el, row, text,
};
use rune_kit::{Kit, PaletteSeed, Slider, Switch};

use crate::app::{Action, Spot, State, Status, mode_name};
use crate::bluetooth::Request;
use crate::help::about;
use crate::language::{fill, tr};
use crate::protocol::{self as sony, Bands, Command, Headset, NoiseMode, Optimizer};
use crate::render::STAGE;
use crate::symbols::symbol;
use crate::welcome;

pub const TITLEBAR: f32 = 52.0;
pub const PANEL: f32 = 336.0;
/// The window as it opens, and the stage in it.
pub const WINDOW: (f32, f32) = (1080.0, 720.0);
pub const STAGE_SIZE: [f32; 2] = [WINDOW.0 - PANEL - MARGIN, WINDOW.1];
pub const MARGIN: f32 = 10.0;

/// The height of a label on the stage.
const TAG: f32 = 38.0;

/// Where the title and the line under it are on the stage: left, top, width and height.
pub const TITLE_AREA: [f32; 4] = [24.0, TITLEBAR + 4.0, 152.0, 48.0];

/// The Settings button's side.
const GEAR: f32 = 30.0;

/// Where System Settings lets apps use Bluetooth.
pub const PRIVACY: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_Bluetooth";
/// Where it turns Bluetooth on, and pairs headphones.
pub const PAIRING: &str = "x-apple.systempreferences:com.apple.BluetoothSettings";

const TITLE: TextStyle = TextStyle::new(22.0, 700.0);
pub const HEADING: TextStyle = TextStyle::new(13.0, 600.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
pub const SMALL: TextStyle = TextStyle::new(11.0, 500.0);
const TINY: TextStyle = TextStyle::new(10.0, 500.0);

/// The copper of the headphones' lettering, in linear light, for the stage.
pub fn accent_linear() -> [f32; 3] {
    [0.80, 0.36, 0.16]
}

/// The window's colors.
pub struct Look {
    pub dark: bool,
    pub ink: Color,
    pub accent: Color,
    pub kit: Kit,
    /// The setting whose help stays open, as in [`State::explained`].
    explained: Option<String>,
}

impl Look {
    pub fn new(s: &State, dark: bool) -> Look {
        let accent = if dark { Color::srgb(0xf0_9a62) } else { Color::srgb(0xb4_5a22) };
        let (bg, fg) =
            if dark { (Color::srgb(0x1b_1b1d), Color::srgb(0xf5_f5f7)) } else { (Color::srgb(0xf4_f4f6), Color::srgb(0x1d_1d1f)) };
        let mut kit = Kit::from_palette(PaletteSeed { bg, fg, accent });
        // White in both appearances, as the system's are.
        (kit.c.knob, kit.c.knob_on) = (Color::WHITE, Color::WHITE);
        Look { dark, ink: fg, accent, kit, explained: s.explained.clone() }
    }

    pub fn soft(&self) -> Color {
        self.ink.alpha(if self.dark { 0.62 } else { 0.60 })
    }

    fn faint(&self) -> Color {
        self.ink.alpha(if self.dark { 0.38 } else { 0.42 })
    }

    fn line(&self) -> Color {
        self.ink.alpha(if self.dark { 0.09 } else { 0.08 })
    }

    /// A group of rows on the panel's glass.
    fn group(&self) -> Color {
        if self.dark { Color::WHITE.alpha(0.055) } else { Color::WHITE.alpha(0.50) }
    }

    /// Something to press on glass.
    pub fn button(&self) -> Color {
        if self.dark { Color::WHITE.alpha(0.10) } else { Color::BLACK.alpha(0.06) }
    }

    pub fn hover(&self) -> Color {
        self.ink.alpha(0.06)
    }

    /// How tooltips look. They come up sooner than the system's, which are easy to miss. They don't
    /// fade: with the stage moving, Rune leaves the tooltip at the fade's first, see-through frame.
    pub fn help(&self) -> HelpLook {
        HelpLook::system(self.dark)
            .font(TextStyle::new(12.0, 400.0))
            .padding(10.0, 8.0)
            .radius(9.0)
            .max_width(Some(250.0))
            .margin(8.0)
            .delay(0.35)
            .skip_delay(0.4)
            .on_focus(true)
    }

    /// Glass over the 3D stage. The system's own material only sees what's behind the window, so
    /// this blurs what the window drew.
    fn glass(&self, e: El, radius: f32) -> El {
        let (fill, rim) = if self.dark {
            (Color::srgb(0x2a_2a2d).alpha(0.52), Color::WHITE.alpha(0.20))
        } else {
            (Color::WHITE.alpha(0.58), Color::WHITE.alpha(0.95))
        };
        e.radius(radius)
            .continuous_corners()
            .backdrop_blur(22.0)
            .fill(fill)
            .border_gradient(1.0, rim, rim.alpha(rim.a * 0.25))
            .shadow(6.0, 24.0, Color::BLACK.alpha(if self.dark { 0.34 } else { 0.12 }))
    }

    /// Glass for small text that can end up over the model, whatever the color of either: more
    /// solid, so the words always read.
    fn plate(&self, e: El, radius: f32) -> El {
        let fill = if self.dark { Color::srgb(0x2a_2a2d).alpha(0.80) } else { Color::WHITE.alpha(0.82) };
        self.glass(e, radius).fill(fill).shadow(2.0, 10.0, Color::BLACK.alpha(if self.dark { 0.30 } else { 0.14 }))
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let look = Look::new(s, s.prefs.dark(cx.system_dark()));
    if s.dark.replace(look.dark) != look.dark {
        s.draw_leaders();
    }
    s.still.set(cx.is_reduced_motion());
    let touring = s.welcome.is_some();
    if touring {
        // Return is for what has the focus before it's for the step's main button.
        cx.press_on_return();
    }
    cx.help_look(look.help());
    if let Some(size) = cx.layout_size("stage") {
        s.stage.set(size);
    }
    let tint = if look.dark { Color::srgb(0x12_1214).alpha(0.40) } else { Color::srgb(0xec_ecef).alpha(0.38) };
    row()
        .key("window")
        .w_full()
        .h_full()
        .fill(tint)
        .system_material(SystemMaterial::Glass)
        .children((s.scene.mood.value > 0.0 || touring).then(|| welcome::backdrop(s, &look)))
        .child(stage(s, &look))
        .children(s.panel_fits().then(|| panel(s, &look)))
        .child(el().key("titlebar").absolute(0.0, 0.0).w_full().h(TITLEBAR).window_drag())
        .children(if touring { welcome::view(s, &look) } else { s.arrived().then(|| gear(&look)) })
        // After the words, for Tab to get to those first.
        .children(s.spots.iter().filter(|_| touring).map(|spot| label(s, spot, &look)))
}

/// Opens Settings, from the stage's corner.
fn gear(look: &Look) -> El {
    look.glass(el().key("gear"), GEAR / 2.0)
        .pin(None, Some(MARGIN + 4.0), Some(PANEL + MARGIN * 2.0 + 4.0), None)
        .size(GEAR, GEAR)
        .center()
        .role("button")
        .label(tr("Settings"))
        .help(tr("Settings"))
        .help_keys(["⌘", ","])
        .focusable(true)
        .cursor(Cursor::Pointer)
        .on_press(crate::settings::open)
        .child(symbol("gearshape", 14.0, look.ink))
}

// ---- The stage ----

fn stage(s: &State, look: &Look) -> El {
    let cursor = if s.scene.hover.is_some() { Cursor::Pointer } else { Cursor::Grab };
    let scene = rune::effect(STAGE)
        .key("stage")
        .role("img")
        .label(tr(if s.exploring() {
            "Your headphones. Drag to turn them, press a part to use it."
        } else {
            "Your headphones. Drag to turn them."
        }))
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .cursor(cursor)
        .on_drag(|s: &mut State, drag, tx| s.drag(drag, tx))
        .on_pointer_move_local(|s: &mut State, event, tx| s.hover(event, tx))
        .on_hover_change(|s: &mut State, inside, _| {
            if !inside {
                s.leave();
            }
        })
        .on_magnify(|s: &mut State, pinch, _| {
            s.scene.zoom(1.0 + pinch.delta);
            true
        })
        .on_wheel(|s: &mut State, wheel, _| {
            s.scene.orbit(wheel.dx * 0.6, wheel.dy * 0.6);
            true
        });
    let leaders = el().key("leaders").absolute(0.0, 0.0).w_full().h_full().inert().live_shape(&s.leaders);
    let ours = s.welcome.is_none();
    el().key("stage-area")
        .grow(1.0)
        .h_full()
        .clip_soft(0.0)
        .child(scene)
        .child(leaders)
        .children(s.spots.iter().filter(|_| ours && s.arrived()).map(|spot| label(s, spot, look)))
        .children((ours && s.arrived()).then(|| identity(s, look)))
        .children(s.toast.as_ref().map(|(message, _)| toast(message, if ours { 0.0 } else { welcome::WORDS }, look)))
        .children((ours && s.arrived()).then(|| dock(s, look)))
}

/// The model's name and how it is, under the window's buttons.
fn identity(s: &State, look: &Look) -> El {
    let (title, detail) = match &s.status {
        Status::Connected(headset) => (headset.model.clone(), None),
        Status::Connecting(name) => (name.clone(), Some("Connecting…")),
        Status::Starting => (tr("Headphones").into(), Some("Looking…")),
        Status::Denied => (tr("Headphones").into(), Some("Bluetooth Is Off Limits")),
        Status::Off => (tr("Headphones").into(), Some("Bluetooth Is Off")),
        Status::Asking => (tr("Headphones").into(), Some("Waiting for Your Answer…")),
        Status::Unasked | Status::Waiting { .. } => (tr("Headphones").into(), Some("Not Connected")),
    };
    let detail = match (detail, s.headset()) {
        (_, Some(headset)) => vitals(headset, look),
        (detail, None) => row().child(text(detail.map_or("", tr)).font(BODY).color(look.soft())),
    };
    let plate = look
        .plate(el().key("title-plate"), 14.0)
        .pin(Some(-12.0), Some(-8.0), Some(-12.0), Some(-8.0))
        .live_opacity(&s.title_plate);
    col()
        .key("identity")
        .absolute(TITLE_AREA[0], TITLE_AREA[1])
        .gap(3.0)
        .inert()
        .child(plate)
        .child(text(title).key("model").font(TITLE).color(look.ink))
        .child(detail)
}

fn vitals(headset: &Headset, look: &Look) -> El {
    let mut parts = row().gap(6.0).items_center();
    let level = |battery: sony::Battery| {
        let name = match (battery.charging, battery.level) {
            (true, _) => "battery.100percent.bolt",
            (_, 88..) => "battery.100percent",
            (_, 63..) => "battery.75percent",
            (_, 38..) => "battery.50percent",
            (_, 13..) => "battery.25percent",
            _ => "battery.0percent",
        };
        let color = if battery.level <= 15 && !battery.charging { Color::srgb(0xff_453a) } else { look.soft() };
        (symbol(name, 14.0, color), format!("{}%", battery.level), color)
    };
    if let Some([left, right]) = headset.buds {
        for (name, bud) in [("L", left), ("R", right)] {
            let shown = bud.map_or("–".to_owned(), |bud| format!("{}%", bud.level));
            parts = parts.child(text(format!("{} {shown}", tr(name))).font(BODY).color(look.soft()));
        }
        if let Some(case) = headset.case {
            parts = parts.child(text(fill("Case {}%", case.level)).font(BODY).color(look.soft()));
        }
    } else if let Some(battery) = headset.battery {
        let (icon, percent, color) = level(battery);
        parts = parts.child(icon).child(text(percent).font(BODY).color(color));
    }
    if let Some(codec) = headset.codec {
        parts = parts.child(text("·").font(BODY).color(look.faint())).child(text(codec).font(BODY).color(look.soft()));
    }
    parts
}

/// A label pointing at a part of the model, as on a car's status screen.
fn label(s: &State, spot: &Spot, look: &Look) -> El {
    let action = spot.action;
    let (name, value) = match action {
        Action::Noise => {
            ("NC/AMBIENT", s.headset().and_then(|h| h.noise).map_or("", |noise| tr(short_name(noise.mode))).to_owned())
        }
        Action::Touch => ("Touch Panel", tr(if s.headset().and_then(|h| h.touch) == Some(true) { "On" } else { "Off" }).into()),
        Action::Cushion(side) => ("Cushion", tr(if s.scene.open == Some(side) { "Close" } else { "Open" }).into()),
        Action::Flat => ("Cups", tr(if s.scene.flat { "Unfold" } else { "Fold Flat" }).into()),
        Action::Power => ("Power Button", tr("Hold").into()),
        Action::Charge => ("USB-C", s.headset().and_then(Headset::charge).map(|b| format!("{}%", b.level)).unwrap_or_default()),
    };
    let name = tr(name);
    // It hangs from the end of its line, on the side away from the model's point.
    let tag = col().key("tag");
    let mut tag = if spot.reach[0] < 0.0 {
        tag.pin(None, Some(-TAG / 2.0), Some(0.0), None).items_end()
    } else {
        tag.pin(Some(0.0), Some(-TAG / 2.0), None, None)
    };
    // The fade goes on the glass itself: under a faded parent it would have nothing to blur.
    tag = look
        .plate(tag.h(TAG).px(10.0).justify_center(), 11.0)
        .live_opacity(&spot.opacity)
        .child(text(name).font(TINY).color(look.ink.alpha(0.72)))
        .child(text(value.clone()).font(HEADING).color(look.ink));
    if spot.shown && action != Action::Power {
        tag = tag
            .role("button")
            .label(format!("{name}, {value}"))
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut State| s.act(action));
    } else {
        tag = tag.inert();
    }
    el().key(format!("spot-{action:?}")).absolute(0.0, 0.0).size(0.0, 0.0).live_offset(&spot.at).child(tag)
}

fn short_name(mode: NoiseMode) -> &'static str {
    match mode {
        NoiseMode::Canceling => "Noise Canceling",
        NoiseMode::Wind => "Wind",
        NoiseMode::Ambient => "Ambient",
        NoiseMode::Off => "Off",
    }
}

fn toast(message: &str, left: f32, look: &Look) -> El {
    let pill = look
        .glass(row().key("toast").px(16.0).h(34.0).items_center(), 17.0)
        .transition(Transition::offset(0.0, -10.0).combined(Transition::opacity()))
        .child(text(message.to_owned()).font(HEADING).color(look.ink));
    row().key("toast-place").pin(Some(left), Some(TITLEBAR + 6.0), Some(0.0), None).justify_center().inert().child(pill)
}

// ---- The noise control dock ----

fn dock(s: &State, look: &Look) -> El {
    let place = |content: El| row().key("dock-place").pin(Some(0.0), None, Some(0.0), Some(18.0)).justify_center().child(content);
    let Some(headset) = s.headset() else { return place(reach_out(s, look)) };
    let Some(noise) = headset.noise else { return place(el().key("dock-empty")) };
    const SEGMENT: f32 = 92.0;
    let modes = headset.noise_modes();
    let at = modes.iter().position(|mode| *mode == noise.mode).unwrap_or(0);
    let pill = el()
        .key("dock-pill")
        .absolute(at as f32 * SEGMENT, 0.0)
        .size(SEGMENT, 54.0)
        .radius(20.0)
        .continuous_corners()
        .fill(if look.dark { Color::WHITE.alpha(0.16) } else { Color::WHITE.alpha(0.92) })
        .shadow(1.0, 6.0, Color::BLACK.alpha(0.12));
    let segments = modes.iter().map(|&mode| {
        let chosen = mode == noise.mode;
        let color = if chosen { look.accent } else { look.soft() };
        let (icon, name) = match mode {
            NoiseMode::Canceling => ("person.and.background.dotted", "Canceling"),
            NoiseMode::Wind => ("wind", "Wind"),
            NoiseMode::Ambient => ("ear.and.waveform", "Ambient"),
            NoiseMode::Off => ("circle.slash", "Off"),
        };
        col()
            .key(format!("mode-{mode:?}"))
            .role("radio")
            .label(tr(mode_name(mode)))
            .help(about(mode_name(mode)).unwrap_or_default())
            .checked(chosen)
            .focusable(true)
            .size(SEGMENT, 54.0)
            .center()
            .gap(3.0)
            .radius(20.0)
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut State| s.set_mode(mode))
            .child(el().h(20.0).center().child(symbol(icon, 15.0, color)))
            .child(text(tr(name)).font(SMALL).color(if chosen { look.ink } else { look.soft() }))
    });
    let bar = row().key("modes").role("radiogroup").label(tr("Noise Control")).child(pill).children(segments);
    let ambient = (noise.mode == NoiseMode::Ambient).then(|| {
        let (min, max) = (headset.ambient_min(), headset.ambient_max);
        let slider = Slider::new("ambient", f32::from(noise.level))
            .range(f32::from(min)..=f32::from(max))
            .step(1.0)
            .label(tr("Ambient Sound Level"))
            .hide_label()
            .fill()
            .width(modes.len() as f32 * SEGMENT - 176.0)
            .on_change(|s: &mut State, value: f32, _| s.change_noise(|noise| noise.level = value.round() as u8))
            .build(&look.kit);
        let voice = row()
            .key("voice")
            .role("switch")
            .label(tr("Focus on Voice"))
            .help(about("Focus on Voice").unwrap_or_default())
            .checked(noise.voice)
            .focusable(true)
            .h(26.0)
            .px(10.0)
            .gap(5.0)
            .items_center()
            .radius(13.0)
            .fill(if noise.voice { look.accent.alpha(0.22) } else { look.button() })
            .hover(look.hover())
            .cursor(Cursor::Pointer)
            .on_press(|s: &mut State| s.change_noise(|noise| noise.voice = !noise.voice))
            .child(symbol("person.wave.2", 11.0, if noise.voice { look.accent } else { look.soft() }))
            .child(text(tr("Voice")).font(SMALL).color(look.ink));
        row()
            .key("ambient-row")
            .h(40.0)
            .px(12.0)
            .gap(10.0)
            .items_center()
            .transition(Transition::opacity())
            .child(symbol("speaker.wave.1", 12.0, look.soft()))
            .child(slider)
            .child(text(noise.level.to_string()).font(HEADING).color(look.ink).w(20.0))
            .child(voice)
    });
    let content = col().padding(5.0).children(ambient).child(bar);
    place(look.glass(content.key("dock"), 25.0).motion(motion::SNAPPY).clip_soft(0.0))
}

/// What to do while nothing is connected.
fn reach_out(s: &State, look: &Look) -> El {
    let pill = |key: &str, icon, label: String| {
        look.glass(row().key(key.to_owned()).h(44.0).px(18.0).gap(9.0).items_center(), 22.0)
            .child(symbol(icon, 14.0, look.accent))
            .child(text(label).font(HEADING).color(look.ink))
    };
    let hint = |hint: String| text(hint).key("hint").font(BODY).color(look.soft());
    match &s.status {
        Status::Unasked => col()
            .key("unasked")
            .items_center()
            .gap(10.0)
            .child(hint(tr("Oto reaches your headphones over Bluetooth. macOS asks you to allow it.").into()))
            .child(
                pill("ask", "headphones", tr("Connect Your Headphones").into())
                    .role("button")
                    .label(tr("Connect Your Headphones"))
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .on_press(State::ask),
            ),
        Status::Denied => pill("allow", "hand.raised", tr("Allow Bluetooth in System Settings").into())
            .role("button")
            .label(tr("Allow Bluetooth in System Settings"))
            .focusable(true)
            .cursor(Cursor::Pointer)
            .on_press(|_: &mut State, tx: &mut Tx| {
                // Nothing to fall back to: the label already says where to go.
                tx.open_url(PRIVACY).ok();
            }),
        Status::Off => col().key("off").items_center().gap(10.0).child(hint(tr("Turn on Bluetooth on your Mac").into())).child(
            pill("turn-on", "gearshape", tr("Open Bluetooth Settings").into())
                .role("button")
                .label(tr("Open Bluetooth Settings"))
                .focusable(true)
                .cursor(Cursor::Pointer)
                .on_press(|_: &mut State, tx: &mut Tx| {
                    // Nothing to fall back to: the hint already says what to do.
                    tx.open_url(PAIRING).ok();
                }),
        ),
        Status::Waiting { paired, failed } => {
            let buttons = paired.iter().map(|device| {
                let address = device.address.clone();
                let label = if failed.as_ref() == Some(&device.name) {
                    fill("Try {} Again", &device.name)
                } else {
                    fill("Connect {}", &device.name)
                };
                pill(&format!("connect-{address}"), "headphones", label.clone())
                    .role("button")
                    .label(label)
                    .focusable(true)
                    .cursor(Cursor::Pointer)
                    .on_press(move |s: &mut State| s.request(Request::Connect(address.clone())))
            });
            let words = match (paired.is_empty(), failed) {
                (_, Some(name)) => Some(fill("{} didn't answer. Are they on?", name)),
                (true, None) => Some(tr("Pair your headphones in Bluetooth settings first").to_owned()),
                _ => None,
            };
            col().key("waiting").items_center().gap(10.0).children(words.map(hint)).child(row().gap(10.0).children(buttons))
        }
        Status::Connecting(name) => pill("connecting", "antenna.radiowaves.left.and.right", fill("Connecting to {}…", name)),
        Status::Starting | Status::Asking | Status::Connected(_) => el().key("nothing"),
    }
}

// ---- The panel ----

fn panel(s: &State, look: &Look) -> El {
    let content = match s.headset() {
        Some(headset) => col()
            .key("settings")
            .w_full()
            .padding(12.0)
            .pt(18.0)
            .gap(20.0)
            .children(sound(headset, look))
            .children(playback(headset, look))
            .children(controls(headset, look))
            .children(system(s, headset, look)),
        None => empty(look),
    };
    let fill = if look.dark { Color::WHITE.alpha(0.035) } else { Color::WHITE.alpha(0.22) };
    let glass = col()
        .key("panel")
        .w(PANEL)
        .grow(1.0)
        .min_h(0.0)
        .radius(20.0)
        .continuous_corners()
        .fill(fill)
        .system_material(SystemMaterial::Glass)
        .child(
            col()
                .key("panel-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .radius(20.0)
                .clip_rounded(20.0)
                .scroll(ScrollSpec::default())
                .child(content),
        );
    // It comes in once the stage has made room, on the way from the welcome.
    let here = s.welcome.is_none() && s.arrived();
    let glass = here.then(|| glass.transition(Transition::opacity()));
    col().key("panel-place").w(PANEL + MARGIN).h_full().py(MARGIN).pr(MARGIN).children(glass)
}

fn empty(look: &Look) -> El {
    let hint = |icon, title: &str, detail: &str| {
        row().gap(12.0).child(el().w(24.0).center().child(symbol(icon, 16.0, look.accent))).child(
            col()
                .grow(1.0)
                .gap(2.0)
                .child(text(tr(title).to_owned()).font(HEADING).color(look.ink))
                .child(text(tr(detail).to_owned()).w_full().wrap().font(BODY).color(look.soft())),
        )
    };
    col()
        .key("empty")
        .w_full()
        .padding(24.0)
        .pt(30.0)
        .gap(22.0)
        .child(hint("power", "Turn them on", "Your settings show up here as soon as the headphones connect to this Mac."))
        .child(hint("rotate.3d", "Take a look around", "Drag to turn the model. Pinch to get closer."))
        .child(hint(
            "hand.tap",
            "Press the parts",
            "Open a cushion, fold the cups, or use the buttons and the touch panel as on the real thing.",
        ))
}

/// A titled group. As in the rows below, the names come in English.
pub fn section(key: &str, title: &str, rows: Vec<El>, look: &Look) -> Option<El> {
    if rows.is_empty() {
        return None;
    }
    let count = rows.len();
    let rows = rows.into_iter().enumerate().flat_map(|(i, row)| {
        let line = (i + 1 < count).then(|| el().h(1.0).ml(12.0).w_full().fill(look.line()));
        std::iter::once(row).chain(line)
    });
    Some(
        col()
            .key(format!("section-{key}"))
            .w_full()
            .gap(7.0)
            .child(text(tr(title).to_owned()).font(HEADING).color(look.soft()).px(12.0))
            .child(col().w_full().radius(14.0).continuous_corners().clip_rounded(14.0).fill(look.group()).children(rows)),
    )
}

pub fn setting(name: &str, control: El, look: &Look) -> El {
    let help = about(name).map(|help| {
        let (pressed, left, blurred) = (name.to_owned(), name.to_owned(), name.to_owned());
        el().key(format!("about-{name}"))
            .role("button")
            .label(fill("About {}", tr(name)))
            .help(help)
            // A press hides a tooltip, but here it's a way to ask for it.
            .help_open(look.explained.as_deref() == Some(name))
            .on_press(move |s: &mut State| s.explain(&pressed))
            .on_hover_change(move |s: &mut State, inside, _| {
                if !inside {
                    s.stop_explaining(&left);
                }
            })
            .on_focus_change(move |s: &mut State, focused, _| {
                if !focused {
                    s.stop_explaining(&blurred);
                }
            })
            .focusable(true)
            .size(20.0, 24.0)
            .center()
            .radius(6.0)
            .child(symbol("info.circle", 11.0, look.faint()))
    });
    let name = row().grow(1.0).gap(3.0).items_center().child(text(tr(name).to_owned()).font(BODY).color(look.ink)).children(help);
    row().w_full().min_h(38.0).px(12.0).gap(10.0).items_center().child(name).child(control)
}

fn toggle(name: &str, on: bool, command: fn(bool) -> Command, look: &Look) -> El {
    switch(name, on, move |s| s.send(command(!on)), look)
}

pub fn switch(name: &str, on: bool, flip: impl Fn(&mut State) + 'static, look: &Look) -> El {
    let switch = Switch::new(on)
        .key(format!("toggle-{name}"))
        .label(tr(name))
        .hide_label()
        .track_on_color(look.accent)
        .on_toggle(flip)
        .build(&look.kit);
    setting(name, switch, look)
}

fn picker(name: &str, id: u8, shown: &str, choices: &'static [(u8, &'static str)], command: fn(u8) -> Command, look: &Look) -> El {
    dropdown(name, id, shown, choices, move |s, id, _| s.send(command(id)), look)
}

/// A native pop-up menu button.
pub fn dropdown<T: Copy + PartialEq + 'static>(
    name: &str,
    now: T,
    shown: &str,
    choices: &'static [(T, &'static str)],
    pick: impl Fn(&mut State, T, &mut Tx) + 'static,
    look: &Look,
) -> El {
    let key = format!("picker-{name}");
    let anchor = key.clone();
    let shown = tr(shown);
    let pick = Rc::new(pick);
    let button = row()
        .key(key)
        .role("combobox")
        .label(format!("{}, {shown}", tr(name)))
        .focusable(true)
        .h(24.0)
        .pl(9.0)
        .pr(6.0)
        .gap(5.0)
        .items_center()
        .radius(7.0)
        .hover(look.hover())
        .on_press(move |_: &mut State, tx: &mut Tx| {
            // The menu knows each choice by its place in the list.
            let at = choices.iter().position(|choice| choice.0 == now).map_or_else(String::new, |at| at.to_string());
            let menu = PopupMenu::picker(choices.iter().enumerate().map(|(i, choice)| (i.to_string(), tr(choice.1))), &at);
            let pick = pick.clone();
            tx.popup_menu(menu, anchor.as_str(), move |s: &mut State, picked, tx| {
                if let Some(choice) = picked.and_then(|at| choices.get(at.parse::<usize>().ok()?)) {
                    pick(s, choice.0, tx);
                }
            });
        })
        .child(text(shown.to_owned()).font(BODY).color(look.soft()))
        .child(symbol("chevron.up.chevron.down", 9.0, look.soft()));
    setting(name, button, look)
}

fn named(choices: &[(u8, &'static str)], id: u8) -> &'static str {
    choices.iter().find(|choice| choice.0 == id).map_or("Other", |choice| choice.1)
}

fn sound(headset: &Headset, look: &Look) -> Vec<El> {
    let blocked = headset.effects_blocked();
    let mut rows = Vec::new();
    if let Some(equalizer) = headset.equalizer {
        rows.push(picker("Preset", equalizer.preset, sony::preset_name(equalizer.preset), &sony::PRESETS, Command::Preset, look));
        rows.push(sliders(equalizer.bands, look));
    }
    if let Some(id) = headset.surround {
        rows.push(picker("Surround", id, named(&sony::SURROUND, id), &sony::SURROUND, Command::Surround, look));
    }
    if let Some(id) = headset.position {
        rows.push(picker("Sound Position", id, named(&sony::SOUND_POSITION, id), &sony::SOUND_POSITION, Command::Position, look));
    }
    if blocked && !rows.is_empty() {
        // These need the headset's processor, which LDAC keeps busy.
        rows = vec![
            col()
                .w_full()
                .padding(12.0)
                .gap(10.0)
                .child(
                    text(tr(
                        "The equalizer and surround don't work over LDAC. A stable connection brings them back, at a lower bit rate.",
                    ))
                        .w_full()
                        .wrap()
                        .font(BODY)
                        .color(look.soft()),
                )
                .child(
                    push_button("stable", "Use Stable Connection", look)
                        .self_start()
                        .on_press(|s: &mut State| s.send(Command::Quality(false))),
                ),
        ];
    }
    let effects = section("equalizer", "Equalizer", rows, look);
    let mut rows = Vec::new();
    if let Some(on) = headset.dsee {
        rows.push(toggle(headset.dsee_name(), on, Command::Dsee, look));
    }
    if let Some(quality) = headset.quality {
        let id = u8::from(quality);
        rows.push(picker("Prioritize", id, named(&sony::PRIORITY, id), &sony::PRIORITY, |id| Command::Quality(id == 1), look));
    }
    effects.into_iter().chain(section("quality", "Quality", rows, look)).collect()
}

/// The equalizer's bands, with the curve they make.
fn sliders(bands: Bands, look: &Look) -> El {
    const HEIGHT: f32 = 118.0;
    const KNOB: f32 = 14.0;
    let (values, labels, limit) = (bands.values(), bands.labels(), f32::from(bands.limit()));
    let width = PANEL - MARGIN - 24.0 - 24.0;
    let step = width / values.len() as f32;
    let height = move |value: i8| KNOB / 2.0 + (1.0 - (f32::from(value) / limit + 1.0) / 2.0) * (HEIGHT - KNOB);
    let points: Vec<[f32; 2]> = values.iter().enumerate().map(|(i, &value)| [(i as f32 + 0.5) * step, height(value)]).collect();
    // Clear Bass is a control of its own, not a band on the curve.
    let curve = smooth(if matches!(bands, Bands::Five { .. }) { &points[1..] } else { &points });
    let mut under = curve.clone();
    under.extend([[curve[curve.len() - 1][0], HEIGHT], [curve[0][0], HEIGHT]]);
    let shape = Shape::new()
        .fill_gradient(under, ShapeGradient::vertical(look.accent.alpha(0.26), look.accent.alpha(0.0)))
        .stroke(vec![[0.0, HEIGHT / 2.0], [width, HEIGHT / 2.0]], 1.0, look.line())
        .stroke(curve, 1.5, look.accent.alpha(0.55))
        .view_box(width, HEIGHT);
    let columns = values.iter().zip(labels).enumerate().map(|(i, (&value, &label))| {
        let set = Rc::new(move |s: &mut State, value: i8| {
            let now = s.headset().and_then(|headset| headset.equalizer).map(|equalizer| equalizer.bands);
            if let Some(bands) = now.filter(|bands| bands.values().get(i) != Some(&value)) {
                s.send(Command::Bands(bands.with(i, value)));
            }
        });
        let (drag, keys) = (set.clone(), set);
        let track = el().absolute(step / 2.0 - 1.5, KNOB / 2.0).size(3.0, HEIGHT - KNOB).radius(1.5).fill(look.ink.alpha(0.10));
        let knob = el()
            .key(format!("knob-{i}"))
            .absolute((step - KNOB) / 2.0, height(value) - KNOB / 2.0)
            .size(KNOB, KNOB)
            .radius(KNOB / 2.0)
            .fill(Color::WHITE)
            .border(0.5, Color::BLACK.alpha(0.10))
            .shadow(1.0, 4.0, Color::BLACK.alpha(0.30));
        let slot = el()
            .key(format!("band-{i}"))
            .role("slider")
            .label(if label == "Bass" { tr("Clear Bass").to_owned() } else { format!("{} hertz", tr(label)) })
            .range_value(f64::from(value), f64::from(-limit), f64::from(limit))
            .focusable(true)
            .size(step, HEIGHT)
            .radius(8.0)
            .cursor(Cursor::Pointer)
            .on_drag(move |s: &mut State, d, _| {
                let share = 1.0 - ((d.y - KNOB / 2.0) / (HEIGHT - KNOB)).clamp(0.0, 1.0);
                // A double click goes back to the middle.
                let value = if d.clicks == 2 { 0 } else { ((share * 2.0 - 1.0) * limit).round() as i8 };
                drag(s, value);
            })
            .on_key(move |s: &mut State, event, _| {
                let by = match event.key {
                    Key::Up | Key::Right => 1,
                    Key::Down | Key::Left => -1,
                    _ => return false,
                };
                keys(s, (value + by).clamp(-limit as i8, limit as i8));
                true
            })
            .child(track)
            .child(knob);
        col()
            .items_center()
            .gap(5.0)
            .child(text(signed(value)).font(TINY).color(if value == 0 { look.faint() } else { look.accent }))
            .child(slot)
            .child(text(tr(label)).font(TINY).color(look.soft()))
    });
    let plot = canvas(shape).key("curve").absolute(12.0, 12.0 + 13.0 + 5.0).size(width, HEIGHT).inert();
    el().w_full().padding(12.0).child(plot).child(row().motion(motion::SNAPPY).children(columns))
}

fn signed(value: i8) -> String {
    if value > 0 { format!("+{value}") } else { value.to_string().replace('-', "−") }
}

/// A curve through every point, without overshooting between them.
fn smooth(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut curve = Vec::with_capacity(points.len() * 12);
    for pair in points.windows(2) {
        for i in 0..12 {
            let t = i as f32 / 12.0;
            let ease = t * t * (3.0 - 2.0 * t);
            curve.push([pair[0][0] + (pair[1][0] - pair[0][0]) * t, pair[0][1] + (pair[1][1] - pair[0][1]) * ease]);
        }
    }
    curve.extend(points.last());
    curve
}

fn playback(headset: &Headset, look: &Look) -> Option<El> {
    let volume = headset.volume?;
    let playing = headset.playing.unwrap_or(false);
    let transport = |key: &str, icon, label: &str, size, command: Command| {
        el().key(key.to_owned())
            .role("button")
            .label(tr(label).to_owned())
            .focusable(true)
            .size(40.0, 32.0)
            .center()
            .radius(10.0)
            .hover(look.hover())
            .cursor(Cursor::Pointer)
            .on_press(move |s: &mut State| s.send(command))
            .child(symbol(icon, size, look.ink))
    };
    let toggle = if playing { ("pause.fill", "Pause", Command::Pause) } else { ("play.fill", "Play", Command::Play) };
    let buttons = row()
        .w_full()
        .h(44.0)
        .center()
        .gap(14.0)
        .child(transport("previous", "backward.fill", "Previous Track", 14.0, Command::Previous))
        .child(transport("play", toggle.0, toggle.1, 19.0, toggle.2))
        .child(transport("next", "forward.fill", "Next Track", 14.0, Command::Next));
    let slider = Slider::new("volume", f32::from(volume))
        .range(0.0..=30.0)
        .step(1.0)
        .label(tr("Volume"))
        .hide_label()
        .fill()
        .width(PANEL - MARGIN - 24.0 - 24.0 - 56.0)
        .on_change(|s: &mut State, value: f32, _| s.send(Command::Volume(value.round() as u8)))
        .build(&look.kit);
    let level = row()
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(10.0)
        .center()
        .child(symbol("speaker.fill", 11.0, look.soft()))
        .child(slider)
        .child(symbol("speaker.wave.3.fill", 11.0, look.soft()));
    section("playback", "Playback", vec![buttons, level], look)
}

fn controls(headset: &Headset, look: &Look) -> Option<El> {
    let mut rows = Vec::new();
    if let Some(on) = headset.speak_to_chat {
        rows.push(toggle("Speak-to-Chat", on, Command::SpeakToChat, look));
    }
    if let Some(on) = headset.touch {
        rows.push(toggle("Touch Panel", on, Command::Touch, look));
    }
    if let Some(on) = headset.wear_pause {
        rows.push(toggle("Pause When Taken Off", on, Command::WearPause, look));
    }
    if let Some(id) = headset.button {
        let choices = headset.button_choices();
        rows.push(picker("NC/AMBIENT Button", id, named(choices, id), choices, Command::Button, look));
    }
    section("controls", "Controls", rows, look)
}

fn system(s: &State, headset: &Headset, look: &Look) -> Option<El> {
    let mut rows = Vec::new();
    if let Some(state) = headset.optimizer {
        let running = s.optimizing();
        let button = push_button("optimize", optimizer_label(state), look)
            .on_press(move |s: &mut State| s.send(Command::Optimize(!running)));
        rows.push(setting("NC Optimizer", button, look));
    }
    if let Some(on) = headset.voice_guidance {
        rows.push(toggle("Voice Guidance", on, Command::VoiceGuidance, look));
    }
    if let Some(id) = headset.power_off {
        let choices = headset.power_off_choices();
        rows.push(picker("Turn Off", id, named(choices, id), choices, Command::PowerOffAfter, look));
    }
    if let Some(version) = &headset.firmware {
        let shown = if headset.firmware_is_final() { fill("{}, the latest", version) } else { version.clone() };
        rows.push(setting("Firmware", text(shown).font(BODY).color(look.soft()), look));
    }
    section("system", "System", rows, look)
}

pub fn optimizer_label(state: Optimizer) -> &'static str {
    match state {
        Optimizer::Idle => "Start",
        Optimizer::MeasuringFit => "Measuring Fit…",
        Optimizer::MeasuringPressure => "Measuring Pressure…",
        Optimizer::Finishing => "Finishing…",
    }
}

pub fn push_button(key: &str, label: &str, look: &Look) -> El {
    let label = tr(label);
    row()
        .key(key.to_owned())
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .h(26.0)
        .px(12.0)
        .center()
        .radius(13.0)
        .fill(look.button())
        .hover(look.hover())
        .cursor(Cursor::Pointer)
        .child(text(label.to_owned()).font(TextStyle::new(12.0, 500.0)).color(look.ink))
}

#[cfg(test)]
mod tests {
    use rune::{Env, Runtime};

    use super::*;
    use crate::demo;

    /// What the elements of the window say on a scene.
    fn labels(scene: &str) -> Vec<String> {
        let mut state = State::default();
        demo::SCENES.iter().find(|(name, _)| *name == scene).expect("a known scene").1(&mut state);
        let mut window = Runtime::new(state, view, WINDOW, Env::default());
        window.frame(0.0);
        window.elements().iter().filter_map(|element| element.label.clone().map(|label| label.to_string())).collect()
    }

    #[test]
    fn the_dock_says_what_stands_in_the_way() {
        for (scene, button) in [
            ("unasked", "Connect Your Headphones"),
            ("denied", "Allow Bluetooth in System Settings"),
            ("off", "Open Bluetooth Settings"),
            ("waiting", "Connect WH-1000XM3"),
            ("failed", "Try WH-1000XM3 Again"),
        ] {
            assert!(labels(scene).iter().any(|label| label == button), "{scene}");
        }
    }
}
