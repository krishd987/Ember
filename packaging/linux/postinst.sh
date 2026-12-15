#!/bin/sh
# Apply Ember's udev rule now so a reboot isn't needed.
if command -v udevadm >/dev/null 2>&1; then
  udevadm control --reload-rules || true
  udevadm trigger --action=add --subsystem-match=hidraw --subsystem-match=hwmon || true
  udevadm trigger --action=add --subsystem-match=platform --sysname-match=asus-nb-wmi || true
fi
exit 0
