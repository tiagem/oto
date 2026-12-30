//! The menu bar.

use objc2::{MainThreadMarker, sel};
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;
use rune::{Label, MenuItem};

use crate::app::{Action, State};
use crate::language::tr;
use crate::model::Side;
use crate::protocol::NoiseMode;

/// Oto's own items, in the current language.
pub fn items() -> Vec<MenuItem<State>> {
    let item = |menu: &str, title: &str, keys: &str, action: fn(&mut State)| {
        let item = MenuItem::with_action(tr(title), move |s: &mut State, _| action(s)).menu(menu);
        match keys.parse() {
            Ok(shortcut) => item.key_equivalent(shortcut),
            Err(_) => item,
        }
    };
    let settings = MenuItem::with_action(tr("Settings…"), crate::settings::open);
    vec![
        match "cmd+,".parse() {
            Ok(shortcut) => settings.key_equivalent(shortcut),
            Err(_) => settings,
        },
        item("Noise", "Noise Canceling", "cmd+1", |s| s.set_mode(NoiseMode::Canceling)),
        item("Noise", "Wind Reduction", "cmd+2", |s| s.set_mode(NoiseMode::Wind)),
        item("Noise", "Ambient Sound", "cmd+3", |s| s.set_mode(NoiseMode::Ambient)),
        item("Noise", "Noise Control Off", "cmd+4", |s| s.set_mode(NoiseMode::Off)),
        item("Model", "Front", "cmd+0", State::front),
        item("Model", "Fold or Unfold", "cmd+f", |s| s.act(Action::Flat)),
        item("Model", "Open or Close Left Cushion", "cmd+l", |s| s.act(Action::Cushion(Side::Left))),
        item("Model", "Open or Close Right Cushion", "cmd+r", |s| s.act(Action::Cushion(Side::Right))),
        item("Model", "Next Color", "cmd+shift+c", State::next_shade),
        item("Help", "Welcome to Oto", "", State::welcome_again),
    ]
}

/// Puts the app menu's standard items in the current language. Rune only knows some of them as its
/// own, and leaves the others in English.
pub fn name_standard_items() {
    let Some(main_thread) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main_thread);
    let Some(menu) = app.mainMenu().and_then(|bar| bar.itemAtIndex(0)).and_then(|item| item.submenu()) else { return };
    let services = app.servicesMenu();
    for item in menu.itemArray() {
        let label = match item.action() {
            Some(action) if action == sel!(orderFrontStandardAboutPanel:) => Label::About("Oto"),
            Some(action) if action == sel!(hide:) => Label::Hide("Oto"),
            Some(action) if action == sel!(hideOtherApplications:) => Label::HideOthers,
            Some(action) if action == sel!(unhideAllApplications:) => Label::ShowAll,
            Some(action) if action == sel!(terminate:) => Label::Quit("Oto"),
            _ if services.is_some() && item.submenu() == services => Label::Services,
            _ => continue,
        };
        item.setTitle(&NSString::from_str(&rune::labels::label(label)));
    }
}
