//! The conversation with one headset: one message in flight at a time, each acknowledged with
//! the sequence number to use next.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::command::{self, Command, Message};
use super::frame::{Frame, Reader};
use super::headset::{Dialect, Headset};

/// How long the headset gets to acknowledge a message.
const PATIENCE: Duration = Duration::from_millis(1000);
/// How often a message goes out before it's given up.
const TRIES: u32 = 4;
const BATTERY_EVERY: Duration = Duration::from_secs(120);

#[derive(Clone, Debug)]
struct Outgoing {
    message: Message,
    /// The change it makes, unless it's a question.
    command: Option<Command>,
}

#[derive(Debug)]
struct InFlight {
    outgoing: Outgoing,
    since: Instant,
    tries: u32,
}

pub struct Session {
    dialect: Dialect,
    sequence: u8,
    reader: Reader,
    waiting: VecDeque<Outgoing>,
    in_flight: Option<InFlight>,
    /// The question a change of the user's is about to raise.
    expecting: Option<u8>,
    battery_at: Instant,
    /// Messages in a row the headset never acknowledged.
    unanswered: u32,
}

impl Session {
    /// A session that opens by asking the headset everything the app can show.
    pub fn new(dialect: Dialect, now: Instant) -> Session {
        let questions = command::questions(dialect);
        Session {
            dialect,
            sequence: 0,
            reader: Reader::default(),
            waiting: questions.into_iter().map(|message| Outgoing { message, command: None }).collect(),
            in_flight: None,
            expecting: None,
            battery_at: now + BATTERY_EVERY,
            unanswered: 0,
        }
    }

    /// Queues a change. One that's still waiting and that this one supersedes is dropped, so
    /// dragging a slider never piles up.
    pub fn send(&mut self, command: Command) {
        let Some(message) = command.encode(self.dialect) else { return };
        if let Some(question) = command.confirms() {
            self.expecting = Some(question);
        }
        self.waiting.retain(|waiting| !waiting.command.is_some_and(|waiting| command.replaces(&waiting)));
        // Changes go before any questions left.
        let at = self.waiting.iter().position(|waiting| waiting.command.is_none()).unwrap_or(self.waiting.len());
        let opening = self.in_flight.is_none() && self.sequence == 0 && at == 0 && self.waiting.len() > 3;
        let at = if opening { 3 } else { at };
        self.waiting.insert(at, Outgoing { message, command: Some(command) });
        if let Some(message) = command.check() {
            self.waiting.insert(at + 1, Outgoing { message, command: None });
        }
    }

    /// Whether a change of the user's hasn't reached the headset, so what it reports is old.
    pub fn settling(&self) -> bool {
        self.waiting.iter().any(|waiting| waiting.command.is_some())
    }

    /// Takes in bytes from the headset, updating `headset`. Returns what to write back, and
    /// whether anything changed.
    pub fn receive(&mut self, bytes: &[u8], headset: &mut Headset) -> (Vec<Vec<u8>>, bool) {
        let (mut writes, mut changed) = (Vec::new(), false);
        for frame in self.reader.push(bytes) {
            if frame.kind == super::frame::Kind::Ack {
                self.sequence = frame.sequence & 1;
                self.in_flight = None;
                self.unanswered = 0;
                continue;
            }
            writes.push(Frame::ack(frame.sequence).encode());
            if let Some(question) = command::alert(frame.kind, &frame.payload) {
                let yes = self.expecting.take_if(|expected| *expected == question).is_some();
                self.waiting.push_front(Outgoing { message: command::answer(question, yes), command: None });
                continue;
            }
            // Reports from before a pending change would make its control jump back.
            if !self.settling() {
                changed |= command::read(headset, frame.kind, &frame.payload);
            }
        }
        (writes, changed)
    }

    /// The next frame to write, if it's time for one.
    pub fn poll(&mut self, now: Instant) -> Option<Vec<u8>> {
        if now >= self.battery_at {
            self.battery_at = now + BATTERY_EVERY;
            let questions = command::battery_questions(self.dialect);
            self.waiting.extend(questions.into_iter().map(|message| Outgoing { message, command: None }));
        }
        if let Some(in_flight) = &mut self.in_flight {
            if now.duration_since(in_flight.since) < PATIENCE {
                return None;
            }
            // Either the message or its acknowledgment got lost. If the numbers are out of step,
            // the other one gets through.
            self.sequence ^= 1;
            if in_flight.tries < TRIES {
                in_flight.tries += 1;
                in_flight.since = now;
                let message = in_flight.outgoing.message.clone();
                return Some(self.frame(message));
            }
            self.in_flight = None;
            self.unanswered += 1;
        }
        let outgoing = self.waiting.pop_front()?;
        let message = outgoing.message.clone();
        self.in_flight = Some(InFlight { outgoing, since: now, tries: 1 });
        Some(self.frame(message))
    }

    /// How long until [`Session::poll`] has something to do, if nothing arrives before.
    pub fn patience(&self, now: Instant) -> Duration {
        let due = match &self.in_flight {
            Some(in_flight) => in_flight.since + PATIENCE,
            None if !self.waiting.is_empty() => now,
            None => self.battery_at,
        };
        due.saturating_duration_since(now)
    }

    /// The headset stopped acknowledging altogether: the link is dead even if it looks open.
    pub fn lost(&self) -> bool {
        self.unanswered >= 2
    }

    fn frame(&self, (kind, payload): Message) -> Vec<u8> {
        Frame { kind, sequence: self.sequence, payload }.encode()
    }
}

#[cfg(test)]
mod tests {
    use super::super::frame::Kind;
    use super::super::headset::{Noise, NoiseMode, NoiseShape};
    use super::*;

    fn decode(bytes: &[u8]) -> Frame {
        Reader::default().push(bytes).pop().expect("a whole frame")
    }

    /// A headset that acknowledges everything and answers from a script.
    struct Fake {
        session: Session,
        headset: Headset,
        now: Instant,
        heard: Vec<Vec<u8>>,
    }

    impl Fake {
        fn new() -> Fake {
            let now = Instant::now();
            Fake { session: Session::new(Dialect::V1, now), headset: Headset::new("", Dialect::V1), now, heard: Vec::new() }
        }

        fn run(&mut self, answer: impl Fn(&[u8]) -> Option<Vec<u8>>) {
            while let Some(bytes) = self.session.poll(self.now) {
                let frame = decode(&bytes);
                self.heard.push(frame.payload.clone());
                let mut reply = Frame::ack(frame.sequence).encode();
                if let Some(payload) = answer(&frame.payload) {
                    reply.extend(Frame { kind: frame.kind, sequence: 1, payload }.encode());
                }
                self.session.receive(&reply, &mut self.headset);
            }
        }
    }

    fn noise(level: u8) -> Command {
        Command::Noise(Noise { mode: NoiseMode::Ambient, level, voice: false, shape: NoiseShape::Wind })
    }

    #[test]
    fn opens_with_the_handshake_and_fills_in_the_state() {
        let mut fake = Fake::new();
        fake.run(|question| match question {
            [0x04, 0x01] => Some(b"\x05\x01\x0aWH-1000XM3".to_vec()),
            [0x10, 0x00] => Some(vec![0x11, 0x00, 90, 0x00]),
            _ => None,
        });
        assert_eq!(fake.heard[..3], [[0x00, 0x00], [0x02, 0x00], [0x06, 0x00]]);
        assert_eq!(fake.headset.model, "WH-1000XM3");
        assert_eq!(fake.headset.battery.map(|battery| battery.level), Some(90));
        assert_eq!(fake.headset.surround, None, "it never answered, so the app doesn't offer it");
    }

    #[test]
    fn sends_one_message_at_a_time_with_the_acknowledged_number() {
        let (now, mut headset) = (Instant::now(), Headset::new("", Dialect::V1));
        let mut session = Session::new(Dialect::V1, now);
        let first = decode(&session.poll(now).expect("the handshake"));
        assert_eq!(first.sequence, 0);
        assert_eq!(session.poll(now), None, "nothing goes out before the acknowledgment");
        // The headset numbers its own frames separately.
        let report = Frame { kind: Kind::Table1, sequence: 0, payload: vec![0x13, 0x00, 50, 0] };
        let (writes, changed) = session.receive(&report.encode(), &mut headset);
        assert_eq!((writes, changed), (vec![Frame::ack(0).encode()], true));
        assert_eq!(session.poll(now), None);
        session.receive(&Frame::ack(0).encode(), &mut headset);
        assert_eq!(decode(&session.poll(now).expect("the next question")).sequence, 1);
    }

    #[test]
    fn a_lost_acknowledgment_flips_the_number_and_a_dead_link_shows() {
        let now = Instant::now();
        let mut session = Session::new(Dialect::V1, now);
        let first = decode(&session.poll(now).expect("the handshake"));
        let again = decode(&session.poll(now + PATIENCE).expect("a second try"));
        assert_eq!((again.payload.clone(), again.sequence), (first.payload.clone(), 1 - first.sequence));
        (2..=2 * TRIES + 1).for_each(|i| {
            session.poll(now + PATIENCE * i);
        });
        assert!(session.lost());
    }

    #[test]
    fn dragging_a_slider_sends_only_the_latest_value() {
        let mut fake = Fake::new();
        fake.run(|_| None);
        fake.heard.clear();
        // One goes out; the rest replace each other while it's in flight.
        fake.session.send(noise(5));
        let bytes = fake.session.poll(fake.now).expect("the first value");
        (6..=15).for_each(|level| fake.session.send(noise(level)));
        fake.session.receive(&Frame::ack(decode(&bytes).sequence).encode(), &mut fake.headset);
        fake.run(|_| None);
        assert_eq!(fake.heard.len(), 1);
        assert_eq!(fake.heard[0].last(), Some(&15));
    }

    #[test]
    fn changes_go_before_questions_but_after_the_handshake() {
        let mut fake = Fake::new();
        fake.session.send(noise(9));
        fake.run(|_| None);
        assert_eq!(fake.heard[2], [0x06, 0x00]);
        assert_eq!(fake.heard[3][0], 0x68);
    }

    #[test]
    fn a_position_the_headset_turns_down_goes_back() {
        for (knows, expected) in [(true, 0x13), (false, 0x11)] {
            let mut fake = Fake::new();
            fake.run(|_| None);
            fake.heard.clear();
            fake.headset.position = Some(0x11);
            let command = Command::Position(0x13);
            command.apply(&mut fake.headset);
            fake.session.send(command);
            fake.run(|message| (message == [0x46, 0x02]).then(|| vec![0x47, 0x02, if knows { 0x13 } else { 0x11 }]));
            assert_eq!(fake.heard, [vec![0x48, 0x02, 0x13], vec![0x46, 0x02]]);
            assert_eq!(fake.headset.position, Some(expected));
        }
    }

    #[test]
    fn says_yes_only_to_what_the_user_asked_for() {
        let ask = |fake: &mut Fake, question| {
            let alert = Frame { kind: Kind::Table1, sequence: 0, payload: vec![0x99, 0x01, question, 0x01] };
            fake.session.receive(&alert.encode(), &mut fake.headset);
            fake.heard.clear();
            fake.run(|_| None);
            fake.heard[0].clone()
        };
        let mut fake = Fake::new();
        fake.run(|_| None);
        assert_eq!(ask(&mut fake, 0x01), [0x98, 0x01, 0x01, 0x00]);
        fake.session.send(Command::Quality(false));
        fake.run(|_| None);
        assert_eq!(ask(&mut fake, 0x01), [0x98, 0x01, 0x01, 0x01]);
        assert_eq!(ask(&mut fake, 0x01), [0x98, 0x01, 0x01, 0x00], "only once");
    }
}
