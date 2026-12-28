//! The Thrustmaster driver's hooks, run for real in a sandbox with stub system commands. The
//! sources are the bundled hid-tmff2.

use std::fs;
use std::path::Path;

use simrig_driver::testing::{KERNEL, Sandbox};

const DRIVER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/driver");
const RULES: &str = "etc/udev/rules.d/71-simrig-thrustmaster.rules";
const TMX_RULES: &str = "etc/udev/rules.d/73-simrig-thrustmaster-tmx.rules";
const CONF: &str = "etc/modprobe.d/simrig-thrustmaster.conf";

fn sandbox(name: &str, root_user: bool) -> Sandbox {
    Sandbox::new(Path::new(DRIVER), "thrustmaster", name, root_user)
}

fn version() -> String {
    fs::read_to_string(Path::new(DRIVER).join("hid-tmff2.version"))
        .unwrap()
        .trim()
        .to_string()
}

fn t150_version() -> String {
    fs::read_to_string(Path::new(DRIVER).join("hid-t150.version"))
        .unwrap()
        .trim()
        .to_string()
}

#[test]
fn clean_install_and_uninstall() {
    let sb = sandbox("clean", true);
    let v = version();
    assert!(!sb.status().installed);
    // A T300 RS already plugged in, on hid-generic, started up by the kernel's hid-thrustmaster.
    sb.plug(0x044f, 0xb66e, Some("hid-generic"));
    sb.hid_driver("tmff2");
    fs::create_dir_all(sb.file("sys/module/hid_thrustmaster")).unwrap();

    sb.install();
    assert!(
        sb.dkms()
            .contains(&format!("hid-tmff2 {v} {KERNEL} installed")),
        "{}",
        sb.dkms()
    );
    // Upstream keeps dkms.conf in a subdirectory and a fixed version.
    let conf = sb.read(&format!("usr/src/hid-tmff2-{v}/dkms.conf"));
    assert!(conf.contains(&format!("PACKAGE_VERSION=\"{v}\"")), "{conf}");
    assert!(
        sb.file(&format!(
            "usr/src/hid-tmff2-{v}/deps/hid-tminit/hid-tminit.c"
        ))
        .is_file()
    );
    // hid-tminit starts the wheels in place of the kernel's module.
    assert!(sb.read(CONF).contains("blacklist hid_thrustmaster"));
    let log = sb.log();
    // hid-tminit registers under the kernel module's name: it cannot load beside it.
    let unloaded = log.find("modprobe -r hid_thrustmaster").expect(&log);
    let loaded = log.find("modprobe hid_tminit_new").expect(&log);
    assert!(unloaded < loaded, "{log}");
    assert!(!sb.file("sys/module/hid_thrustmaster").exists());
    for module in ["hid_tminit_new", "usb_tminit_new", "hid_tmff_new"] {
        assert!(
            sb.file(&format!("sys/module/{module}")).is_dir(),
            "{module}"
        );
    }
    // The wheel started again, as if replugged.
    assert_eq!(sb.read("sys/bus/usb/devices/1-b66e/authorized"), "1\n");
    assert!(sb.read(RULES).contains("tmff2"));
    let status = sb.status();
    assert!(status.installed && status.active, "{status:?}");

    let (ok, _, err) = sb.hook("uninstall");
    assert!(ok, "{err}");
    assert!(!sb.dkms().contains("hid-tmff2"), "{}", sb.dkms());
    assert!(!sb.file(CONF).exists() && !sb.file(RULES).exists());
    assert!(sb.log().contains("modprobe hid_thrustmaster"));
    assert!(!sb.status().installed);
}

#[test]
fn a_driver_installed_by_the_user_is_kept() {
    let sb = sandbox("foreign", true);
    fs::write(
        sb.file("dkms-state"),
        format!("hid-tmff2 0.82 {KERNEL} installed\n"),
    )
    .unwrap();
    assert_eq!(sb.status().version.as_deref(), Some("0.82"));
    let out = sb.install();
    assert!(out.contains("not by SimRig"), "{out}");
    assert!(!sb.log().contains("dkms add"));
    // The user's configuration of the kernel's modules is theirs.
    assert!(!sb.file(CONF).exists());
    assert!(sb.status().installed);
    let (ok, _, _) = sb.hook("uninstall");
    assert!(ok);
    assert!(sb.dkms().contains("hid-tmff2 0.82"));
}

#[test]
fn settings_are_module_options() {
    let sb = sandbox("save", true);
    sb.install();
    let save = |attr: &str, value: &str| {
        let (ok, _, err) = sb.hook_with(
            "save-setting",
            &[("pid", "b66e"), ("attr", attr), ("value", value)],
        );
        assert!(ok, "{err}");
    };
    save("range", "900");
    save("gain", "40000");
    save("range", "540");
    let conf = sb.read(CONF);
    assert!(conf.contains("blacklist hid_thrustmaster"), "{conf}");
    assert!(
        conf.lines()
            .any(|l| l == "options hid_tmff_new gain=40000 range=540"),
        "{conf}"
    );
}

#[test]
fn a_t150_gets_hid_t150() {
    let sb = sandbox("t150", true);
    // Without a T150 or TMX, hid-t150 is not built.
    sb.install();
    assert!(!sb.dkms().contains("hid-t150"), "{}", sb.dkms());

    sb.plug(0x044f, 0xb677, Some("hid-generic"));
    let status = sb.status();
    assert!(!status.installed, "{status:?}");
    assert!(
        status.message.as_deref().unwrap_or("").contains("hid-t150"),
        "{status:?}"
    );
    sb.hid_driver("hid-t150");
    sb.install();
    let v = t150_version();
    assert!(
        sb.dkms()
            .contains(&format!("hid-t150 {v} {KERNEL} installed")),
        "{}",
        sb.dkms()
    );
    // SimRig's dkms.conf: upstream's needs its install script to copy the Makefile.
    let conf = sb.read(&format!("usr/src/hid-t150-{v}/dkms.conf"));
    assert!(conf.contains("dkms_make.mak"), "{conf}");
    assert!(conf.contains(&format!("PACKAGE_VERSION=\"{v}\"")), "{conf}");
    assert!(sb.file("sys/module/hid_t150").is_dir());
    assert_eq!(sb.read("sys/bus/usb/devices/1-b677/authorized"), "1\n");
    assert!(sb.status().installed);

    // Its settings are udev rules: hid-t150 has no module options.
    let (ok, _, err) = sb.hook_with(
        "save-setting",
        &[("pid", "b677"), ("attr", "range"), ("value", "540")],
    );
    assert!(ok, "{err}");
    let rules = sb.read("etc/udev/rules.d/72-simrig-thrustmaster-settings.rules");
    assert!(
        rules.contains(r#"KERNEL=="0003:044F:B677.*", ATTR{range}="540""#),
        "{rules}"
    );
    assert!(!sb.read(CONF).contains("range"));

    let (ok, _, err) = sb.hook("uninstall");
    assert!(ok, "{err}");
    assert!(!sb.dkms().contains("hid-t150"), "{}", sb.dkms());
    assert!(
        !sb.file("etc/udev/rules.d/72-simrig-thrustmaster-settings.rules")
            .exists()
    );
}

/// The TMX starts in its Xbox mode, on xpad: hid-t150 is built for it all the same, and SimRig's
/// program switches it, at once and at every plug-in.
#[test]
fn a_tmx_is_started_up() {
    let sb = sandbox("tmx", true);
    sb.plug(0x044f, 0xb67e, None);
    let message = sb.status().message.unwrap_or_default();
    assert!(message.contains("hid-t150"), "{message}");

    sb.install();
    let log = sb.log();
    let built = log.find("modprobe hid_t150").expect(&log);
    let started = log.find("simrig-tmx-start").expect(&log);
    assert!(built < started, "{log}");
    let program = sb.programs.join("simrig-tmx-start");
    let rule = sb.read(TMX_RULES);
    assert!(
        rule.contains(r#"ATTR{idProduct}=="b67e""#)
            && rule.contains(&format!(
                "--unit=simrig-tmx-start-%k {} ",
                program.display()
            )),
        "{rule}"
    );

    let (ok, _, err) = sb.hook("uninstall");
    assert!(ok, "{err}");
    assert!(!sb.file(TMX_RULES).exists());
}

#[test]
fn secure_boot_asks_to_enroll_the_signing_key() {
    let sb = sandbox("sb", true);
    sb.write("sb-reject", "");
    sb.write("var/lib/dkms/mok.pub", "key");
    let out = sb.install();
    let password = fs::read_to_string(sb.data.join("mok-pending")).unwrap();
    assert!(out.contains(password.trim()), "{out}");
    let status = sb.status();
    assert!(status.needs_reboot && !status.active, "{status:?}");
}

#[test]
fn without_root_nothing_is_built() {
    let sb = sandbox("dev", false);
    let out = sb.install();
    assert!(out.contains("development install"), "{out}");
    assert!(sb.dkms().is_empty());
    assert!(sb.status().installed);
}

/// The wheels rebound after a build, and the plugin's models, are the ones hid-tmff2 drives;
/// the ones starting up are hid-tminit's, except the TMX.
#[test]
fn wheels_agree_with_the_driver() {
    use simrig_plugin_thrustmaster::models::{Driver, Kind, MODELS, TMX_XBOX};
    let header = fs::read_to_string(Path::new(DRIVER).join("hid-tmff2/src/hid-tmff2.h")).unwrap();
    let source = fs::read_to_string(Path::new(DRIVER).join("hid-tmff2/src/hid-tmff2.c")).unwrap();
    let table = source.split("tmff2_devices[] = {").nth(1).unwrap();
    let table = table.split("};").next().unwrap();
    let mut driven: Vec<u16> = header
        .lines()
        .filter(|l| l.starts_with("#define"))
        .filter_map(|l| {
            let mut words = l.split_whitespace().skip(1);
            let (name, value) = (words.next()?, words.next()?);
            (table.contains(name) && !name.contains("VENDOR")).then_some(value)
        })
        .filter_map(|v| u16::from_str_radix(v.trim_start_matches("0x"), 16).ok())
        .collect();
    driven.sort();

    let common = fs::read_to_string(Path::new(DRIVER).join("hooks/common.sh")).unwrap();
    let line = common.lines().find(|l| l.starts_with("WHEELS=")).unwrap();
    let mut rebound: Vec<u16> = line
        .split('"')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .map(|p| u16::from_str_radix(p, 16).unwrap())
        .collect();
    rebound.sort();
    assert_eq!(rebound, driven);

    let mut wheels: Vec<u16> = MODELS
        .iter()
        .filter(|m| matches!(m.kind, Kind::Wheel { .. }) && m.driver == Driver::Tmff2)
        .map(|m| m.pid)
        .collect();
    wheels.sort();
    assert_eq!(wheels, driven);

    // hid-t150's: the ones it is built for, and drives (hid-t150.h).
    let line = common
        .lines()
        .find(|l| l.starts_with("T150_WHEELS="))
        .unwrap();
    let mut built: Vec<u16> = line
        .split('"')
        .nth(1)
        .unwrap()
        .split_whitespace()
        .map(|p| u16::from_str_radix(p, 16).unwrap())
        .collect();
    built.sort();
    let mut t150: Vec<u16> = MODELS
        .iter()
        .filter(|m| m.driver == Driver::T150)
        .map(|m| m.pid)
        .collect();
    t150.sort();
    assert_eq!(built, t150);
    let header =
        fs::read_to_string(Path::new(DRIVER).join("hid-t150/hid-t150/hid-t150.h")).unwrap();
    for pid in t150 {
        assert!(header.contains(&format!("0x{pid:04x}")), "{pid:04x}");
    }

    let init = fs::read_to_string(Path::new(DRIVER).join("hid-tmff2/deps/hid-tminit/hid-tminit.c"))
        .unwrap()
        + &fs::read_to_string(Path::new(DRIVER).join("hid-tmff2/deps/hid-tminit/usb-tminit.c"))
            .unwrap();
    for m in MODELS
        .iter()
        .filter(|m| m.kind == Kind::StartingUp && m.pid != TMX_XBOX)
    {
        assert!(init.contains(&format!("0x{:04x}", m.pid)), "{:04x}", m.pid);
    }
}

#[test]
fn contract_version_is_the_bundled_ones() {
    let contract =
        simrig_driver::DriverContract::load(&Path::new(DRIVER).join("driver.toml")).unwrap();
    assert_eq!(
        contract.version,
        format!("tmff2-{}+t150-{}", version(), t150_version())
    );
}

/// The Xbox editions xpad takes over are given back to usb-thrustmaster: exactly the wheels
/// hid-tminit's usb-tminit starts up, never other Xbox devices.
#[test]
fn xbox_wheels_are_taken_back_from_xpad() {
    let rules =
        fs::read_to_string(Path::new(DRIVER).join("udev/71-simrig-thrustmaster.rules")).unwrap();
    let line = rules
        .lines()
        .find(|l| l.contains(r#"DRIVER=="xpad""#))
        .expect("an xpad rule");
    assert!(line.contains(r#"ATTRS{idVendor}=="044f""#), "{line}");
    let products = line
        .split(r#"ATTRS{idProduct}==""#)
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .unwrap();
    let mut in_rule: Vec<&str> = products.split('|').collect();
    in_rule.sort();
    let usb = fs::read_to_string(Path::new(DRIVER).join("hid-tmff2/deps/hid-tminit/usb-tminit.c"))
        .unwrap();
    let mut started: Vec<String> = usb
        .lines()
        .filter_map(|l| l.split("USB_DEVICE(0x044f, 0x").nth(1))
        .filter_map(|rest| rest.split(')').next())
        .map(str::to_string)
        .collect();
    started.sort();
    assert_eq!(in_rule, started);
    // Only when usb-thrustmaster is there, and udev's own `$` escaped.
    assert!(
        line.contains("[ -d $$d/usb-thrustmaster ] || exit 0"),
        "{line}"
    );
    assert!(line.contains("echo %k > $$d/xpad/unbind"), "{line}");
}
