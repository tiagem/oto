//! The colors the model comes in.

use crate::protocol::Finish;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shade {
    #[default]
    Black,
    Silver,
    Blue,
    Green,
    Red,
    Pink,
}

impl Shade {
    pub const ALL: [Shade; 6] = [Shade::Black, Shade::Silver, Shade::Blue, Shade::Green, Shade::Red, Shade::Pink];

    pub fn name(self) -> &'static str {
        match self {
            Shade::Black => "Black",
            Shade::Silver => "Silver",
            Shade::Blue => "Midnight Blue",
            Shade::Green => "Forest Green",
            Shade::Red => "Burgundy",
            Shade::Pink => "Smoky Pink",
        }
    }

    /// The plastic in linear light, and how light it is, from 0 to 1: pale headphones have darker
    /// copper and softer contrasts.
    pub fn plastic(self) -> [f32; 4] {
        match self {
            Shade::Black => [0.0215, 0.0220, 0.0235, 0.0],
            Shade::Silver => [0.385, 0.350, 0.300, 1.0],
            Shade::Blue => [0.012, 0.022, 0.054, 0.0],
            Shade::Green => [0.017, 0.050, 0.034, 0.0],
            Shade::Red => [0.110, 0.010, 0.020, 0.0],
            Shade::Pink => [0.440, 0.255, 0.225, 0.9],
        }
    }

    /// The color to pick it by, in sRGB.
    pub fn swatch(self) -> u32 {
        match self {
            Shade::Black => 0x2b_2b2e,
            Shade::Silver => 0xc9_c2b6,
            Shade::Blue => 0x2a_3a5e,
            Shade::Green => 0x2f_6350,
            Shade::Red => 0x8c_2438,
            Shade::Pink => 0xd9_aba2,
        }
    }

    /// The closest one to what a headset says it is.
    pub fn of(finish: Finish) -> Shade {
        match finish.0 & 0x0f {
            // White, silver, yellow, gold and cream.
            0x02 | 0x03 | 0x07 | 0x0a | 0x0b => Shade::Silver,
            0x04 => Shade::Red,
            0x05 => Shade::Blue,
            0x06 => Shade::Pink,
            0x08 => Shade::Green,
            _ => Shade::Black,
        }
    }
}
