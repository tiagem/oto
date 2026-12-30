//! The link to the headphones over IOBluetooth, on a thread of its own.
//!
//! IOBluetooth delivers a channel's data through a delegate on whatever queue it likes, so the
//! delegate only passes it on. The thread sleeps on one queue that carries the app's requests
//! and the headset's bytes alike, and wakes for nothing else.

use std::ffi::c_void;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send, sel};
use objc2_core_bluetooth::{CBCentralManager, CBManager, CBManagerAuthorization};
use objc2_foundation::{NSArray, NSString};
use objc2_io_bluetooth::{
    IOBluetoothDevice, IOBluetoothHostController, IOBluetoothRFCOMMChannel, IOBluetoothRFCOMMChannelDelegate, IOBluetoothSDPUUID,
    IOBluetoothUserNotification,
};

use crate::protocol::{Command, Dialect, Headset, Session};

/// Sony's control services. A headset offers the one for its dialect.
const SERVICES: [(Dialect, [u8; 16]); 2] = [
    (Dialect::V2, [0x95, 0x6c, 0x7b, 0x26, 0xd4, 0x9a, 0x4b, 0xa8, 0xb0, 0x3f, 0xb1, 0x7d, 0x39, 0x3c, 0xb6, 0xe2]),
    (Dialect::V1, [0x96, 0xcc, 0x20, 0x3e, 0x50, 0x68, 0x46, 0xad, 0xb3, 0x2d, 0xe3, 0x16, 0xf5, 0xe0, 0x69, 0xba]),
];
/// How often to look for a headset, in case macOS doesn't say when one connects.
const LOOK_AGAIN: Duration = Duration::from_secs(3);
/// The first wait before trying a refused channel again. It doubles up to [`LOOK_AGAIN`].
const TRY_AGAIN: Duration = Duration::from_millis(20);
/// Refusals in a row before the app says nothing is connected.
const REFUSALS: u32 = 8;
/// How often to check whether the user has answered the system's prompt, or changed their mind.
const ANSWERED: Duration = Duration::from_millis(200);
/// Nothing changes until the app has macOS ask, so there's nothing to check on.
const UNASKED: Duration = Duration::from_secs(3600);
const ALLOWED_AFTER_ALL: Duration = Duration::from_secs(1);
/// How often to check whether the Mac's Bluetooth is on again.
const ON_AGAIN: Duration = Duration::from_secs(1);
const SDP_PATIENCE: Duration = Duration::from_secs(8);

/// A paired headset that isn't connected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paired {
    pub name: String,
    pub address: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// macOS hasn't asked about Bluetooth yet. It will once the app says so, with [`Request::Ask`].
    Unasked,
    /// macOS doesn't let the app use Bluetooth.
    Denied,
    /// The Mac's Bluetooth is turned off.
    Off,
    /// Nothing is connected; these could be.
    Waiting(Vec<Paired>),
    Connecting(String),
    /// Connecting to this one didn't work, most likely because it's off.
    Failed(String),
    /// What the connected headset reports. The first one arrives as soon as it's connected.
    State(Box<Headset>),
}

pub enum Request {
    /// Have macOS ask about Bluetooth.
    Ask,
    Command(Command),
    /// Connect the paired headset at this address.
    Connect(String),
    Disconnect,
}

enum Input {
    Request(Request),
    Bytes(Vec<u8>),
    Closed,
    Discovered,
    /// Some Bluetooth device connected to this Mac.
    Appeared,
}

/// Why a connected headset has no open channel.
enum Unopened {
    /// It doesn't offer Sony's control services.
    Unsupported,
    /// It turned the channel down. The first try after the app or the headset starts often is.
    Refused,
}

/// The app's end of the link.
#[derive(Clone)]
pub struct Link(Sender<Input>);

impl Link {
    pub fn send(&self, request: Request) {
        // The thread only ends with the app.
        self.0.send(Input::Request(request)).ok();
    }
}

/// Whether macOS has asked about Bluetooth before, whatever the answer was.
pub fn asked() -> bool {
    let answer = unsafe { CBManager::authorization_class() };
    answer != CBManagerAuthorization::NotDetermined
}

/// Starts the link. `report` runs on its thread.
pub fn start(report: impl Fn(Event) + Send + 'static) -> Link {
    let (inputs, queue) = mpsc::channel();
    let link = Link(inputs.clone());
    std::thread::Builder::new()
        .name("bluetooth".into())
        .spawn(move || Worker { queue, delegate: Delegate::new(inputs), report: Box::new(report), said: None }.run())
        .expect("the system can start a thread");
    link
}

struct Worker {
    queue: Receiver<Input>,
    delegate: Retained<Delegate>,
    report: Box<dyn Fn(Event) + Send>,
    /// The last event reported, to say everything once.
    said: Option<Event>,
}

/// What to do after a session ends or a wait is over.
enum Next {
    Look,
    Ask,
    Connect(String),
    /// Leave the headset be until it's gone, having just been disconnected.
    Quit,
}

impl Worker {
    fn say(&mut self, event: Event) {
        if self.said.as_ref() != Some(&event) {
            (self.report)(event.clone());
            self.said = Some(event);
        }
    }

    fn run(mut self) {
        if !self.permitted() {
            return;
        }
        // Kept for as long as the thread runs, which is as long as the app does.
        let _appearances = self.watch();
        let mut wanted: Option<String> = None;
        let mut refusals = 0;
        loop {
            let devices = headsets();
            if let Some(address) = wanted.take()
                && let Some(device) = devices.iter().find(|device| address_of(device) == address)
            {
                let name = name_of(device);
                self.say(Event::Connecting(name.clone()));
                if !unsafe { device.isConnected() } && unsafe { device.openConnection() } != 0 {
                    self.say(Event::Failed(name));
                    match self.wait(LOOK_AGAIN) {
                        Next::Look | Next::Ask => {}
                        Next::Connect(address) => wanted = Some(address),
                        Next::Quit => return,
                    }
                    continue;
                }
            }
            let connected = devices.iter().find(|device| unsafe { device.isConnected() });
            let next = match connected.map(|device| self.open(device)) {
                Some(Ok((channel, headset))) => {
                    refusals = 0;
                    let next = self.serve(&channel, headset);
                    unsafe { channel.closeChannel() };
                    next
                }
                Some(Err(Unopened::Refused)) if refusals < REFUSALS => {
                    refusals += 1;
                    self.wait(TRY_AGAIN * 2u32.pow(refusals - 1))
                }
                _ if turned_off(power(), connected.is_some()) => {
                    self.say(Event::Off);
                    refusals = 0;
                    self.wait(ON_AGAIN)
                }
                _ => {
                    let paired = devices.iter().map(|device| Paired { name: name_of(device), address: address_of(device) });
                    self.say(Event::Waiting(paired.collect()));
                    if connected.is_none() {
                        refusals = 0;
                    }
                    self.wait(LOOK_AGAIN)
                }
            };
            match next {
                Next::Look | Next::Ask => {}
                Next::Connect(address) => wanted = Some(address),
                Next::Quit => return,
            }
        }
    }

    /// Has macOS say when a device connects.
    fn watch(&self) -> Option<Retained<IOBluetoothUserNotification>> {
        // SAFETY: the delegate has the method, which takes what the notification passes.
        unsafe { IOBluetoothDevice::registerForConnectNotifications_selector(Some(&self.delegate), Some(sel!(appeared:device:))) }
    }

    /// Waits until Oto may use Bluetooth. If macOS hasn't asked yet, it does when the app wants it
    /// to: after saying what it's for.
    fn permitted(&mut self) -> bool {
        let mut wanted = false;
        let mut prompt: Option<Retained<CBCentralManager>> = None;
        loop {
            let limit = match unsafe { CBManager::authorization_class() } {
                CBManagerAuthorization::AllowedAlways => return true,
                CBManagerAuthorization::NotDetermined if !wanted => {
                    self.say(Event::Unasked);
                    UNASKED
                }
                // Making a manager brings up the system's prompt. IOBluetooth goes by the same answer.
                CBManagerAuthorization::NotDetermined => {
                    prompt.get_or_insert_with(|| unsafe { msg_send![CBCentralManager::alloc(), init] });
                    ANSWERED
                }
                // The system restarts the app if this changes, but not always.
                _ => {
                    self.say(Event::Denied);
                    ALLOWED_AFTER_ALL
                }
            };
            match self.wait(limit) {
                Next::Quit => return false,
                Next::Ask => wanted = true,
                Next::Look | Next::Connect(_) => {}
            }
        }
    }

    /// Waits for a request to connect, or for a device to. Settings have nowhere to go meanwhile.
    fn wait(&self, limit: Duration) -> Next {
        let deadline = Instant::now() + limit;
        loop {
            match self.queue.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(Input::Request(Request::Connect(address))) => return Next::Connect(address),
                Ok(Input::Request(Request::Ask)) => return Next::Ask,
                Ok(Input::Appeared) => return Next::Look,
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Next::Look,
                Err(RecvTimeoutError::Disconnected) => return Next::Quit,
            }
        }
    }

    /// Opens the control channel of a connected headset.
    fn open(&mut self, device: &IOBluetoothDevice) -> Result<(Retained<IOBluetoothRFCOMMChannel>, Headset), Unopened> {
        let (dialect, id) = service(device)
            .or_else(|| {
                self.discover(device);
                service(device)
            })
            .ok_or(Unopened::Unsupported)?;
        let name = name_of(device);
        self.say(Event::Connecting(name.clone()));
        // Whatever an earlier channel left behind.
        while self.queue.try_recv().is_ok() {}
        let mut channel = None;
        let status = unsafe { device.openRFCOMMChannelSync_withChannelID_delegate(Some(&mut channel), id, Some(&*self.delegate)) };
        let channel = channel.ok_or(Unopened::Refused)?;
        if status != 0 {
            // A channel that failed to open still has to be closed.
            unsafe { channel.closeChannel() };
            return Err(Unopened::Refused);
        }
        Ok((channel, Headset::new(name, dialect)))
    }

    /// Has the headset list its services, which macOS otherwise only does on pairing.
    fn discover(&self, device: &IOBluetoothDevice) {
        let uuids: Vec<Retained<AnyObject>> =
            // SAFETY: a UUID object is an object.
            SERVICES.iter().filter_map(|(_, uuid)| sdp_uuid(uuid)).map(|uuid| unsafe { Retained::cast_unchecked(uuid) }).collect();
        let uuids = NSArray::from_retained_slice(&uuids);
        if unsafe { device.performSDPQuery_uuids(Some(&*self.delegate), Some(&uuids)) } != 0 {
            return;
        }
        let deadline = Instant::now() + SDP_PATIENCE;
        while let Ok(input) = self.queue.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            if matches!(input, Input::Discovered) {
                return;
            }
        }
    }

    /// Talks to the headset until the channel closes.
    fn serve(&mut self, channel: &IOBluetoothRFCOMMChannel, mut headset: Headset) -> Next {
        let mut session = Session::new(headset.dialect, Instant::now());
        self.say(Event::State(Box::new(headset.clone())));
        loop {
            while let Some(bytes) = session.poll(Instant::now()) {
                if !write(channel, bytes) {
                    return Next::Look;
                }
            }
            if session.lost() {
                return Next::Look;
            }
            match self.queue.recv_timeout(session.patience(Instant::now())) {
                Ok(Input::Bytes(bytes)) => {
                    let (writes, changed) = session.receive(&bytes, &mut headset);
                    if !writes.into_iter().all(|bytes| write(channel, bytes)) {
                        return Next::Look;
                    }
                    if changed {
                        self.say(Event::State(Box::new(headset.clone())));
                    }
                }
                Ok(Input::Request(Request::Command(command))) => {
                    // The app shows the change already; this keeps the next report in line.
                    command.apply(&mut headset);
                    session.send(command);
                }
                Ok(Input::Request(Request::Disconnect)) => {
                    unsafe { channel.closeChannel() };
                    if let Some(device) = unsafe { channel.getDevice() } {
                        unsafe { device.closeConnection() };
                    }
                    return self.wait(LOOK_AGAIN);
                }
                Ok(Input::Closed) => return Next::Look,
                Ok(Input::Request(Request::Connect(_) | Request::Ask) | Input::Discovered | Input::Appeared)
                | Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Next::Quit,
            }
        }
    }
}

fn write(channel: &IOBluetoothRFCOMMChannel, mut bytes: Vec<u8>) -> bool {
    let length = u16::try_from(bytes.len()).expect("messages are a few bytes long");
    // SAFETY: the buffer outlives the call, which returns once it's written.
    unsafe { channel.writeSync_length(bytes.as_mut_ptr().cast::<c_void>(), length) == 0 }
}

fn sdp_uuid(uuid: &[u8; 16]) -> Option<Retained<IOBluetoothSDPUUID>> {
    // SAFETY: the bytes are copied, and there are 16 of them.
    unsafe { IOBluetoothSDPUUID::uuidWithBytes_length(uuid.as_ptr().cast(), 16) }
}

/// The headset's dialect and the channel it speaks it on, from the records macOS has.
fn service(device: &IOBluetoothDevice) -> Option<(Dialect, u8)> {
    SERVICES.iter().find_map(|(dialect, uuid)| {
        let record = unsafe { device.getServiceRecordForUUID(Some(&*sdp_uuid(uuid)?)) }?;
        let mut channel = 0;
        (unsafe { record.getRFCOMMChannelID(&mut channel) } == 0).then_some((*dialect, channel))
    })
}

/// What the Mac says of its Bluetooth: 1 for on and 0 for off. None if it doesn't say.
fn power() -> Option<i32> {
    let controller = unsafe { IOBluetoothHostController::defaultController() }?;
    // Not the crate's method: it takes this for unsigned, which debug builds stop at.
    // SAFETY: the method has no arguments and returns an `int`.
    Some(unsafe { msg_send![&*controller, powerState] })
}

/// Whether the Mac's Bluetooth is turned off. A connected headset proves it isn't, whatever the Mac
/// says, so a wrong answer can't keep Oto from it.
fn turned_off(power: Option<i32>, connected: bool) -> bool {
    power == Some(0) && !connected
}

/// Paired devices that are, or look like, Sony headphones.
fn headsets() -> Vec<Retained<IOBluetoothDevice>> {
    let Some(paired) = (unsafe { IOBluetoothDevice::pairedDevices() }) else { return Vec::new() };
    paired
        .to_vec()
        .into_iter()
        .filter_map(|device| device.downcast::<IOBluetoothDevice>().ok())
        // The name is at hand; the services take asking the system.
        .filter(|device| is_sony(&name_of(device)) || service(device).is_some())
        .collect()
}

fn is_sony(name: &str) -> bool {
    let name = name.to_uppercase();
    ["WH-", "WF-", "WI-", "LINKBUDS", "ULT WEAR", "MDR-"].iter().any(|prefix| name.contains(prefix))
}

fn name_of(device: &IOBluetoothDevice) -> String {
    let name: Option<Retained<NSString>> = unsafe { msg_send![device, name] };
    name.map_or_else(|| "Headphones".into(), |name| name.to_string())
}

fn address_of(device: &IOBluetoothDevice) -> String {
    let address: Option<Retained<NSString>> = unsafe { msg_send![device, addressString] };
    address.map(|address| address.to_string()).unwrap_or_default()
}

define_class!(
    #[unsafe(super(NSObject))]
    #[name = "OtoChannelDelegate"]
    #[ivars = Sender<Input>]
    struct Delegate;

    impl Delegate {
        #[unsafe(method(sdpQueryComplete:status:))]
        fn sdp_query_complete(&self, _device: *mut AnyObject, _status: i32) {
            self.ivars().send(Input::Discovered).ok();
        }

        #[unsafe(method(appeared:device:))]
        fn appeared(&self, _notification: *mut AnyObject, _device: *mut AnyObject) {
            self.ivars().send(Input::Appeared).ok();
        }
    }

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl IOBluetoothRFCOMMChannelDelegate for Delegate {
        #[unsafe(method(rfcommChannelData:data:length:))]
        unsafe fn data(&self, _channel: Option<&IOBluetoothRFCOMMChannel>, data: *mut c_void, length: usize) {
            // SAFETY: IOBluetooth passes `length` readable bytes that live for this call.
            let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), length) };
            self.ivars().send(Input::Bytes(bytes.to_vec())).ok();
        }

        #[unsafe(method(rfcommChannelClosed:))]
        unsafe fn closed(&self, _channel: Option<&IOBluetoothRFCOMMChannel>) {
            self.ivars().send(Input::Closed).ok();
        }
    }
);

impl Delegate {
    fn new(inputs: Sender<Input>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(inputs);
        // SAFETY: NSObject's init has no requirements.
        unsafe { msg_send![super(this), init] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bluetooth_is_off_only_if_nothing_says_otherwise() {
        assert!(turned_off(Some(0), false));
        assert!(!turned_off(Some(0), true), "something is connected over it");
        // On, not started up yet, and a Mac that doesn't say.
        for power in [Some(1), Some(0xff), None] {
            assert!(!turned_off(power, false) && !turned_off(power, true), "{power:?}");
        }
    }

    #[test]
    fn knows_sony_headphones_by_name() {
        for name in ["WH-1000XM3", "Ana's WF-1000XM5", "LinkBuds S", "LE_WH-1000XM4"] {
            assert!(is_sony(name), "{name}");
        }
        for name in ["AirPods Pro", "MX Master 3S", "Magic Keyboard"] {
            assert!(!is_sony(name), "{name}");
        }
    }
}
