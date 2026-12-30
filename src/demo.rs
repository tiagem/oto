//! States to look at without a headset, for snapshots: `oto --snap out.png --scene hero`.

use crate::app::{Action, State};
use crate::bluetooth::{Event, Paired};
use crate::model::Side;
use crate::protocol::{Bands, Battery, Dialect, Equalizer, Finish, Headset, Noise, NoiseMode, NoiseShape, Optimizer};
use crate::scene::View;
use crate::shade::Shade;
use crate::welcome::Step;

type Scene = (&'static str, fn(&mut State));

fn xm3() -> Headset {
    Headset {
        firmware: Some("4.5.2".into()),
        color: Some(Finish(0x01)),
        battery: Some(Battery { level: 82, charging: false }),
        codec: Some("AAC"),
        noise: Some(Noise { mode: NoiseMode::Canceling, level: 12, voice: false, shape: NoiseShape::Wind }),
        equalizer: Some(Equalizer { preset: 0xa0, bands: Bands::Five { bass: 3, bands: [4, 1, -2, 2, 5] } }),
        dsee: Some(true),
        surround: Some(0x00),
        position: Some(0x00),
        quality: Some(false),
        power_off: Some(0x01),
        button: Some(0x00),
        touch: Some(true),
        voice_guidance: Some(true),
        volume: Some(17),
        playing: Some(true),
        optimizer: Some(Optimizer::Idle),
        ..Headset::new("WH-1000XM3", Dialect::V1)
    }
}

fn middle_pair(model: &str, dialect: Dialect, color: Finish) -> Headset {
    Headset {
        color: Some(color),
        battery: Some(Battery { level: 76, charging: false }),
        codec: Some("AAC"),
        noise: Some(Noise { mode: NoiseMode::Canceling, level: 12, voice: false, shape: NoiseShape::Plain }),
        equalizer: xm3().equalizer,
        dsee: Some(true),
        quality: Some(false),
        speak_to_chat: Some(false),
        wear_pause: Some(true),
        touch: Some(true),
        volume: Some(17),
        ..Headset::new(model, dialect)
    }
}

fn xm6() -> Headset {
    let shape = NoiseShape::Adaptive { auto: 0, sensitivity: 0 };
    Headset {
        firmware: Some("3.1.5".into()),
        color: Some(Finish(0x03)),
        battery: Some(Battery { level: 64, charging: true }),
        codec: Some("LDAC"),
        noise: Some(Noise { mode: NoiseMode::Ambient, level: 14, voice: true, shape }),
        equalizer: Some(Equalizer { preset: 0x16, bands: Bands::Ten([5, 4, 3, 1, 0, 0, 1, 2, 1, 0]) }),
        dsee: Some(true),
        quality: Some(true),
        speak_to_chat: Some(false),
        wear_pause: Some(true),
        power_off: Some(0x10),
        button: Some(0x02),
        touch: Some(true),
        volume: Some(12),
        ..Headset::new("WH-1000XM6", Dialect::V2)
    }
}

fn show(s: &mut State, headset: Headset) {
    s.hear(Event::State(Box::new(headset)));
    settle(s);
}

fn settle(s: &mut State) {
    s.toast = None;
    s.scene.settle();
    s.place_labels(1.0);
}

/// The welcome at `step`, with the link having said `event`.
fn welcome(s: &mut State, step: Step, event: Event) {
    s.stage.set([crate::ui::WINDOW.0, crate::ui::WINDOW.1]);
    s.hear(event);
    s.welcome_from(step);
    settle(s);
}

/// What the link says when connecting doesn't work.
fn fail(s: &mut State) {
    let waiting = Event::Waiting(vec![pair()]);
    for event in [waiting.clone(), Event::Connecting(pair().name), Event::Failed(pair().name), waiting] {
        s.hear(event);
    }
}

fn pair() -> Paired {
    Paired { name: "WH-1000XM3".into(), address: "00-00-00-00-00-00".into() }
}

pub const SCENES: &[Scene] = &[
    ("hero", |s| show(s, xm3())),
    ("ambient", |s| {
        show(s, xm3());
        s.set_mode(NoiseMode::Ambient);
        settle(s);
    }),
    ("open", |s| {
        show(s, xm3());
        s.act(Action::Cushion(Side::Right));
        settle(s);
    }),
    ("flat", |s| {
        show(s, xm3());
        s.act(Action::Flat);
        settle(s);
    }),
    ("buttons", |s| {
        show(s, xm3());
        s.scene.look(View::Buttons);
        settle(s);
    }),
    ("port", |s| {
        show(s, xm3());
        s.scene.look(View::Port);
        settle(s);
    }),
    ("right", |s| {
        show(s, xm3());
        s.scene.look(View::Right);
        settle(s);
    }),
    ("ldac", |s| show(s, Headset { codec: Some("LDAC"), quality: Some(true), ..xm3() })),
    ("xm3", |s| show(s, xm3())),
    ("xm4", |s| show(s, middle_pair("WH-1000XM4", Dialect::V1, Finish(0x03)))),
    ("xm5", |s| show(s, middle_pair("WH-1000XM5", Dialect::V2, Finish(0x05)))),
    ("xm6", |s| show(s, xm6())),
    // Look at it with `--window settings`.
    ("settings", |s| {
        show(s, xm3());
        s.login = Some(false);
        s.prefer(|prefs| prefs.shade = Some(Shade::Blue));
        settle(s);
        rune::scene_window(crate::settings::window());
    }),
    ("waiting", |s| {
        s.hear(Event::Waiting(vec![pair()]));
        settle(s);
    }),
    ("failed", |s| {
        fail(s);
        settle(s);
    }),
    ("off", |s| {
        s.hear(Event::Off);
        settle(s);
    }),
    ("denied", |s| {
        s.hear(Event::Denied);
        settle(s);
    }),
    ("unasked", |s| {
        s.hear(Event::Unasked);
        settle(s);
    }),
    ("welcome", |s| welcome(s, Step::Hello, Event::Unasked)),
    ("welcome-bluetooth", |s| welcome(s, Step::Bluetooth, Event::Unasked)),
    ("welcome-asking", |s| {
        welcome(s, Step::Bluetooth, Event::Unasked);
        s.ask();
    }),
    ("welcome-off", |s| welcome(s, Step::Bluetooth, Event::Off)),
    ("welcome-denied", |s| welcome(s, Step::Bluetooth, Event::Denied)),
    ("welcome-connect", |s| welcome(s, Step::Connect, Event::Waiting(vec![pair()]))),
    ("welcome-failed", |s| {
        welcome(s, Step::Connect, Event::Waiting(vec![pair()]));
        fail(s);
    }),
    ("welcome-pair", |s| welcome(s, Step::Connect, Event::Waiting(vec![]))),
    ("welcome-connecting", |s| welcome(s, Step::Connect, Event::Connecting(pair().name))),
    ("welcome-explore", |s| welcome(s, Step::Explore, Event::State(Box::new(xm3())))),
    ("welcome-alone", |s| welcome(s, Step::Explore, Event::Waiting(vec![pair()]))),
];
