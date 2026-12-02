# Shared by the hooks of the Moza driver (sourced, not run).

ROOT="${SIMRIG_TEST_ROOT:-}"
PACKAGE=hid-universal-pidff
MODULE=hid_universal_pidff
VERSION=$(cat "$SIMRIG_DRIVER_DIR/universal-pidff.version")
SOURCE="$SIMRIG_DRIVER_DIR/universal-pidff"
DATA="$SIMRIG_DRIVER_DATA"
RULES=71-simrig-moza.rules
# The bases hid-universal-pidff drives (hid-ids.h).
BASES="0000 0002 0004 0005 0006 0010 0012 0014 0015 0016"

for recipe in prereq status dkms secureboot udev service module; do
    . "$SIMRIG_DRIVER_DIR/recipes/$recipe.sh"
done

rules_installed() {
    [ -f "$DATA/rules" ]
}

# Shifters with buttons only get a joystick clone with a still axis while they are plugged in:
# the service, its unit and the rules that start it (udev/72-simrig-moza-clone.rules).
CLONE="$DATA/bin/simrig-joystick-clone"
CLONE_UNIT=simrig-moza-clone@.service
CLONE_RULES=72-simrig-moza-clone.rules

# Installs the clone service; without systemd, or without the program, shifters stay as they
# are (the rules that hide them are installed only with the service).
clone_install() {
    if ! service_available; then
        echo "without systemd, shifters with buttons only get no joystick clone" >&2
        return 0
    fi
    service_bin_install simrig-joystick-clone "$CLONE" || return 0
    service_unit_install "$CLONE_UNIT" <<UNIT
# Installed by the SimRig Moza driver. Started by udev for a shifter with buttons only.
[Unit]
Description=SimRig joystick clone of %I
BindsTo=dev-input-%i.device
After=dev-input-%i.device

[Service]
ExecStart=$CLONE /dev/input/%I
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateNetwork=yes
RestrictAddressFamilies=AF_UNIX
UNIT
    udev_install "$CLONE_RULES" < "$SIMRIG_DRIVER_DIR/udev/$CLONE_RULES"
}

clone_remove() {
    service_unit_remove "$CLONE_UNIT"
    udev_remove "$CLONE_RULES"
    rm -f "$CLONE"
}

# The rules applied to the devices already plugged in, and the clones of the shifters among them
# started (as their rules do at the next plug-in).
rules_apply() {
    udev_apply tty input
    [ -f "$(service_unit_dir)/$CLONE_UNIT" ] || return 0
    for dev in "$ROOT"/sys/class/input/event*; do
        input="$dev/device"
        [ "$(cat "$input/id/vendor" 2>/dev/null)" = 346e ] || continue
        [ "$(cat "$input/capabilities/abs" 2>/dev/null)" = 0 ] || continue
        case $(cat "$input/name" 2>/dev/null) in
        *HGP* | *SGP*) systemctl start --no-block "simrig-moza-clone@${dev##*/}.service" || true ;;
        esac
    done
}
