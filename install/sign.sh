#!/bin/sh
# Signs an app image for the online update: writes the Ed25519 signature (64 bytes) followed by
# the image, and checks the signature against the public key the firmware has built in.
#
#   install/sign.sh private-key.pem app.bin update.bin [public-key.der]
#
# What is signed is a fixed text followed by the SHA-256 the build appends to the image as its
# last 32 bytes; the station checks both (`crates/espota`).
set -eu
key=$1
app=$2
out=$3
public=${4:-$(dirname "$0")/../firmware/update-key.der}

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

size=$(wc -c < "$app")
head -c $((size - 32)) "$app" | openssl dgst -sha256 -binary > "$work/hash"
if ! tail -c 32 "$app" | cmp -s - "$work/hash"; then
  echo "$app does not end with its SHA-256" >&2
  exit 1
fi
{ printf %s filagram-firmware-v1; cat "$work/hash"; } > "$work/message"
openssl pkeyutl -sign -rawin -inkey "$key" -in "$work/message" -out "$work/signature"
openssl pkeyutl -verify -rawin -pubin -keyform DER -inkey "$public" -in "$work/message" -sigfile "$work/signature"
cat "$work/signature" "$app" > "$out"
