//! `simrig-tmx-start`: run by the driver when a TMX is plugged in (through systemd-run, from a
//! udev rule). The TMX starts as an Xbox controller, which hid-tminit does not switch: two
//! requests, the ones tmdrv sends, take it to its own id. It reconnects after each.

use std::thread::sleep;
use std::time::{Duration, Instant};

use nusb::transfer::{ControlOut, ControlType, Recipient};
use nusb::{DeviceInfo, MaybeFuture};
use simrig_plugin_thrustmaster::models::{TMX_XBOX, VENDOR};

/// The TMX after the first request: an id other wheels start up with too.
const STARTING: u16 = 0xb65d;
/// How long the wheel may take to be there, and to take a request.
const CONNECT: Duration = Duration::from_secs(10);
const REQUEST: Duration = Duration::from_secs(1);

fn main() -> Result<(), String> {
    let wheel = switch(|d| d.product_id() == TMX_XBOX, 0x0001)?;
    // On the same port: another wheel may be starting up too.
    let port = wheel.sysfs_path();
    switch(
        |d| d.product_id() == STARTING && d.sysfs_path() == port,
        0x0007,
    )?;
    Ok(())
}

/// Asks the wheel to change mode, once it is connected and ready.
fn switch(wanted: impl Fn(&DeviceInfo) -> bool, mode: u16) -> Result<DeviceInfo, String> {
    let deadline = Instant::now() + CONNECT;
    loop {
        match request(&wanted, mode) {
            Err(_) if Instant::now() < deadline => sleep(Duration::from_millis(100)),
            result => return result,
        }
    }
}

fn request(wanted: impl Fn(&DeviceInfo) -> bool, mode: u16) -> Result<DeviceInfo, String> {
    let wheel = nusb::list_devices()
        .wait()
        .map_err(|e| e.to_string())?
        .find(|d| d.vendor_id() == VENDOR && wanted(d))
        .ok_or("no TMX starting up")?;
    let interface = wheel
        .open()
        .wait()
        .and_then(|d| d.detach_and_claim_interface(0).wait())
        .map_err(|e| e.to_string())?;
    let request = ControlOut {
        control_type: ControlType::Vendor,
        recipient: Recipient::Interface,
        request: 83,
        value: mode,
        index: 0,
        data: &[],
    };
    // The wheel disconnects before it answers, so the request seems to fail.
    let _ = interface.control_out(request, REQUEST).wait();
    Ok(wheel)
}
