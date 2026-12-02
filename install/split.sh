#!/bin/sh
# Splits the merged flash image from `espflash save-image --merge` into the parts the install
# page writes, so the nvs partition at 0x9000 with the zero and the settings stays as it is:
# bootloader at 0x0, partition table at 0x8000, app at 0x10000 (OTA slot 0), plus a blank
# otadata at 0xd000, so the bootloader starts slot 0 even after an update over the network.
#
#   install/split.sh filagram-esp32s3.bin install/
set -eu
image=$1
out=$2
dd if="$image" of="$out/bootloader.bin" bs=4096 count=8 2>/dev/null
dd if="$image" of="$out/partitions.bin" bs=4096 skip=8 count=1 2>/dev/null
dd if="$image" of="$out/app.bin" bs=4096 skip=16 2>/dev/null
head -c 8192 /dev/zero | tr '\000' '\377' > "$out/otadata.bin"
