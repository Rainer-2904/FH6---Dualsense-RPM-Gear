#!/usr/bin/env bash
set -euo pipefail

RULE_FILE="/etc/udev/rules.d/70-dualsense.rules"

echo "Writing udev rules for Sony DualSense / DualSense Edge in ${RULE_FILE}..."

sudo tee "${RULE_FILE}" > /dev/null << 'EOF'
# Sony DualSense (0CE6) & DualSense Edge (0DF2) - USB & Bluetooth HID access
KERNEL=="hidraw*", ATTRS{idVendor}=="054c", ATTRS{idProduct}=="0ce6", MODE="0660", TAG+="uaccess"
SUBSYSTEM=="usb", ATTR{idVendor}=="054c", ATTR{idProduct}=="0ce6", MODE="0660", TAG+="uaccess"
KERNELS=="0005:054C:0CE6.*", MODE="0660", TAG+="uaccess"

KERNEL=="hidraw*", ATTRS{idVendor}=="054c", ATTRS{idProduct}=="0df2", MODE="0660", TAG+="uaccess"
SUBSYSTEM=="usb", ATTR{idVendor}=="054c", ATTR{idProduct}=="0df2", MODE="0660", TAG+="uaccess"
KERNELS=="0005:054C:0DF2.*", MODE="0660", TAG+="uaccess"

# Sysfs LEDs (Lightbar RGB multi_intensity & Player LEDs brightness)
SUBSYSTEM=="leds", KERNELS=="*054C:0CE6*", RUN+="/bin/chmod 0666 /sys%p/brightness /sys%p/multi_intensity"
SUBSYSTEM=="leds", KERNELS=="*054C:0DF2*", RUN+="/bin/chmod 0666 /sys%p/brightness /sys%p/multi_intensity"
EOF

echo "Reloading and applying udev rules..."
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
sudo udevadm trigger --subsystem-match=leds

echo "Done! If the controller was already connected via Bluetooth, please disconnect and reconnect it for the permissions to take effect."