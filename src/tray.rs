//! The menu bar item: the battery at a glance, and noise control without opening the window.

use rune::{AppHandle, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};

use crate::app::{State, mode_name};
use crate::language::{self, Language, tr};
use crate::protocol::{Headset, NoiseMode};
use crate::symbols;

pub struct MenuBar {
    tray: Tray,
    /// What it shows, to leave the system alone while nothing changed.
    shown: Option<Shown>,
}

#[derive(PartialEq)]
struct Shown {
    title: String,
    /// The modes, and which is on.
    modes: Vec<(NoiseMode, bool)>,
    language: Language,
}

impl MenuBar {
    /// None if the menu bar won't have it, which leaves the window.
    pub fn new(app: AppHandle<State>) -> Option<MenuBar> {
        let (width, height, rgba) = symbols::bitmap("headphones", 16.0)?;
        let spec = TraySpec::new("oto", "Oto", TrayIcon::rgba(width, height, rgba).template(true))
            .menu(menu(&[]))
            .menu_on_primary_click(true);
        let tray = Tray::new(spec, move |event| {
            let TrayEvent::Menu(id) = event else { return };
            match id.as_str() {
                "open" => app.open(),
                "quit" => app.request_quit(),
                id => {
                    if let Some(mode) = MODES.into_iter().find(|mode| mode_name(*mode) == id) {
                        app.update(move |s, _| s.set_mode(mode));
                    }
                }
            }
        })
        .ok()?;
        Some(MenuBar { tray, shown: None })
    }

    pub fn show(&mut self, headset: Option<&Headset>, percentage: bool) {
        let title = headset
            .filter(|_| percentage)
            .and_then(Headset::charge)
            .map_or_else(String::new, |battery| format!("{}%", battery.level));
        let modes = headset.map_or_else(Vec::new, |headset| {
            let now = headset.noise.map(|noise| noise.mode);
            headset.noise_modes().iter().map(|mode| (*mode, now == Some(*mode))).collect()
        });
        let next = Some(Shown { title, modes, language: language::current() });
        if self.shown == next {
            return;
        }
        if let Some(Shown { title, modes, .. }) = &next {
            self.tray.set_title(title.clone());
            self.tray.set_menu(menu(modes));
        }
        self.shown = next;
    }
}

const MODES: [NoiseMode; 4] = [NoiseMode::Canceling, NoiseMode::Wind, NoiseMode::Ambient, NoiseMode::Off];

pub fn menu(modes: &[(NoiseMode, bool)]) -> Vec<TrayItem> {
    let mut items: Vec<TrayItem> =
        modes.iter().map(|(mode, checked)| TrayItem::check(mode_name(*mode), tr(mode_name(*mode)), *checked)).collect();
    if items.is_empty() {
        items.push(TrayItem::Action { id: "none".into(), label: tr("Not Connected").into(), enabled: false });
    }
    items.extend([TrayItem::Separator, TrayItem::action("open", tr("Open Oto")), TrayItem::action("quit", tr("Quit Oto"))]);
    items
}
