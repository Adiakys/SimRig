# Programs of a driver (`programs` in driver.toml) started by udev.

# udev_run UNIT PROGRAM [ARG…]: the key of a udev rule that starts PROGRAM as the transient unit
# UNIT, through systemd: the udev worker must not be held, by a USB transfer for example.
udev_run() {
    run_unit=$1
    shift
    echo "RUN+=\"/bin/sh -c 'systemd-run --no-block --collect --unit=$run_unit $SIMRIG_DRIVER_BIN/$* >/dev/null 2>&1 || true'\""
}
