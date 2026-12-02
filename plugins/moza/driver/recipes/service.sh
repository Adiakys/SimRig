# A driver's own service: a program shipped inside the driver (bin/), run by a systemd unit that
# udev starts with a device and stops when it is unplugged.

service_unit_dir() {
    echo "${SIMRIG_TEST_ROOT:-}/etc/systemd/system"
}

# service_available: whether systemd is there to start services with devices.
service_available() {
    command -v systemctl >/dev/null
}

# service_bin_install NAME DEST: copies the driver's bin/NAME to DEST. Hooks run from the copy of
# the driver SimRig keeps, so the program ships inside the driver. Fails, saying so, when the
# driver does not have it.
service_bin_install() {
    if [ ! -x "$SIMRIG_DRIVER_DIR/bin/$1" ]; then
        echo "$1 is missing from the driver ($SIMRIG_DRIVER_DIR/bin)" >&2
        return 1
    fi
    mkdir -p "$(dirname "$2")"
    install -m 0755 "$SIMRIG_DRIVER_DIR/bin/$1" "$2"
}

# service_unit_install UNIT: writes the unit read from stdin to /etc/systemd/system/UNIT.
service_unit_install() {
    dir=$(service_unit_dir)
    mkdir -p "$dir"
    cat > "$dir/.$1.tmp"
    mv "$dir/.$1.tmp" "$dir/$1"
    systemctl daemon-reload
}

# service_unit_remove UNIT…: stops the units (every instance of a template) and removes them.
service_unit_remove() {
    for unit in "$@"; do
        case $unit in
        *@.service) systemctl stop "${unit%.service}*.service" 2>/dev/null || true ;;
        *) systemctl stop "$unit" 2>/dev/null || true ;;
        esac
        rm -f "$(service_unit_dir)/$unit"
    done
    systemctl daemon-reload 2>/dev/null || true
}
