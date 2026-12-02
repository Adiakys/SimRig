//! Virtual joysticks (uinput) that games recognise.
//!
//! Many games, those run through Proton above all, list no controller without an absolute
//! axis, and udev does not count `ABS_X` alone as a joystick axis. So every virtual joystick
//! made here has `ABS_RX`, still when nothing drives it.
//!
//! [`serve_clone`] gives a device with buttons only (an H-pattern shifter on its own USB) such a
//! joystick: a clone with the device's name and ids, its buttons and a still axis. The device
//! itself is grabbed, so games see each press once, through the clone. Drivers run it as the
//! `simrig-joystick-clone` service, started by udev with the device; their rules also hide the
//! device from games (`ID_INPUT_JOYSTICK` cleared).

use std::io;
use std::path::Path;

use evdev::uinput::VirtualDevice;
use evdev::{
    AbsInfo, AbsoluteAxisCode, AttributeSet, AttributeSetRef, Device, EventType, InputEvent,
    InputId, KeyCode, UinputAbsSetup,
};

/// The axis of every virtual joystick: udev counts it as a joystick axis.
pub const AXIS: AbsoluteAxisCode = AbsoluteAxisCode::ABS_RX;
/// Full scale of [`AXIS`].
pub const AXIS_MAX: i32 = 65_535;

/// `errno` when the device was unplugged.
const ENODEV: i32 = 19;

/// A virtual joystick with `keys` and [`AXIS`].
pub fn create(
    name: &str,
    id: InputId,
    keys: &AttributeSetRef<KeyCode>,
) -> io::Result<VirtualDevice> {
    let axis = UinputAbsSetup::new(AXIS, AbsInfo::new(0, 0, AXIS_MAX, 0, 0, 0));
    VirtualDevice::builder()?
        .name(name)
        .input_id(id)
        .with_keys(keys)?
        .with_absolute_axis(&axis)?
        .build()
}

/// Whether a device needs a clone to be seen by games: it has buttons and no absolute axis.
pub fn needs_clone(device: &Device) -> bool {
    let buttons = device
        .supported_keys()
        .is_some_and(|k| k.iter().next().is_some());
    let axes = device
        .supported_absolute_axes()
        .is_some_and(|a| a.iter().next().is_some());
    buttons && !axes
}

/// Serves the clone of the event node `path` until the device is unplugged. A device that
/// needs none (see [`needs_clone`]) is left alone.
pub fn serve_clone(path: &Path) -> io::Result<()> {
    let mut device = Device::open(path)?;
    if !needs_clone(&device) {
        return Ok(());
    }
    let keys: AttributeSet<KeyCode> = device
        .supported_keys()
        .map(|k| k.iter().collect())
        .unwrap_or_default();
    let name = device.name().unwrap_or("Joystick").to_string();
    let mut clone = create(&name, device.input_id(), &keys)?;
    device.grab()?;
    // What is held when it starts (a gear engaged) is held on the clone too.
    let held: Vec<InputEvent> = device
        .get_key_state()?
        .iter()
        .map(|k| InputEvent::new(EventType::KEY.0, k.code(), 1))
        .collect();
    if !held.is_empty() {
        clone.emit(&held)?;
    }
    loop {
        let events: Vec<InputEvent> = match device.fetch_events() {
            Ok(events) => events
                .filter(|e| e.event_type() == EventType::KEY)
                .collect(),
            Err(e) if e.raw_os_error() == Some(ENODEV) => return Ok(()),
            Err(e) => return Err(e),
        };
        if !events.is_empty() {
            clone.emit(&events)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use evdev::BusType;
    use std::path::PathBuf;
    use std::time::Duration;

    /// The event node of a virtual device, once udev gave it its permissions.
    fn node(device: &mut VirtualDevice) -> PathBuf {
        let node = device
            .enumerate_dev_nodes_blocking()
            .unwrap()
            .flatten()
            .find(|p| p.to_string_lossy().contains("event"))
            .unwrap();
        for _ in 0..50 {
            if Device::open(&node).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        node
    }

    fn udev_properties(node: &Path) -> String {
        for _ in 0..50 {
            let info = std::process::Command::new("udevadm")
                .args(["info", "--query=property", "--name"])
                .arg(node)
                .output()
                .unwrap();
            let props = String::from_utf8_lossy(&info.stdout).into_owned();
            if props.contains("ID_INPUT=1") {
                return props;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        String::new()
    }

    /// A shifter with buttons only gets a clone with the axis, which games see as a joystick
    /// and which repeats its presses, while the app still reads the shifter.
    /// Needs write access to /dev/uinput: `cargo test -p simrig-plugin-kit -- --ignored`.
    #[test]
    #[ignore]
    fn a_shifter_with_buttons_only_is_cloned_as_a_joystick() {
        let name = format!("simrig clone test {}", std::process::id());
        let mut keys = AttributeSet::<KeyCode>::new();
        for code in [KeyCode::BTN_TRIGGER, KeyCode::BTN_THUMB] {
            keys.insert(code);
        }
        let mut shifter = VirtualDevice::builder()
            .unwrap()
            .name(&name)
            .input_id(InputId::new(BusType::BUS_USB, 0x346e, 0x001e, 1))
            .with_keys(&keys)
            .unwrap()
            .build()
            .unwrap();
        let shifter_node = node(&mut shifter);
        assert!(needs_clone(&Device::open(&shifter_node).unwrap()));

        let served = shifter_node.clone();
        std::thread::spawn(move || serve_clone(&served));

        // The clone: the other event node with the same name.
        let mut clone = None;
        for _ in 0..50 {
            clone = evdev::enumerate()
                .find(|(path, d)| *path != shifter_node && d.name() == Some(name.as_str()));
            if clone.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let (clone_node, mut clone) = clone.expect("no clone");
        assert!(!needs_clone(&clone), "the clone has the axis");
        assert_eq!(clone.input_id().vendor(), 0x346e);
        let props = udev_properties(&clone_node);
        assert!(props.contains("ID_INPUT_JOYSTICK=1"), "{props}");

        shifter
            .emit(&[InputEvent::new(
                EventType::KEY.0,
                KeyCode::BTN_THUMB.code(),
                1,
            )])
            .unwrap();
        let pressed = clone
            .fetch_events()
            .unwrap()
            .any(|e| e.event_type() == EventType::KEY && e.code() == KeyCode::BTN_THUMB.code());
        assert!(pressed);
        // The shifter is grabbed by the clone, yet the app still reads what it holds.
        let held = Device::open(&shifter_node)
            .unwrap()
            .get_key_state()
            .unwrap();
        assert!(held.contains(KeyCode::BTN_THUMB));
    }
}
