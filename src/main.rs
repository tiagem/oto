//! Oto: a native Mac app for Sony headphones, with a live 3D model of them.

mod app;
mod bluetooth;
mod demo;
mod help;
mod language;
mod menus;
mod model;
mod portuguese;
mod prefs;
mod protocol;
mod render;
mod scene;
mod scripting;
mod settings;
mod shade;
mod symbols;
mod tray;
mod ui;
mod welcome;

use app::State;
use objc2_app_kit::NSWorkspace;
use prefs::Prefs;
use rune::{App, AppSpec, Titlebar};

fn main() {
    let spec = AppSpec {
        min_size: Some((900.0, 620.0)),
        families: ("system-ui", "ui-monospace"),
        poll: Some(|s: &mut State, now, tx| s.tick(now, tx)),
        scenes: demo::SCENES,
        on_key: Some(|s: &mut State, event, tx| s.welcome_key(event, tx)),
        ..AppSpec::new("Oto", ui::WINDOW, State::default, ui::view)
    };
    let mut app = App::new(spec)
        .compositor(render::Stage::default())
        .transparent(true)
        .titlebar(Titlebar::new(ui::TITLEBAR))
        // The menu bar item stays when the window closes.
        .keep_running()
        // With only the menu bar item left there's nothing to draw.
        .release_gpu_when_closed();
    // Before anything is named or drawn, so it isn't in the wrong language or colors at first.
    let prefs = if rune::is_headless() { Prefs::default() } else { Prefs::load() };
    language::adopt(prefs.language);
    for item in menus::items() {
        app = app.menu_item(item);
    }
    let handle = app.handle();
    // A scene stands in for the headset (`--scene hero`), and a snapshot needs none.
    let live = !rune::is_headless() && !std::env::args().any(|arg| arg == "--scene");
    // Doesn't wait for the window, which takes longer to come up than the headset to answer.
    let mut link = live.then(|| {
        let app = handle.clone();
        bluetooth::start(move |event| app.update(move |s, _| s.hear(event)))
    });
    if !rune::is_headless() {
        handle.set_color_scheme(prefs.theme);
    }
    if live {
        // Before the window opens, so a first launch doesn't open on the app.
        let still = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion();
        app = app.init(move || State::launch(prefs, prefs.welcome.start(bluetooth::asked), still));
    }
    scripting::start(handle.clone());
    let mut started = false;
    app.on_ready(move |_| {
        // Once per launch, not per window; and never for a snapshot.
        if std::mem::replace(&mut started, true) || rune::is_headless() {
            return;
        }
        let (app, link) = (handle.clone(), link.take());
        handle.update(move |s, _| s.attach(app, link));
    })
    .run();
}
