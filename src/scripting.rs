//! AppleScript, so other apps can read and change what Oto shows.
//!
//! `assets/Oto.sdef` is the dictionary people see. Cocoa Scripting reads it, turns each property
//! into a pair of accessors on the application object and each command into an
//! [`NSScriptCommand`]. This provides both, from one table each, and goes through the same
//! [`State`] as the window. Scripts run on the main thread, like everything else here.

use std::cell::RefCell;
use std::ffi::CString;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, NSObjectProtocol, Sel};
use objc2::{ClassType, define_class, ffi};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSArray, NSNumber, NSScriptCommand, NSString};
use rune::AppHandle;

use crate::app::{State, Status};
use crate::bluetooth::{Paired, Request};
use crate::protocol::{self as sony, Command, Headset, NoiseMode};

/// What scripts can see, kept apart from the app's state, which can only be borrowed in turns.
#[derive(Default)]
struct Known {
    app: Option<AppHandle<State>>,
    headset: Option<Headset>,
    /// What could be connected, while nothing is.
    paired: Vec<Paired>,
}

thread_local! {
    static KNOWN: RefCell<Known> = RefCell::default();
}

/// Has the application object answer to the dictionary. Goes before the app runs, since a script
/// can be what starts it.
pub fn start(app: AppHandle<State>) {
    KNOWN.with_borrow_mut(|known| known.app = Some(app));
    // Cocoa looks the class up by the name in the dictionary, so it has to exist by then.
    ScriptCommand::class();
    let class = std::ptr::from_ref(NSApplication::class()).cast_mut();
    for property in PROPERTIES {
        let getter = selector(property.key);
        // SAFETY: the function takes and returns what the encoding says, and nothing else in the
        // process uses names that start with `oto`.
        unsafe {
            let imp = std::mem::transmute::<unsafe extern "C-unwind" fn(&AnyObject, Sel) -> *mut AnyObject, Imp>(read);
            ffi::class_addMethod(class, getter, imp, c"@@:".as_ptr());
        }
        if property.change.is_some() {
            // SAFETY: as above.
            unsafe {
                let imp = std::mem::transmute::<unsafe extern "C-unwind" fn(&AnyObject, Sel, *mut AnyObject), Imp>(write);
                ffi::class_addMethod(class, selector(&setter(property.key)), imp, c"v@:@".as_ptr());
            }
        }
    }
}

/// Keeps what scripts see in line with the app.
pub fn follow(status: &Status) {
    KNOWN.with_borrow_mut(|known| {
        known.headset = match status {
            Status::Connected(headset) => Some((**headset).clone()),
            _ => None,
        };
        if let Status::Waiting { paired, .. } = status {
            known.paired.clone_from(paired);
        }
    });
}

// ---- The dictionary ----

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Flag(bool),
    Number(i64),
    Text(String),
    List(Vec<Value>),
}
use Value::{Flag, List, Number, Text};

type Read = fn(Option<&Headset>) -> Option<Value>;
type Change = fn(&Headset, &Value) -> Result<Command, String>;

struct Property {
    /// The `<cocoa key>` in the dictionary.
    key: &'static str,
    /// None, a script's `missing value`, for what the headset doesn't have.
    read: Read,
    change: Option<Change>,
}

const fn fixed(key: &'static str, read: Read) -> Property {
    Property { key, read, change: None }
}

const fn open(key: &'static str, read: Read, change: Change) -> Property {
    Property { key, read, change: Some(change) }
}

const PROPERTIES: &[Property] = &[
    fixed("otoConnected", |h| Some(Flag(h.is_some()))),
    fixed("otoModelName", |h| Some(Text(h?.model.clone()))),
    fixed("otoFirmwareVersion", |h| h?.firmware.clone().map(Text)),
    fixed("otoCodec", |h| h?.codec.map(|codec| Text(codec.into()))),
    fixed("otoBatteryLevel", |h| h?.charge().map(|battery| Number(battery.level.into()))),
    fixed("otoLeftBatteryLevel", |h| h?.buds?[0].map(|battery| Number(battery.level.into()))),
    fixed("otoRightBatteryLevel", |h| h?.buds?[1].map(|battery| Number(battery.level.into()))),
    fixed("otoCaseBatteryLevel", |h| h?.case.map(|battery| Number(battery.level.into()))),
    fixed("otoCharging", |h| h?.charge().map(|battery| Flag(battery.charging))),
    open(
        "otoNoiseMode",
        |h| h?.noise.map(|noise| Number(code_of(noise.mode))),
        |h, value| {
            let noise = h.noise.ok_or(MISSING)?;
            let code = value.number()?;
            let mode = h.noise_modes().iter().find(|mode| code_of(**mode) == code).ok_or(MISSING)?;
            Ok(Command::Noise(sony::Noise { mode: *mode, ..noise }))
        },
    ),
    open(
        "otoAmbientLevel",
        |h| h?.noise.map(|noise| Number(noise.level.into())),
        |h, value| {
            let level = value.within(h.ambient_min(), h.ambient_max)?;
            Ok(Command::Noise(sony::Noise { level, ..h.noise.ok_or(MISSING)? }))
        },
    ),
    open(
        "otoFocusOnVoice",
        |h| h?.noise.map(|noise| Flag(noise.voice)),
        |h, value| Ok(Command::Noise(sony::Noise { voice: value.flag()?, ..h.noise.ok_or(MISSING)? })),
    ),
    fixed("otoPlaying", |h| h?.playing.map(Flag)),
    open("otoSoundVolume", |h| h?.volume.map(|level| Number(level.into())), |_, value| Ok(Command::Volume(value.within(0, 30)?))),
    open(
        "otoEqualizerPreset",
        |h| h?.equalizer.map(|equalizer| Text(sony::preset_name(equalizer.preset).into())),
        |h, value| Ok(Command::Preset(effect(h, value, &sony::PRESETS)?)),
    ),
    open(
        "otoEqualizerBands",
        |h| h?.equalizer.map(|equalizer| List(equalizer.bands.values().into_iter().map(|value| Number(value.into())).collect())),
        |h, value| {
            unblocked(h)?;
            let mut bands = h.equalizer.ok_or(MISSING)?.bands;
            let (count, limit) = (bands.values().len(), bands.limit());
            match value {
                List(values) if values.len() == count => {
                    for (index, value) in values.iter().enumerate() {
                        bands = bands.with(index, value.within(-limit, limit)?);
                    }
                    Ok(Command::Bands(bands))
                }
                _ => Err(format!("This equalizer takes a list of {count} numbers.")),
            }
        },
    ),
    open(
        "otoSurround",
        |h| named(h?.surround, &sony::SURROUND),
        |h, value| Ok(Command::Surround(effect(h, value, &sony::SURROUND)?)),
    ),
    open(
        "otoSoundPosition",
        |h| named(h?.position, &sony::SOUND_POSITION),
        |h, value| Ok(Command::Position(effect(h, value, &sony::SOUND_POSITION)?)),
    ),
    open("otoDSEE", |h| h?.dsee.map(Flag), |_, value| Ok(Command::Dsee(value.flag()?))),
    open(
        "otoConnectionPriority",
        |h| named(h?.quality.map(u8::from), &sony::PRIORITY),
        |_, value| Ok(Command::Quality(value.among(&sony::PRIORITY)? == 1)),
    ),
    open("otoSpeakToChat", |h| h?.speak_to_chat.map(Flag), |_, value| Ok(Command::SpeakToChat(value.flag()?))),
    open("otoTouchPanel", |h| h?.touch.map(Flag), |_, value| Ok(Command::Touch(value.flag()?))),
    open("otoPauseWhenTakenOff", |h| h?.wear_pause.map(Flag), |_, value| Ok(Command::WearPause(value.flag()?))),
    open(
        "otoButtonAction",
        |h| named(h?.button, h?.button_choices()),
        |h, value| Ok(Command::Button(value.among(h.button_choices())?)),
    ),
    open("otoVoiceGuidance", |h| h?.voice_guidance.map(Flag), |_, value| Ok(Command::VoiceGuidance(value.flag()?))),
    open(
        "otoAutomaticPowerOff",
        |h| named(h?.power_off, h?.power_off_choices()),
        |h, value| Ok(Command::PowerOffAfter(value.among(h.power_off_choices())?)),
    ),
];

const MISSING: &str = "These headphones don't have that.";
const NOT_CONNECTED: &str = "No headphones are connected.";

/// What a noise mode is called in the dictionary, as an Apple event code.
fn code_of(mode: NoiseMode) -> i64 {
    i64::from(u32::from_be_bytes(match mode {
        NoiseMode::Canceling => *b"NoCa",
        NoiseMode::Wind => *b"NoWi",
        NoiseMode::Ambient => *b"NoAm",
        NoiseMode::Off => *b"NoOf",
    }))
}

fn named(id: Option<u8>, choices: &[(u8, &str)]) -> Option<Value> {
    let id = id?;
    Some(Text(choices.iter().find(|choice| choice.0 == id).map_or("Other", |choice| choice.1).into()))
}

/// A choice for something LDAC can turn off.
fn effect(headset: &Headset, value: &Value, choices: &[(u8, &str)]) -> Result<u8, String> {
    unblocked(headset)?;
    value.among(choices)
}

fn unblocked(headset: &Headset) -> Result<(), String> {
    if headset.effects_blocked() {
        return Err(
            "The equalizer and surround don't work over LDAC. Set connection priority to \"Stable Connection\" first.".into()
        );
    }
    Ok(())
}

impl Value {
    /// Cocoa hands over a boolean as a number.
    fn flag(&self) -> Result<bool, String> {
        match self {
            Flag(on) => Ok(*on),
            Number(value) => Ok(*value != 0),
            _ => Err("That takes true or false.".into()),
        }
    }

    fn number(&self) -> Result<i64, String> {
        match self {
            Number(value) => Ok(*value),
            _ => Err("That takes a number.".into()),
        }
    }

    fn within<N: Copy + Into<i64> + TryFrom<i64>>(&self, min: N, max: N) -> Result<N, String> {
        let (low, high) = (min.into(), max.into());
        let value = self.number()?;
        N::try_from(value)
            .ok()
            .filter(|_| (low..=high).contains(&value))
            .ok_or_else(|| format!("{value} is out of range. It goes from {low} to {high}."))
    }

    /// The id of the choice with this name, in whatever case.
    fn among(&self, choices: &[(u8, &str)]) -> Result<u8, String> {
        let Text(name) = self else { return Err("That takes text.".into()) };
        choices.iter().find(|choice| choice.1.eq_ignore_ascii_case(name)).map(|choice| choice.0).ok_or_else(|| {
            let all: Vec<&str> = choices.iter().map(|choice| choice.1).collect();
            format!("\"{name}\" isn't one of the choices: {}.", all.join(", "))
        })
    }
}

/// The command that sets a property.
fn change(property: &Property, headset: Option<&Headset>, value: &Value) -> Result<Command, String> {
    let headset = headset.ok_or(NOT_CONNECTED)?;
    // What it doesn't report it doesn't have.
    if (property.read)(Some(headset)).is_none() {
        return Err(MISSING.into());
    }
    property.change.ok_or("That can't be changed.")?(headset, value)
}

/// What a command asks for. None when there's nothing left to do.
fn perform(name: &str, value: Option<&Value>, headset: Option<&Headset>, paired: &[Paired]) -> Result<Option<Request>, String> {
    if name == "connect" {
        if headset.is_some() {
            return Ok(None);
        }
        let device = match value {
            Some(Text(name)) => paired.iter().find(|device| device.name.eq_ignore_ascii_case(name)),
            _ => paired.first(),
        };
        let device = device.ok_or("No such headphones are paired with this Mac.")?;
        return Ok(Some(Request::Connect(device.address.clone())));
    }
    let headset = headset.ok_or(NOT_CONNECTED)?;
    let command = match name {
        "disconnect" => return Ok(Some(Request::Disconnect)),
        "next noise mode" => {
            let noise = headset.noise.ok_or(MISSING)?;
            Command::Noise(sony::Noise { mode: noise.mode.next(), ..noise })
        }
        "play" | "pause" | "next track" | "previous track" if headset.volume.is_none() => return Err(MISSING.into()),
        "play" => Command::Play,
        "pause" => Command::Pause,
        "next track" => Command::Next,
        "previous track" => Command::Previous,
        "turn off headphones" if headset.turns_off() => Command::PowerOff,
        "turn off headphones" => return Err("These headphones only turn off with their own button.".into()),
        _ => return Err(format!("Oto doesn't know how to {name}.")),
    };
    Ok(Some(Request::Command(command)))
}

// ---- Cocoa's side ----

fn setter(key: &str) -> String {
    let (first, rest) = key.split_at(1);
    format!("set{}{rest}:", first.to_uppercase())
}

fn selector(name: &str) -> Sel {
    Sel::register(&CString::new(name).expect("the names are plain"))
}

unsafe extern "C-unwind" fn read(_app: &AnyObject, getter: Sel) -> *mut AnyObject {
    let value = PROPERTIES
        .iter()
        .find(|property| selector(property.key) == getter)
        .and_then(|property| KNOWN.with_borrow(|known| (property.read)(known.headset.as_ref())));
    value.map_or(std::ptr::null_mut(), |value| Retained::autorelease_return(to_cocoa(&value)))
}

unsafe extern "C-unwind" fn write(_app: &AnyObject, called: Sel, value: *mut AnyObject) {
    let Some(property) = PROPERTIES.iter().find(|property| selector(&setter(property.key)) == called) else { return };
    // SAFETY: Cocoa passes an object, or null for a `missing value`.
    let value = unsafe { value.as_ref() }.and_then(from_cocoa);
    let result = value.ok_or_else(|| "That needs a value.".to_owned()).and_then(|value| {
        let command = KNOWN.with_borrow(|known| change(property, known.headset.as_ref(), &value))?;
        pass_on(Request::Command(command));
        Ok(())
    });
    if let Err(problem) = result
        && let Some(script) = NSScriptCommand::currentCommand()
    {
        fail(&script, &problem);
    }
}

/// Hands a request to the app, which gets to it after the script's current step.
fn pass_on(request: Request) {
    KNOWN.with_borrow_mut(|known| {
        // The script's next step may well read what this one changed.
        if let (Request::Command(command), Some(headset)) = (&request, &mut known.headset) {
            command.apply(headset);
        }
        if let Some(app) = &known.app {
            app.update(move |s, _| match request {
                Request::Command(command) => s.send(command),
                request => s.request(request),
            });
        }
    });
}

/// Stops the script with an error, which it can catch.
fn fail(script: &NSScriptCommand, problem: &str) {
    /// `errAEEventFailed`.
    const FAILED: isize = -10000;
    script.setScriptErrorNumber(FAILED as _);
    script.setScriptErrorString(Some(&NSString::from_str(problem)));
}

fn to_cocoa(value: &Value) -> Retained<AnyObject> {
    match value {
        Flag(on) => NSNumber::new_bool(*on).into(),
        Number(value) => NSNumber::new_i64(*value).into(),
        Text(text) => NSString::from_str(text).into(),
        List(values) => {
            let values: Vec<Retained<AnyObject>> = values.iter().map(to_cocoa).collect();
            Retained::into_super(NSArray::from_retained_slice(&values)).into()
        }
    }
}

fn from_cocoa(value: &AnyObject) -> Option<Value> {
    if let Some(number) = value.downcast_ref::<NSNumber>() {
        return Some(Number(number.as_i64()));
    }
    if let Some(text) = value.downcast_ref::<NSString>() {
        return Some(Text(text.to_string()));
    }
    value.downcast_ref::<NSArray>().map(|values| List(values.iter().filter_map(|value| from_cocoa(&value)).collect()))
}

define_class!(
    /// Every command in the dictionary.
    #[unsafe(super(NSScriptCommand))]
    #[name = "OtoScriptCommand"]
    struct ScriptCommand;

    impl ScriptCommand {
        #[unsafe(method_id(performDefaultImplementation))]
        fn perform_default_implementation(&self) -> Option<Retained<AnyObject>> {
            let name = self.commandDescription().commandName().to_string();
            let value = self.directParameter().and_then(|value| from_cocoa(&value));
            match KNOWN.with_borrow(|known| perform(&name, value.as_ref(), known.headset.as_ref(), &known.paired)) {
                Ok(request) => request.into_iter().for_each(pass_on),
                Err(problem) => fail(self, &problem),
            }
            None
        }
    }

    unsafe impl NSObjectProtocol for ScriptCommand {}
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    const DICTIONARY: &str = include_str!("../assets/Oto.sdef");

    fn headset(scene: &str) -> Headset {
        let mut state = State::default();
        let (_, set) = demo::SCENES.iter().find(|(name, _)| *name == scene).expect("a known scene");
        set(&mut state);
        state.headset().expect("a scene with a headset").clone()
    }

    fn property(key: &str) -> &'static Property {
        PROPERTIES.iter().find(|property| property.key == key).expect("a known property")
    }

    /// Sets a property and reads it back.
    fn set(headset: &mut Headset, key: &str, value: Value) -> Result<Value, String> {
        change(property(key), Some(headset), &value)?.apply(headset);
        Ok((property(key).read)(Some(headset)).expect("it was there before"))
    }

    fn attribute<'a>(tag: &'a str, name: &str) -> &'a str {
        tag.split_once(&format!(" {name}=\"")).and_then(|(_, rest)| rest.split_once('"')).map_or("", |(value, _)| value)
    }

    #[test]
    fn the_dictionary_lists_the_properties_there_are() {
        let mut listed: Vec<(&str, bool)> = DICTIONARY
            .split("<property")
            .skip(1)
            .map(|tag| (attribute(tag, "key"), attribute(tag, "access") == "rw"))
            .filter(|(key, _)| key.starts_with("oto"))
            .collect();
        let mut there: Vec<(&str, bool)> = PROPERTIES.iter().map(|property| (property.key, property.change.is_some())).collect();
        listed.sort_unstable();
        there.sort_unstable();
        assert_eq!(listed, there);
    }

    #[test]
    fn the_dictionary_has_every_mode_and_no_code_twice() {
        for mode in [NoiseMode::Canceling, NoiseMode::Wind, NoiseMode::Ambient, NoiseMode::Off] {
            let code = String::from_utf8((code_of(mode) as u32).to_be_bytes().into()).unwrap();
            assert!(DICTIONARY.contains(&format!("code=\"{code}\"")), "{mode:?}");
        }
        let mut codes: Vec<&str> = DICTIONARY.split(" code=\"").skip(1).map(|rest| rest.split('"').next().unwrap()).collect();
        let count = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), count);
    }

    #[test]
    fn the_dictionary_names_every_choice() {
        for (key, choices) in [
            ("otoEqualizerPreset", &sony::PRESETS[..]),
            ("otoSurround", &sony::SURROUND),
            ("otoSoundPosition", &sony::SOUND_POSITION),
            ("otoConnectionPriority", &sony::PRIORITY),
            ("otoButtonAction", &sony::BUTTON_ACTION),
            ("otoButtonAction", &sony::BUTTON_CYCLE),
            ("otoAutomaticPowerOff", &sony::POWER_OFF_TIMERS),
            ("otoAutomaticPowerOff", &sony::POWER_OFF_WORN),
        ] {
            let tag = DICTIONARY.split("<property").find(|tag| attribute(tag, "key") == key).expect("a listed property");
            let listed = attribute(tag, "description").replace(", or ", ", ").replace(" or ", ", ");
            let names: Vec<&str> = choices.iter().map(|choice| choice.1).collect();
            assert!(listed.contains(&names.join(", ")), "{key}: {listed}");
        }
    }

    #[test]
    fn every_command_in_the_dictionary_works() {
        let xm6 = headset("xm6");
        let names: Vec<&str> = DICTIONARY.split("<command").skip(1).map(|tag| attribute(tag, "name")).collect();
        assert!(!names.is_empty());
        for name in names {
            assert!(perform(name, None, Some(&xm6), &[]).is_ok(), "{name}");
        }
    }

    #[test]
    fn writing_back_what_was_read_changes_nothing() {
        for scene in ["xm3", "xm4", "xm5", "xm6"] {
            let before = headset(scene);
            for property in PROPERTIES.iter().filter(|property| property.change.is_some()) {
                let Some(value) = (property.read)(Some(&before)) else { continue };
                let mut after = before.clone();
                assert_eq!(set(&mut after, property.key, value.clone()), Ok(value), "{scene} {}", property.key);
            }
        }
    }

    #[test]
    fn choices_go_by_name_in_any_case() {
        let mut xm3 = headset("xm3");
        assert_eq!(set(&mut xm3, "otoEqualizerPreset", Text("bass boost".into())), Ok(Text("Bass Boost".into())));
        assert_eq!(set(&mut xm3, "otoConnectionPriority", Text("sound quality".into())), Ok(Text("Sound Quality".into())));
        let problem = set(&mut xm3, "otoSurround", Text("Garage".into())).unwrap_err();
        assert!(problem.contains("Concert Hall"), "{problem}");
    }

    #[test]
    fn values_out_of_range_are_refused() {
        let mut xm3 = headset("xm3");
        let before = xm3.clone();
        let bands = |values: &[i64]| List(values.iter().copied().map(Number).collect());
        for (key, value) in [
            ("otoAmbientLevel", Number(1)),
            ("otoSoundVolume", Number(31)),
            ("otoSoundVolume", Number(256)),
            ("otoSoundVolume", Text("loud".into())),
            ("otoEqualizerBands", bands(&[0, 0, 0])),
            ("otoEqualizerBands", bands(&[0, 0, 0, 0, 0, 11])),
        ] {
            assert!(set(&mut xm3, key, value.clone()).is_err(), "{key} {value:?}");
        }
        assert_eq!(xm3, before);
    }

    #[test]
    fn what_a_model_lacks_is_missing_and_cant_be_set() {
        let mut xm3 = headset("xm3");
        assert_eq!((property("otoSpeakToChat").read)(Some(&xm3)), None);
        assert_eq!(set(&mut xm3, "otoSpeakToChat", Flag(true)), Err(MISSING.into()));
        assert_eq!(set(&mut headset("xm6"), "otoNoiseMode", Number(code_of(NoiseMode::Wind))), Err(MISSING.into()));
        assert!(perform("turn off headphones", None, Some(&xm3), &[]).is_err());
        assert!(set(&mut headset("ldac"), "otoSurround", Text("Club".into())).is_err());
    }

    #[test]
    fn with_nothing_connected_only_connecting_works() {
        let paired = ["WH-1000XM3", "WF-1000XM5"].map(|name| Paired { name: name.into(), address: format!("at {name}") });
        let address = |value: Option<Value>| match perform("connect", value.as_ref(), None, &paired) {
            Ok(Some(Request::Connect(address))) => Some(address),
            _ => None,
        };
        assert_eq!(address(None).as_deref(), Some("at WH-1000XM3"));
        assert_eq!(address(Some(Text("wf-1000xm5".into()))).as_deref(), Some("at WF-1000XM5"));
        assert_eq!(address(Some(Text("Toaster".into()))), None);
        assert_eq!((property("otoConnected").read)(None), Some(Flag(false)));
        assert!(PROPERTIES[1..].iter().all(|property| (property.read)(None).is_none()));
        assert!(perform("play", None, None, &paired).is_err());
        assert!(change(property("otoSoundVolume"), None, &Number(3)).is_err());
    }
}
