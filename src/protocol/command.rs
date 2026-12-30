//! Every message the app sends and reads, in both dialects.
//!
//! The layouts come from the protocol notes and code of these projects, all MIT licensed:
//! kevincardwell/omarchy-sony-xm3 (v1, checked on a WH-1000XM3), aecca/sound-connect (v2,
//! checked on a WH-1000XM5) and Plutoberth/SonyHeadphonesClient.

use super::frame::Kind;
use super::headset::{Bands, Battery, Dialect, Equalizer, Finish, Headset, MANUAL, Noise, NoiseMode, NoiseShape, Optimizer};
use Dialect::{V1, V2};

/// A change to make on the headset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Noise(Noise),
    Preset(u8),
    Bands(Bands),
    Dsee(bool),
    Surround(u8),
    Position(u8),
    Quality(bool),
    SpeakToChat(bool),
    WearPause(bool),
    /// An automatic power off choice.
    PowerOffAfter(u8),
    Button(u8),
    Touch(bool),
    VoiceGuidance(bool),
    Volume(u8),
    Play,
    Pause,
    Next,
    Previous,
    /// Starts or cancels the noise canceling optimizer.
    Optimize(bool),
    PowerOff,
}

/// A payload and the table it belongs to.
pub type Message = (Kind, Vec<u8>);

fn table1(payload: impl Into<Vec<u8>>) -> Message {
    (Kind::Table1, payload.into())
}

fn table2(payload: impl Into<Vec<u8>>) -> Message {
    (Kind::Table2, payload.into())
}

/// The opening every headset expects before it answers anything else: its protocol, its
/// capabilities and its functions.
pub const HANDSHAKE: [[u8; 2]; 3] = [[0x00, 0x00], [0x02, 0x00], [0x06, 0x00]];

/// What to ask right after the handshake. A headset acknowledges a question about something it
/// doesn't have and never answers it.
pub fn questions(dialect: Dialect) -> Vec<Message> {
    let mut all: Vec<Message> = HANDSHAKE.into_iter().map(table1).collect();
    // What shows on the model and next to it goes first: its name, color, battery and noise mode.
    all.extend([table1([0x04, 0x01]), table1([0x04, 0x03])]);
    all.push(battery_questions(dialect).swap_remove(0));
    match dialect {
        V1 => all.extend([
            table1([0x60, 0x02]),
            table1([0x66, 0x02]),
            table1([0x18, 0x00]),
            table1([0xe6, 0x01]),
            table1([0xe6, 0x02]),
            table1([0x56, 0x01]),
            table1([0x46, 0x01]),
            table1([0x46, 0x02]),
            table1([0xf6, 0x04]),
            table1([0xf6, 0x05]),
            table1([0xf6, 0x03]),
            table1([0xd6, 0xd1]),
            table1([0xd6, 0xd2]),
            table1([0xa6, 0x01, 0x20]),
            table1([0x82, 0x01]),
            table2([0x46, 0x01, 0x01]),
        ]),
        V2 => all.extend([
            // Either of these: the XM6 has its own.
            table1([0x66, 0x17]),
            table1([0x66, 0x19]),
            table1([0x66, 0x30]),
            table1([0x12, 0x02]),
            table1([0xe6, 0x01]),
            table1([0xe6, 0x02]),
            table1([0x56, 0x00]),
            table1([0x56, 0x04]),
            table1([0xf6, 0x0c]),
            table1([0xf6, 0x01]),
            table1([0x26, 0x05]),
            table1([0xd6, 0xd2]),
            table1([0xa2, 0x01]),
            table1([0xa6, 0x20]),
            table2([0x46, 0x01]),
        ]),
    }
    all.extend(battery_questions(dialect).into_iter().skip(1));
    all.push(table1([0x04, 0x02]));
    all
}

pub fn battery_questions(dialect: Dialect) -> Vec<Message> {
    match dialect {
        V1 => [0x00, 0x01, 0x02].map(|kind| table1([0x10, kind])).into(),
        V2 => [0x00, 0x09, 0x0a].map(|kind| table1([0x22, kind])).into(),
    }
}

impl Command {
    /// Whether a newer command makes this one, still waiting to go out, pointless.
    pub fn replaces(&self, waiting: &Command) -> bool {
        use Command::*;
        matches!(
            (self, waiting),
            (Noise(_), Noise(_)) | (Bands(_), Bands(_)) | (Bands(_), Preset(_)) | (Preset(_), Preset(_)) | (Volume(_), Volume(_))
        )
    }

    /// The message for it, or None if the dialect has none.
    pub fn encode(&self, dialect: Dialect) -> Option<Message> {
        let on = |value: bool| u8::from(value);
        // Much of the newer dialect writes on as 0.
        let off = |value: bool| u8::from(!value);
        Some(match (self, dialect) {
            (Command::Noise(noise), V1) => table1(noise_v1(noise)),
            (Command::Noise(noise), V2) => table1(noise_v2(noise)),
            (Command::Preset(id), V1) => table1([0x58, 0x01, *id, 0x00]),
            (Command::Preset(id), V2) => table1([0x58, 0x00, *id, 0x00]),
            (Command::Bands(bands), _) => table1(bands_payload(bands, dialect)),
            (Command::Dsee(value), V1) => table1([0xe8, 0x02, 0x00, on(*value)]),
            (Command::Dsee(value), V2) => table1([0xe8, 0x01, on(*value)]),
            (Command::Surround(id), V1) => table1([0x48, 0x01, *id]),
            (Command::Position(id), V1) => table1([0x48, 0x02, *id]),
            (Command::Quality(value), V1) => table1([0xe8, 0x01, 0x00, off(*value)]),
            (Command::Quality(value), V2) => table1([0xe8, 0x02, off(*value)]),
            (Command::SpeakToChat(value), V1) => table1([0xf8, 0x05, 0x01, on(*value)]),
            (Command::SpeakToChat(value), V2) => table1([0xf8, 0x0c, off(*value), 0x01]),
            (Command::WearPause(value), V1) => table1([0xf8, 0x03, 0x00, on(*value)]),
            (Command::WearPause(value), V2) => table1([0xf8, 0x01, off(*value)]),
            // The second byte is the timer to go back to; a disabled one keeps a real one there.
            (Command::PowerOffAfter(id), V1) => table1([0xf8, 0x04, 0x01, *id, if *id < 0x10 { *id } else { 0x00 }]),
            (Command::PowerOffAfter(id), V2) => table1([0x28, 0x05, *id, if *id < 0x10 { *id } else { 0x00 }]),
            (Command::Button(id), V1) => table1([0xd8, 0xd1, 0x02, *id]),
            (Command::Button(id), V2) => table1([0x68, 0x30, *id]),
            (Command::Touch(value), V1) => table1([0xd8, 0xd2, 0x01, on(*value)]),
            (Command::Touch(value), V2) => table1([0xd8, 0xd2, 0x00, off(*value)]),
            (Command::VoiceGuidance(value), V1) => table2([0x48, 0x01, 0x01, on(*value)]),
            (Command::VoiceGuidance(value), V2) => table2([0x48, 0x01, off(*value)]),
            (Command::Volume(level), V1) => table1([0xa8, 0x01, 0x20, (*level).min(30)]),
            (Command::Volume(level), V2) => table1([0xa8, 0x20, (*level).min(30)]),
            (Command::Pause, _) => table1([0xa4, 0x01, 0x00, 0x01]),
            (Command::Next, _) => table1([0xa4, 0x01, 0x00, 0x02]),
            (Command::Previous, _) => table1([0xa4, 0x01, 0x00, 0x03]),
            (Command::Play, _) => table1([0xa4, 0x01, 0x00, 0x07]),
            (Command::Optimize(start), V1) => table1([0x84, 0x01, 0x00, on(*start)]),
            (Command::PowerOff, V1) => table1([0x22, 0x00, 0x01]),
            (Command::PowerOff, V2) => table1([0x24, 0x03, 0x01]),
            (Command::Surround(_) | Command::Position(_) | Command::Optimize(_), V2) => return None,
        })
    }

    /// Shows the change right away. The headset's own report follows and wins.
    pub fn apply(&self, headset: &mut Headset) {
        match *self {
            Command::Noise(noise) => headset.noise = Some(noise),
            Command::Preset(id) => {
                if let Some(equalizer) = &mut headset.equalizer {
                    equalizer.preset = id;
                }
            }
            Command::Bands(bands) => headset.equalizer = Some(Equalizer { preset: custom(headset), bands }),
            Command::Dsee(on) => headset.dsee = Some(on),
            Command::Surround(id) => headset.surround = Some(id),
            Command::Position(id) => headset.position = Some(id),
            Command::Quality(on) => headset.quality = Some(on),
            Command::SpeakToChat(on) => headset.speak_to_chat = Some(on),
            Command::WearPause(on) => headset.wear_pause = Some(on),
            Command::PowerOffAfter(id) => headset.power_off = Some(id),
            Command::Button(id) => headset.button = Some(id),
            Command::Touch(on) => headset.touch = Some(on),
            Command::VoiceGuidance(on) => headset.voice_guidance = Some(on),
            Command::Volume(level) => headset.volume = Some(level.min(30)),
            Command::Play => headset.playing = Some(true),
            Command::Pause => headset.playing = Some(false),
            Command::Optimize(true) => headset.optimizer = Some(Optimizer::MeasuringFit),
            Command::Optimize(false) => headset.optimizer = Some(Optimizer::Idle),
            Command::Next | Command::Previous | Command::PowerOff => {}
        }
    }

    /// What to ask after a change the headset may turn down without a word, so the app shows what
    /// it really did.
    pub fn check(&self) -> Option<Message> {
        matches!(self, Command::Position(_)).then(|| table1([0x46, 0x02]))
    }

    /// The question the headset asks back before some changes, which the user already answered
    /// by making this one.
    pub fn confirms(&self) -> Option<u8> {
        match self {
            Command::Quality(_) => Some(0x01),
            Command::Button(_) => Some(0x02),
            _ => None,
        }
    }
}

/// The answer to "this will disconnect, proceed?".
pub fn answer(question: u8, yes: bool) -> Message {
    table1([0x98, 0x01, question, u8::from(yes)])
}

/// The question in an alert, if `payload` is one.
pub fn alert(kind: Kind, payload: &[u8]) -> Option<u8> {
    match payload {
        [0x99, 0x01, question, ..] if kind == Kind::Table1 => Some(*question),
        _ => None,
    }
}

/// Bands change the custom preset that's selected, or go to the manual one.
fn custom(headset: &Headset) -> u8 {
    headset.equalizer.map(|equalizer| equalizer.preset).filter(|preset| (0xa0..=0xa2).contains(preset)).unwrap_or(MANUAL)
}

fn bands_payload(bands: &Bands, dialect: Dialect) -> Vec<u8> {
    let steps = bands.values().into_iter().map(|value| (value + bands.limit()).clamp(0, bands.limit() * 2) as u8);
    let (layout, preset) = match (dialect, bands) {
        // The headset picks its current custom preset.
        (V1, _) => (0x01, 0xff),
        (V2, Bands::Five { .. }) => (0x00, MANUAL),
        (V2, Bands::Ten(_)) => (0x04, MANUAL),
    };
    let mut payload = vec![0x58, layout, preset, bands.values().len() as u8];
    payload.extend(steps);
    payload
}

/// `68 02 <effect> <nc type> <nc> <ambient type> <voice> <level>`. On a WH-1000XM3 the modes
/// are steps on one axis: 0 is noise canceling, 1 is wind and the rest is ambient sound.
fn noise_v1(noise: &Noise) -> Vec<u8> {
    let (nc_type, nc, level) = match (noise.shape, noise.mode) {
        (NoiseShape::Wind, NoiseMode::Canceling) => (0x01, 0x02, 0x00),
        (NoiseShape::Wind, NoiseMode::Wind) => (0x01, 0x01, 0x01),
        (NoiseShape::Wind, NoiseMode::Ambient) => (0x01, 0x00, noise.level),
        (NoiseShape::Wind, NoiseMode::Off) => (0x01, 0x00, 0xff),
        (_, NoiseMode::Canceling | NoiseMode::Wind) => (0x00, 0x01, 0x00),
        (_, NoiseMode::Ambient) => (0x00, 0x00, noise.level),
        (_, NoiseMode::Off) => (0x00, 0x00, noise.level),
    };
    let effect = if noise.mode == NoiseMode::Off { 0x00 } else { 0x11 };
    let voice = u8::from(noise.voice && noise.mode == NoiseMode::Ambient);
    vec![0x68, 0x02, effect, nc_type, nc, 0x01, voice, level]
}

/// `68 <type> 01 <on> <ambient> [<wind>] <voice> <level> [<auto> <sensitivity>]`.
fn noise_v2(noise: &Noise) -> Vec<u8> {
    let kind = if matches!(noise.shape, NoiseShape::Adaptive { .. }) { 0x19 } else { 0x17 };
    let on = u8::from(noise.mode != NoiseMode::Off);
    let mut payload = vec![0x68, kind, 0x01, on, u8::from(noise.mode == NoiseMode::Ambient)];
    if noise.shape == NoiseShape::Wind {
        payload.push(if noise.mode == NoiseMode::Wind { 0x03 } else { 0x02 });
    }
    payload.extend([u8::from(noise.voice), noise.level.clamp(1, 20)]);
    if let NoiseShape::Adaptive { auto, sensitivity } = noise.shape {
        payload.extend([auto, sensitivity]);
    }
    payload
}

/// Reads a reply or notification into `headset`. False if it isn't about anything the app shows.
pub fn read(headset: &mut Headset, kind: Kind, payload: &[u8]) -> bool {
    match (kind, headset.dialect) {
        (Kind::Table1, dialect) => {
            read_shared(headset, payload)
                || match dialect {
                    V1 => read_v1(headset, payload),
                    V2 => read_v2(headset, payload),
                }
        }
        (Kind::Table2, V1) => match *payload {
            [0x47 | 0x49, 0x01, 0x01, value] => set(&mut headset.voice_guidance, value == 0x01),
            _ => false,
        },
        (Kind::Table2, V2) => match *payload {
            [0x47 | 0x49, 0x01, value, ..] => set(&mut headset.voice_guidance, value == 0x00),
            _ => false,
        },
        _ => false,
    }
}

fn set<T>(slot: &mut Option<T>, value: T) -> bool {
    *slot = Some(value);
    true
}

fn read_shared(headset: &mut Headset, payload: &[u8]) -> bool {
    match payload {
        [0x05, what @ (0x01 | 0x02), length, text @ ..] => {
            let text = String::from_utf8_lossy(&text[..text.len().min(usize::from(*length))]).into_owned();
            if text.is_empty() {
                return false;
            }
            if *what == 0x01 {
                headset.model = text
            } else {
                headset.firmware = Some(text)
            }
            true
        }
        // The series and the color.
        [0x05, 0x03, _, color, ..] => set(&mut headset.color, Finish(*color)),
        _ => false,
    }
}

fn battery(level: u8, charging: u8) -> Battery {
    Battery { level: level.min(100), charging: charging == 0x01 }
}

/// An earbud in its closed case says 0.
fn bud(level: u8, charging: u8) -> Option<Battery> {
    (level != 0).then(|| battery(level, charging))
}

fn codec(id: u8) -> Option<&'static str> {
    Some(match id {
        0x01 => "SBC",
        0x02 => "AAC",
        0x10 => "LDAC",
        0x20 => "aptX",
        0x21 => "aptX HD",
        0x30 => "LC3",
        _ => return None,
    })
}

fn equalizer(headset: &mut Headset, preset: u8, steps: &[u8]) -> bool {
    let step = |byte: u8, limit: i8| byte.min(limit as u8 * 2) as i8 - limit;
    let bands = match *steps {
        [bass, a, b, c, d, e] => Bands::Five { bass: step(bass, 10), bands: [a, b, c, d, e].map(|byte| step(byte, 10)) },
        [_, _, _, _, _, _, _, _, _, _] => Bands::Ten(std::array::from_fn(|i| step(steps[i], 6))),
        _ => return false,
    };
    set(&mut headset.equalizer, Equalizer { preset, bands })
}

/// Keeps the ambient sound level a headset only reports while ambient sound is on.
fn noise(headset: &mut Headset, mode: NoiseMode, voice: bool, level: u8, shape: NoiseShape) -> bool {
    let range = headset.ambient_min()..=headset.ambient_max;
    let last = headset.noise.map_or(*range.end(), |noise| noise.level);
    let ambient = mode == NoiseMode::Ambient;
    let level = if range.contains(&level) && (ambient || headset.dialect == V2) { level } else { last };
    let voice = if ambient || headset.dialect == V2 { voice } else { headset.noise.is_some_and(|noise| noise.voice) };
    set(&mut headset.noise, Noise { mode, level, voice, shape })
}

fn read_v1(headset: &mut Headset, payload: &[u8]) -> bool {
    match *payload {
        [0x11 | 0x13, 0x00, level, charging] => set(&mut headset.battery, battery(level, charging)),
        [0x11 | 0x13, 0x01, l, lc, r, rc] => set(&mut headset.buds, [bud(l, lc), bud(r, rc)]),
        [0x11 | 0x13, 0x02, level, charging] => set(&mut headset.case, battery(level, charging)),
        [0x19 | 0x1b, 0x00, id] => {
            headset.codec = codec(id);
            true
        }
        // The steps of each kind of ambient sound; the plain one tells how far the slider goes.
        [0x61, 0x02, _, _, _, count, ref steps @ ..] => {
            for &[id, levels] in steps.as_chunks::<2>().0.iter().take(usize::from(count)) {
                if id == 0x00 && levels > 2 {
                    headset.ambient_max = levels - 1;
                }
            }
            true
        }
        [0x67 | 0x69, 0x02, effect, nc_type, nc, _, voice, level] => {
            let shape = if nc_type == 0x00 { NoiseShape::Plain } else { NoiseShape::Wind };
            let mode = match (effect, nc, shape) {
                (0x00, ..) => NoiseMode::Off,
                (_, 0x00, _) => NoiseMode::Ambient,
                (_, 0x01, NoiseShape::Wind) => NoiseMode::Wind,
                _ => NoiseMode::Canceling,
            };
            noise(headset, mode, voice == 0x01, level, shape)
        }
        [0x57 | 0x59, 0x01, preset, count, ref steps @ ..] if steps.len() == usize::from(count) => {
            equalizer(headset, preset, steps)
        }
        [0x47 | 0x49, 0x01, id] => set(&mut headset.surround, id),
        [0x47 | 0x49, 0x02, id] => set(&mut headset.position, id),
        [0xe7 | 0xe9, 0x02, _, value] => set(&mut headset.dsee, value == 0x01),
        [0xe7 | 0xe9, 0x01, _, value] => set(&mut headset.quality, value == 0x00),
        [0xf7 | 0xf9, 0x04, _, active, _] => set(&mut headset.power_off, active),
        [0xf7 | 0xf9, 0x05, 0x00 | 0x01, value] => set(&mut headset.speak_to_chat, value == 0x01),
        [0xf7 | 0xf9, 0x03, _, value] => set(&mut headset.wear_pause, value == 0x01),
        [0xd7 | 0xd9, 0xd1, _, value] => set(&mut headset.button, value),
        [0xd7 | 0xd9, 0xd2, _, value] => set(&mut headset.touch, value == 0x01),
        [0xa7 | 0xa9, 0x01, 0x20, level] => set(&mut headset.volume, level.min(30)),
        // Its status (83) or progress (85).
        [0x83 | 0x85, 0x01, _, state] => set(
            &mut headset.optimizer,
            match state {
                0x01 => Optimizer::MeasuringFit,
                0x02 => Optimizer::MeasuringPressure,
                0x10 => Optimizer::Finishing,
                _ => Optimizer::Idle,
            },
        ),
        _ => false,
    }
}

fn read_v2(headset: &mut Headset, payload: &[u8]) -> bool {
    let mode = |on: u8, ambient: u8, wind: Option<u8>| match (on, ambient, wind) {
        (0x00, ..) => NoiseMode::Off,
        (_, 0x01, _) => NoiseMode::Ambient,
        (_, _, Some(0x03 | 0x05)) => NoiseMode::Wind,
        _ => NoiseMode::Canceling,
    };
    match *payload {
        [0x23 | 0x25, 0x00, level, charging, ..] => set(&mut headset.battery, battery(level, charging)),
        [0x23 | 0x25, 0x01 | 0x09, l, lc, r, rc, ..] => set(&mut headset.buds, [bud(l, lc), bud(r, rc)]),
        [0x23 | 0x25, 0x0a, level, charging, ..] => set(&mut headset.case, battery(level, charging)),
        [0x13 | 0x15, 0x02, id, ..] => {
            headset.codec = codec(id);
            true
        }
        // An XM6 answers this one with zeros; its real state has a type of its own.
        [0x67 | 0x69, 0x17, _, on, ambient, voice, level] => {
            let adaptive = headset.noise.is_some_and(|noise| matches!(noise.shape, NoiseShape::Adaptive { .. }));
            !adaptive && noise(headset, mode(on, ambient, None), voice == 0x01, level, NoiseShape::Plain)
        }
        [0x67 | 0x69, 0x17, _, on, ambient, wind, voice, level] => {
            noise(headset, mode(on, ambient, Some(wind)), voice == 0x01, level, NoiseShape::Wind)
        }
        [0x67 | 0x69, 0x19, _, on, ambient, voice, level, auto, sensitivity] => {
            noise(headset, mode(on, ambient, None), voice == 0x01, level, NoiseShape::Adaptive { auto, sensitivity })
        }
        [0x67 | 0x69, 0x30, id] => set(&mut headset.button, id),
        [0x57 | 0x59, 0x00 | 0x04, preset, count, ref steps @ ..] if steps.len() == usize::from(count) => {
            equalizer(headset, preset, steps)
        }
        [0xe7 | 0xe9, 0x01, value, ..] => set(&mut headset.dsee, value == 0x01),
        [0xe7 | 0xe9, 0x02, value] => set(&mut headset.quality, value == 0x00),
        [0xf7 | 0xf9, 0x0c, value, ..] => set(&mut headset.speak_to_chat, value == 0x00),
        [0xf7 | 0xf9, 0x01, value] => set(&mut headset.wear_pause, value == 0x00),
        [0x27 | 0x29, 0x05, active, ..] => set(&mut headset.power_off, active),
        [0xd7 | 0xd9, 0xd2, _, value] => set(&mut headset.touch, value == 0x00),
        [0xa7 | 0xa9, 0x20, level] => set(&mut headset.volume, level.min(30)),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn xm3() -> Headset {
        Headset::new("WH-1000XM3", V1)
    }

    fn xm5() -> Headset {
        Headset::new("WH-1000XM5", V2)
    }

    fn wind(mode: NoiseMode, level: u8) -> Noise {
        Noise { mode, level, voice: false, shape: NoiseShape::Wind }
    }

    fn payload(command: Command, dialect: Dialect) -> Vec<u8> {
        command.encode(dialect).expect("the dialect has it").1
    }

    #[test]
    fn xm3_noise_modes_match_the_ones_checked_on_hardware() {
        let sent = |mode, level| payload(Command::Noise(wind(mode, level)), V1);
        assert_eq!(sent(NoiseMode::Canceling, 12), [0x68, 0x02, 0x11, 0x01, 0x02, 0x01, 0x00, 0x00]);
        assert_eq!(sent(NoiseMode::Wind, 12), [0x68, 0x02, 0x11, 0x01, 0x01, 0x01, 0x00, 0x01]);
        assert_eq!(sent(NoiseMode::Ambient, 12), [0x68, 0x02, 0x11, 0x01, 0x00, 0x01, 0x00, 0x0c]);
        assert_eq!(sent(NoiseMode::Off, 12), [0x68, 0x02, 0x00, 0x01, 0x00, 0x01, 0x00, 0xff]);
    }

    #[test]
    fn xm3_reports_its_noise_mode_and_the_level_survives_other_modes() {
        let mut headset = xm3();
        assert!(read(&mut headset, Kind::Table1, &[0x69, 0x02, 0x01, 0x02, 0x00, 0x01, 0x00, 0x0c]));
        assert_eq!(headset.noise, Some(wind(NoiseMode::Ambient, 12)));
        assert!(read(&mut headset, Kind::Table1, &[0x67, 0x02, 0x01, 0x02, 0x02, 0x01, 0x00, 0x00]));
        assert_eq!(headset.noise, Some(wind(NoiseMode::Canceling, 12)));
        assert!(read(&mut headset, Kind::Table1, &[0x67, 0x02, 0x00, 0x02, 0x00, 0x01, 0x00, 0xff]));
        assert_eq!(headset.noise, Some(wind(NoiseMode::Off, 12)));
    }

    #[test]
    fn xm3_identity_battery_and_codec() {
        let mut headset = xm3();
        headset.model.clear();
        read(&mut headset, Kind::Table1, b"\x05\x01\x0aWH-1000XM3");
        read(&mut headset, Kind::Table1, b"\x05\x02\x054.5.2");
        read(&mut headset, Kind::Table1, &[0x11, 0x00, 80, 0x01]);
        read(&mut headset, Kind::Table1, &[0x19, 0x00, 0x10]);
        assert_eq!(headset.model, "WH-1000XM3");
        assert_eq!(headset.firmware.as_deref(), Some("4.5.2"));
        assert_eq!(headset.battery, Some(Battery { level: 80, charging: true }));
        assert!(headset.effects_blocked(), "LDAC keeps the equalizer out of reach");
    }

    #[test]
    fn the_two_tables_do_not_mix() {
        let mut headset = xm3();
        read(&mut headset, Kind::Table2, &[0x47, 0x01, 0x01, 0x01]);
        assert_eq!((headset.voice_guidance, headset.surround), (Some(true), None));
        read(&mut headset, Kind::Table1, &[0x47, 0x01, 0x02]);
        assert_eq!(headset.surround, Some(0x02));
    }

    #[test]
    fn equalizers_round_trip_in_both_dialects() {
        let five = Bands::Five { bass: 10, bands: [-10, 0, 1, -1, 5] };
        assert_eq!(payload(Command::Bands(five), V1), [0x58, 0x01, 0xff, 6, 20, 0, 10, 11, 9, 15]);
        let mut headset = xm3();
        read(&mut headset, Kind::Table1, &[0x59, 0x01, 0xa0, 6, 20, 0, 10, 11, 9, 15]);
        assert_eq!(headset.equalizer, Some(Equalizer { preset: MANUAL, bands: five }));

        let ten = Bands::Ten([-6, -5, -4, -3, 0, 1, 2, 3, 4, 6]);
        assert_eq!(payload(Command::Bands(ten), V2)[..4], [0x58, 0x04, 0xa0, 10]);
        let mut headset = xm5();
        read(&mut headset, Kind::Table1, &[0x57, 0x04, 0xa0, 10, 0, 1, 2, 3, 6, 7, 8, 9, 10, 12]);
        assert_eq!(headset.equalizer.map(|equalizer| equalizer.bands), Some(ten));
    }

    #[test]
    fn xm5_noise_control() {
        let mut headset = xm5();
        read(&mut headset, Kind::Table1, &[0x67, 0x17, 0x01, 0x01, 0x01, 0x01, 0x0f]);
        let noise = Noise { mode: NoiseMode::Ambient, level: 15, voice: true, shape: NoiseShape::Plain };
        assert_eq!(headset.noise, Some(noise));
        let off = Noise { mode: NoiseMode::Off, ..noise };
        assert_eq!(payload(Command::Noise(off), V2), [0x68, 0x17, 0x01, 0x00, 0x00, 0x01, 0x0f]);
    }

    #[test]
    fn an_xm6_keeps_its_own_noise_message_and_its_auto_ambient_bytes() {
        let mut headset = Headset::new("WH-1000XM6", V2);
        read(&mut headset, Kind::Table1, &[0x67, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00]);
        read(&mut headset, Kind::Table1, &[0x67, 0x19, 0x01, 0x01, 0x00, 0x00, 0x14, 0x01, 0x02]);
        read(&mut headset, Kind::Table1, &[0x67, 0x17, 0x00, 0x00, 0x00, 0x00, 0x00]);
        let noise = headset.noise.expect("it reported one");
        assert_eq!((noise.mode, noise.level), (NoiseMode::Canceling, 20));
        let ambient = Noise { mode: NoiseMode::Ambient, ..noise };
        assert_eq!(payload(Command::Noise(ambient), V2), [0x68, 0x19, 0x01, 0x01, 0x01, 0x00, 0x14, 0x01, 0x02]);
    }

    #[test]
    fn switches_are_inverted_in_the_newer_dialect() {
        assert_eq!(payload(Command::Touch(true), V1), [0xd8, 0xd2, 0x01, 0x01]);
        assert_eq!(payload(Command::Touch(true), V2), [0xd8, 0xd2, 0x00, 0x00]);
        assert_eq!(payload(Command::SpeakToChat(true), V2), [0xf8, 0x0c, 0x00, 0x01]);
        let mut headset = xm5();
        read(&mut headset, Kind::Table1, &[0xf7, 0x0c, 0x01, 0x01]);
        assert_eq!(headset.speak_to_chat, Some(false));
    }

    #[test]
    fn disabling_the_power_off_timer_keeps_one_to_go_back_to() {
        assert_eq!(payload(Command::PowerOffAfter(0x11), V1), [0xf8, 0x04, 0x01, 0x11, 0x00]);
        assert_eq!(payload(Command::PowerOffAfter(0x02), V1), [0xf8, 0x04, 0x01, 0x02, 0x02]);
    }

    #[test]
    fn earbuds_show_the_lower_battery() {
        let mut headset = Headset::new("WF-1000XM5", V2);
        read(&mut headset, Kind::Table1, &[0x23, 0x09, 70, 0, 55, 0]);
        assert_eq!(headset.charge().map(|battery| battery.level), Some(55));
        read(&mut headset, Kind::Table1, &[0x25, 0x09, 70, 0, 0, 0]);
        assert_eq!(headset.charge().map(|battery| battery.level), Some(70));
    }

    #[test]
    fn nonsense_is_ignored() {
        for dialect in [V1, V2] {
            let mut headset = Headset::new("", dialect);
            let before = headset.clone();
            for first in 0..=255u8 {
                read(&mut headset, Kind::Table1, &[first]);
                read(&mut headset, Kind::Table2, &[first]);
            }
            assert!(!read(&mut headset, Kind::Table1, &[]));
            assert_eq!(headset, before);
        }
    }
}
