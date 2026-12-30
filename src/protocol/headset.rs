//! What the app knows about a headset. Every setting is `None` until the headset reports it, so
//! the app only shows controls the model really has.

/// Which of Sony's two command sets a headset speaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    /// WH-1000XM2 to XM4, WF-1000XM3 and others of their time.
    V1,
    /// WH-1000XM5 and later, WF-1000XM4 and later, and the LinkBuds.
    V2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    /// Percent.
    pub level: u8,
    pub charging: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoiseMode {
    Canceling,
    Wind,
    Ambient,
    Off,
}

impl NoiseMode {
    /// The mode the headset's own button goes to from this one.
    pub fn next(self) -> NoiseMode {
        match self {
            NoiseMode::Canceling | NoiseMode::Wind => NoiseMode::Ambient,
            NoiseMode::Ambient => NoiseMode::Off,
            NoiseMode::Off => NoiseMode::Canceling,
        }
    }
}

/// How a headset writes its noise control message. Read from its replies, so that changes go
/// back in the same shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoiseShape {
    /// Noise canceling is on or off.
    Plain,
    /// It can also be tuned for wind.
    Wind,
    /// With Auto Ambient Sound's two bytes, which go back as they came (XM6).
    Adaptive { auto: u8, sensitivity: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Noise {
    pub mode: NoiseMode,
    /// The ambient sound level. Kept while another mode is on.
    pub level: u8,
    pub voice: bool,
    pub shape: NoiseShape,
}

/// Equalizer bands as the headset has them: ±10 in five bands and Clear Bass, or ±6 in ten.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bands {
    Five { bass: i8, bands: [i8; 5] },
    Ten([i8; 10]),
}

impl Bands {
    /// Every slider, Clear Bass first when there is one.
    pub fn values(&self) -> Vec<i8> {
        match self {
            Bands::Five { bass, bands } => std::iter::once(*bass).chain(*bands).collect(),
            Bands::Ten(bands) => bands.to_vec(),
        }
    }

    pub fn labels(&self) -> &'static [&'static str] {
        match self {
            Bands::Five { .. } => &["Bass", "400", "1k", "2.5k", "6.3k", "16k"],
            Bands::Ten(_) => &["31", "63", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"],
        }
    }

    pub fn limit(&self) -> i8 {
        match self {
            Bands::Five { .. } => 10,
            Bands::Ten(_) => 6,
        }
    }

    /// These bands with slider `index` at `value`.
    pub fn with(mut self, index: usize, value: i8) -> Bands {
        let value = value.clamp(-self.limit(), self.limit());
        match &mut self {
            Bands::Five { bass, .. } if index == 0 => *bass = value,
            Bands::Five { bands, .. } => bands[index - 1] = value,
            Bands::Ten(bands) => bands[index] = value,
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Equalizer {
    pub preset: u8,
    pub bands: Bands,
}

/// Preset ids and names, the same in both dialects.
pub const PRESETS: [(u8, &str); 12] = [
    (0x00, "Off"),
    (0x10, "Bright"),
    (0x11, "Excited"),
    (0x12, "Mellow"),
    (0x13, "Relaxed"),
    (0x14, "Vocal"),
    (0x15, "Treble Boost"),
    (0x16, "Bass Boost"),
    (0x17, "Speech"),
    (0xa0, "Manual"),
    (0xa1, "Custom 1"),
    (0xa2, "Custom 2"),
];
/// The preset that moving a band switches to.
pub const MANUAL: u8 = 0xa0;

pub fn preset_name(id: u8) -> &'static str {
    match id {
        0x30 => "Heavy",
        0x31 => "Clear",
        0x32 => "Hard",
        0x33 => "Soft",
        id => PRESETS.iter().find(|preset| preset.0 == id).map_or("Custom", |preset| preset.1),
    }
}

pub const SURROUND: [(u8, &str); 5] =
    [(0x00, "Off"), (0x01, "Outdoor Festival"), (0x02, "Arena"), (0x03, "Concert Hall"), (0x04, "Club")];

/// Left is 1, right is 2, both are 3, and the rear adds 0x10. Sony's app has no plain rear, so
/// that one follows from the others; a headset that doesn't know it keeps the position it had.
pub const SOUND_POSITION: [(u8, &str); 7] = [
    (0x00, "Off"),
    (0x03, "Front"),
    (0x01, "Front Left"),
    (0x02, "Front Right"),
    (0x13, "Rear"),
    (0x11, "Rear Left"),
    (0x12, "Rear Right"),
];

/// What the connection favors. The ids are the app's own.
pub const PRIORITY: [(u8, &str); 2] = [(1, "Sound Quality"), (0, "Stable Connection")];

/// Automatic power off. The ids are the same in both dialects.
pub const POWER_OFF_TIMERS: [(u8, &str); 5] =
    [(0x00, "After 5 Minutes"), (0x01, "After 30 Minutes"), (0x02, "After 1 Hour"), (0x03, "After 3 Hours"), (0x11, "Never")];
/// For headsets that know when they're worn.
pub const POWER_OFF_WORN: [(u8, &str); 2] = [(0x10, "When Taken Off"), (0x11, "Never")];

/// What the NC/AMBIENT button does (v1).
pub const BUTTON_ACTION: [(u8, &str); 3] = [(0x00, "Noise Control"), (0x01, "Google Assistant"), (0x02, "Amazon Alexa")];
/// What the noise control button switches between (v2).
pub const BUTTON_CYCLE: [(u8, &str); 4] =
    [(0x01, "NC, Ambient and Off"), (0x02, "NC and Ambient"), (0x03, "NC and Off"), (0x04, "Ambient and Off")];

/// The color a headset says it comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finish(pub u8);

/// The noise canceling optimizer's progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Optimizer {
    #[default]
    Idle,
    MeasuringFit,
    MeasuringPressure,
    Finishing,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Headset {
    pub model: String,
    pub dialect: Dialect,
    pub firmware: Option<String>,
    pub color: Option<Finish>,
    pub battery: Option<Battery>,
    /// Left and right, for earbuds.
    pub buds: Option<[Option<Battery>; 2]>,
    pub case: Option<Battery>,
    pub codec: Option<&'static str>,
    pub noise: Option<Noise>,
    /// The highest ambient sound level.
    pub ambient_max: u8,
    pub equalizer: Option<Equalizer>,
    /// DSEE HX or DSEE Extreme.
    pub dsee: Option<bool>,
    pub surround: Option<u8>,
    pub position: Option<u8>,
    /// Sound quality over a stable connection.
    pub quality: Option<bool>,
    pub speak_to_chat: Option<bool>,
    pub wear_pause: Option<bool>,
    pub power_off: Option<u8>,
    pub button: Option<u8>,
    pub touch: Option<bool>,
    pub voice_guidance: Option<bool>,
    /// 0 to 30.
    pub volume: Option<u8>,
    pub playing: Option<bool>,
    pub optimizer: Option<Optimizer>,
}

impl Headset {
    pub fn new(model: impl Into<String>, dialect: Dialect) -> Headset {
        Headset {
            model: model.into(),
            dialect,
            firmware: None,
            color: None,
            battery: None,
            buds: None,
            case: None,
            codec: None,
            noise: None,
            ambient_max: if dialect == Dialect::V1 { 19 } else { 20 },
            equalizer: None,
            dsee: None,
            surround: None,
            position: None,
            quality: None,
            speak_to_chat: None,
            wear_pause: None,
            power_off: None,
            button: None,
            touch: None,
            voice_guidance: None,
            volume: None,
            playing: None,
            optimizer: None,
        }
    }

    /// The level to show for the whole headset: the lower of two earbuds.
    pub fn charge(&self) -> Option<Battery> {
        self.battery.or_else(|| self.buds?.into_iter().flatten().min_by_key(|bud| bud.level))
    }

    /// The modes its noise control has.
    pub fn noise_modes(&self) -> &'static [NoiseMode] {
        use NoiseMode::*;
        match self.noise.map(|noise| noise.shape) {
            None => &[],
            Some(NoiseShape::Wind) => &[Canceling, Wind, Ambient, Off],
            Some(_) => &[Canceling, Ambient, Off],
        }
    }

    /// The lowest ambient sound level. The first steps are other modes on a WH-1000XM3.
    pub fn ambient_min(&self) -> u8 {
        if self.dialect == Dialect::V1 { 2 } else { 1 }
    }

    /// Whether the equalizer and surround are out of reach. An older headset can't run them on
    /// LDAC, and asks to change the connection instead.
    pub fn effects_blocked(&self) -> bool {
        self.dialect == Dialect::V1 && self.codec == Some("LDAC")
    }

    pub fn power_off_choices(&self) -> &'static [(u8, &'static str)] {
        if self.wear_pause.is_some() { &POWER_OFF_WORN } else { &POWER_OFF_TIMERS }
    }

    pub fn button_choices(&self) -> &'static [(u8, &'static str)] {
        match self.dialect {
            Dialect::V1 => &BUTTON_ACTION,
            Dialect::V2 => &BUTTON_CYCLE,
        }
    }

    pub fn dsee_name(&self) -> &'static str {
        // Everything after the third generation has the newer one.
        if ["XM2", "XM3"].iter().any(|old| self.model.contains(old)) { "DSEE HX" } else { "DSEE Extreme" }
    }

    /// Whether it runs the last firmware Sony made for it. False when it doesn't, or when there may
    /// be newer ones: Sony closed the book on these models in 2020.
    pub fn firmware_is_final(&self) -> bool {
        ["WH-1000XM2", "WH-1000XM3", "WI-1000X"].contains(&self.model.as_str()) && self.firmware.as_deref() == Some("4.5.2")
    }

    /// Whether the headset takes a power off command. The WH-1000XM2 and XM3 don't.
    pub fn turns_off(&self) -> bool {
        !["1000XM2", "1000XM3"].iter().any(|old| self.model.contains(old))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_model_sony_is_done_with_has_a_last_firmware() {
        let on = |model: &str, version: &str| Headset { firmware: Some(version.into()), ..Headset::new(model, Dialect::V1) };
        assert!(on("WH-1000XM3", "4.5.2").firmware_is_final());
        assert!(!on("WH-1000XM3", "4.1.1").firmware_is_final());
        assert!(!on("WH-1000XM4", "4.5.2").firmware_is_final());
    }
}
