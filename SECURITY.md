# Security policy

## Reporting a vulnerability

Please do not open a public issue for security problems. Report them privately through
GitHub instead: on the repository page open **Security → Report a vulnerability**. You will
get an answer within a few days, and a fix is released as soon as possible.

If that option is not shown, contact the maintainer [@Schnuecks](https://github.com/Schnuecks)
through GitHub and ask for a private channel, without describing the problem publicly.

Helpful details: the firmware version (shown in **Settings → Station** on the station's web
page), how the station is connected (standalone or with Spoolman), and the steps to reproduce.

## Supported versions

Security fixes go into the latest release. Please update to it before reporting.

## Scope

Filagram runs on an ESP32-S3 (M5Stack AtomS3 Lite) in your local Wi-Fi network and serves its
web interface over plain HTTP on port 80.

Access and updates:

- Filagram has no built-in login. Run it on a trusted local network and do not expose it
  directly to the internet.
- State-changing JSON API endpoints (`POST /api/*`) require `Content-Type: application/json`.
- Over-the-air firmware updates (both on-demand online downloads via `POST /api/update/install`
  and manual uploads via `POST /api/update`) write to the inactive OTA slot, check the ESP-IDF
  header, chip ID and SHA-256 checksum, and by default wait up to 60 seconds for a physical
  press of the AtomS3 Lite button before switching slots. Disabling this confirmation also
  requires pressing the physical button.
- Online updates must also carry a valid Ed25519 signature, and the station refuses a version
  older than the one it runs. The release build signs the image with a key that only version
  tags can use; the public key is `firmware/update-key.der`. Firmware 1.1.0 and older does not
  check signatures, so the update from there to a newer version is not protected this way.
- Manual uploads are not checked for a signature, so you can run firmware you built yourself.
  What protects them is the button: with the confirmation turned off, anyone on your network
  can install firmware.

Credentials and data handling:

- Wi-Fi credentials and the optional Spoolman URL are stored in the ESP32-S3 `nvs` flash
  partition. The Wi-Fi password is never returned by the HTTP API.
- The embedded Rust/WASM web UI bundles its own scripts and fonts and loads nothing from
  third-party servers.
- The station never polls for firmware updates in the background. Online update checks
  (`POST /api/update/check`) and downloads (`POST /api/update/install`) only run when you
  click the button in settings and fetch static files from `https://schnuecks.github.io/filagram/`
  over TLS 1.3. The station does not verify the server's certificate, neither there nor for
  Spoolman; for updates the signature takes its place. Without Spoolman configured and without clicking check/install, the station
  makes no outbound network connections. With Spoolman configured, it supports plain HTTP as
  well as HTTPS (TLS 1.3).
