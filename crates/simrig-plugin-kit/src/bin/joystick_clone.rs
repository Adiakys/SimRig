//! `simrig-joystick-clone <event node>`: run by a driver's udev rule (through systemd-run) for a
//! device with buttons only, until it is unplugged. It serves the device's clone with a still
//! axis, which games see as a joystick (see `simrig_plugin_kit::joystick`).

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [node] = args.as_slice() else {
        eprintln!("usage: simrig-joystick-clone <event node>");
        return ExitCode::from(2);
    };
    match simrig_plugin_kit::joystick::serve_clone(Path::new(node)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
