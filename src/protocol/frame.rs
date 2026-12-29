//! Framing on the wire, the same for every Sony headset:
//!
//! ```text
//! 0x3E | kind | sequence | length (u32, big endian) | payload | checksum | 0x3C
//! ```
//!
//! Between the markers, 0x3C, 0x3D and 0x3E are escaped as `0x3D, byte & 0xEF`. The checksum is
//! the wrapping sum of everything before it.

const START: u8 = 0x3e;
const END: u8 = 0x3c;
const ESCAPE: u8 = 0x3d;
/// Longer than anything a headset sends: a frame that grows past it lost its end marker.
const LONGEST: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Ack,
    /// The main command table.
    Table1,
    /// The second one. Its opcodes overlap the first's.
    Table2,
    Other(u8),
}

impl Kind {
    fn code(self) -> u8 {
        match self {
            Kind::Ack => 0x01,
            Kind::Table1 => 0x0c,
            Kind::Table2 => 0x0e,
            Kind::Other(code) => code,
        }
    }

    fn from_code(code: u8) -> Kind {
        match code {
            0x01 => Kind::Ack,
            0x0c => Kind::Table1,
            0x0e => Kind::Table2,
            code => Kind::Other(code),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub kind: Kind,
    pub sequence: u8,
    pub payload: Vec<u8>,
}

impl Frame {
    /// The acknowledgment of a frame numbered `sequence`.
    pub fn ack(sequence: u8) -> Frame {
        Frame { kind: Kind::Ack, sequence: 1 - (sequence & 1), payload: Vec::new() }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut body = vec![self.kind.code(), self.sequence];
        body.extend((self.payload.len() as u32).to_be_bytes());
        body.extend(&self.payload);
        body.push(checksum(&body));
        let mut bytes = vec![START];
        for byte in body {
            if (END..=START).contains(&byte) {
                bytes.extend([ESCAPE, byte & 0xef]);
            } else {
                bytes.push(byte);
            }
        }
        bytes.push(END);
        bytes
    }

    /// Reads what's between the markers, already unescaped. None if it's damaged.
    fn decode(body: &[u8]) -> Option<Frame> {
        let (&sum, body) = body.split_last()?;
        let (header, payload) = body.split_at_checked(6)?;
        let length = u32::from_be_bytes(header[2..6].try_into().ok()?) as usize;
        (sum == checksum(body) && length == payload.len()).then(|| Frame {
            kind: Kind::from_code(header[0]),
            sequence: header[1],
            payload: payload.to_vec(),
        })
    }
}

fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0, |sum, byte| sum.wrapping_add(*byte))
}

/// Puts frames back together from however the bytes arrive.
#[derive(Default)]
pub struct Reader {
    /// The frame being read, once its start marker came.
    body: Option<Vec<u8>>,
    escaped: bool,
}

impl Reader {
    /// The frames that `bytes` completes. Damaged ones are dropped: the headset sends an
    /// unacknowledged frame again.
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Frame> {
        let mut frames = Vec::new();
        for &byte in bytes {
            match (byte, self.body.as_mut()) {
                (START, _) => {
                    self.body = Some(Vec::new());
                    self.escaped = false;
                }
                (END, Some(body)) => {
                    frames.extend(Frame::decode(body));
                    self.body = None;
                }
                (ESCAPE, Some(_)) => self.escaped = true,
                (byte, Some(body)) if body.len() < LONGEST => {
                    body.push(if std::mem::take(&mut self.escaped) { byte | 0x10 } else { byte });
                }
                (_, Some(_)) => self.body = None,
                (_, None) => {}
            }
        }
        frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(payload: &[u8]) -> Frame {
        Frame { kind: Kind::Table1, sequence: 0, payload: payload.to_vec() }
    }

    #[test]
    fn encodes_a_known_frame() {
        // Asks for the noise control state; bytes as other clients send them.
        assert_eq!(frame(&[0x66, 0x02]).encode(), [0x3e, 0x0c, 0x00, 0x00, 0x00, 0x00, 0x02, 0x66, 0x02, 0x76, 0x3c]);
    }

    #[test]
    fn escapes_markers_and_reads_them_back() {
        let original = frame(&[0x3c, 0x3d, 0x3e, 0x10]);
        let bytes = original.encode();
        assert_eq!(&bytes[7..13], [0x3d, 0x2c, 0x3d, 0x2d, 0x3d, 0x2e]);
        assert_eq!(Reader::default().push(&bytes), [original]);
    }

    #[test]
    fn reads_frames_split_and_joined_anywhere() {
        let (a, b) = (frame(&[1, 2, 0x3d]), Frame::ack(0));
        let bytes = [a.encode(), b.encode()].concat();
        let mut reader = Reader::default();
        let frames: Vec<Frame> = bytes.iter().flat_map(|byte| reader.push(&[*byte])).collect();
        assert_eq!(frames, [a, b]);
    }

    #[test]
    fn drops_damaged_frames_and_recovers() {
        let mut bytes = frame(&[1, 2, 3]).encode();
        bytes[8] ^= 0x40;
        bytes.extend(frame(&[4]).encode());
        assert_eq!(Reader::default().push(&bytes), [frame(&[4])]);
    }

    #[test]
    fn a_sum_that_is_a_marker_is_escaped_too() {
        // 0x0c + 1 + 0x2f = 0x3c.
        let original = frame(&[0x2f]);
        let bytes = original.encode();
        assert_eq!(bytes[bytes.len() - 3..], [0x3d, 0x2c, 0x3c]);
        assert_eq!(Reader::default().push(&bytes), [original]);
    }
}
