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

# Shifters with buttons only (the HGP, the SGP on their own USB): many games, through Proton
# above all, list no controller without an axis. A udev rule gives each a joystick clone with a
# still axis while it is plugged in, and hides the shifter itself from games.
CLONE="$DATA/bin/simrig-joystick-clone"
CLONE_RULES=72-simrig-moza-clone.rules

for recipe in prereq status dkms secureboot udev module; do
    . "$SIMRIG_DRIVER_DIR/recipes/$recipe.sh"
done

rules_installed() {
    [ -f "$DATA/rules" ]
}

# The rule of the joystick clone, run off the udev worker. Applied on "change" too, so the
# shifters already plugged in get their clone when the rules are installed.
clone_rules() {
    echo "# Installed by the SimRig Moza driver: a joystick clone with a still axis for shifters with"
    echo "# buttons only, which many games do not list, and the shifter itself hidden from games."
    echo "ACTION!=\"remove\", SUBSYSTEM==\"input\", KERNEL==\"event*\", ATTRS{id/vendor}==\"346e\", ATTRS{name}==\"*HGP*|*SGP*\", ATTRS{capabilities/abs}==\"0\", ENV{ID_INPUT_JOYSTICK}=\"\", RUN+=\"/bin/sh -c 'systemd-run --no-block --collect --unit=simrig-moza-clone-%k $CLONE /dev/input/%k >/dev/null 2>&1 || true'\""
}
