# Frizzy Foe — iPad 10th Gen Install & Cross-Platform Publishing Guide

This guide covers getting **Frizzy Foe** onto an **iPad 10th gen** (A14 Bionic, 4 GB RAM, 2360×1640) directly from this Linux PC, plus publishing checklists for **Linux** and **Android**.

---

## Putting Frizzy Foe on an iPad 10th Gen (From Linux — No Mac Required)

Because Apple requires macOS + Xcode to compile and sign iOS apps, use the unified GitHub Actions release workflow in `.github/workflows/release.yml` (runs `macos-15` for iPad/iOS and `ubuntu-24.04` for Linux & Android, then publishes all builds to GitHub Releases).

### 1. Build the `.ipa` in GitHub Actions
1. Push a `v*` tag (e.g. `git tag -a v0.1.0 -m "Release v0.1.0" && git push origin v0.1.0`) **or** open **Actions → Build & Release (iOS/iPad, Linux, Android) → Run workflow** (`ios_mode: unsigned`).
2. When finished, download **`FrizzyFoe-iPad-10thGen-unsigned.ipa`** from the **GitHub Releases** page (or the `release-ios-ipad` workflow artifact).

### 2A. Free Install Path — SideStore / AltStore / Sideloadly (7-day refresh)
- Install **SideStore** (recommended: refreshes over Wi-Fi directly on the iPad without a computer) or **AltStore** / **Sideloadly** using a free Apple ID.
- Enable **Developer Mode** on the iPad: *Settings → Privacy & Security → Developer Mode*.
- Open `FrizzyFoe-iPad-10thGen-unsigned.ipa` in SideStore / AltStore / Sideloadly to sign with your free Apple ID and install.
- **Note:** Free Apple ID apps expire every 7 days unless refreshed (SideStore automates this on Wi-Fi).

### 2B. Paid Developer Path — TestFlight (90-day 1-tap updates)
- With an Apple Developer Program account ($99/yr), add `APPLE_TEAM_ID` and signing credentials to GitHub secrets, run the workflow with `mode: signed`, upload the `.ipa` to **App Store Connect**, and invite your son via **TestFlight**.
- Before App Store Review submission, confirm `godot/export_presets.cfg` has your real `application/bundle_identifier` and `application/app_store_team_id`, and request Apple's `com.apple.developer.networking.multicast` entitlement if you want automatic LAN Wi-Fi discovery broadcasts.

### First Launch on iPad 10th Gen
- **Graphics Quality** defaults to **`Auto` → `Medium`** on iOS/Android:
  - Native **Metal** Mobile renderer (`rendering_method.mobile="mobile"`)
  - `0.82` render scale, MSAA off, 2-split sun shadows (`105 m`)
  - Reduced grass ring density (`[0.65, 0.55, 0.30]`), 2 fur shells, distance-faded omni lights & reflection probes
  - Simplified water shader (3 wave octaves, single-layer caustics) & manual bilinear `R32F` grass height lookup
- If you want maximum battery life or even smoother frames in dense areas, open **Settings → Display & Gameplay → Graphics Quality** and switch to **`Low`**.
- **Controls:** Full multi-touch virtual stick + camera look + action buttons are active by default in Sensor Landscape, and pairing any Bluetooth controller (Xbox/PS/Switch Pro/MFi) automatically switches to gamepad mode.

---

## Linux Build & Publishing

### Local build
1. Install Godot 4.8 export templates to `~/.local/share/godot/export_templates/4.8.stable/`.
2. Run:
   ```bash
   ./scripts/build_linux.sh            # native release (glibc >= host)
   ./scripts/build_linux.sh --portable # glibc <= 2.31 via zig + cargo-zigbuild (Steam Sniper / itch.io)
   ```
3. Outputs appear in `dist/linux/` (`frizzy_foe.x86_64`, `frizzy_foe.pck`, `libfrizzy_foe.so`).
4. `godot/data/story_config.cfg` is included via `include_filter="data/*.cfg"` in `godot/export_presets.cfg`.

### Publishing
- **Steam:** Upload `dist/linux/` targeting **Steam Linux Runtime 3.0 (Sniper)** (requires `--portable`).
- **itch.io:** Push `dist/linux/` via `butler push dist/linux <user>/frizzy-foe:linux`.

---

## Android Build & Google Play Publishing

### Local prerequisites
1. Install **OpenJDK 17**, **Android NDK r28+**, and Godot 4.8 export templates.
2. Run:
   ```bash
   rustup target add aarch64-linux-android
   cargo install cargo-ndk
   export ANDROID_HOME="$HOME/Android/Sdk"
   export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/<version>"
   ```
3. In Godot editor: **Project → Setup Android Build...** to install `godot/android/build` (Gradle template).

### Build & verify
```bash
./scripts/build_android.sh debug apk     # sideload test via adb install -r
./scripts/build_android.sh release aab   # Google Play release bundle
```
- `.cargo/config.toml` enforces `-Wl,-z,max-page-size=16384` so `libfrizzy_foe.so` passes Google Play's **16 KB page-size** check (Android 15+ / API 35+).
- `scripts/build_android.sh` stages `libfrizzy_foe.so` into `godot/bin/android/arm64-v8a/<mode>/` (non-dot directory matching `godot/frizzy_foe.gdextension`).
- Upload keystore signing is configured in Godot *Export → Android* (never commit `.jks` keystores or passwords to git).

---

## Note on Nintendo Switch 2
Retail Nintendo Switch 2 consoles do **not** allow sideloading. Commercial Switch 2 releases require an approved Nintendo Developer Portal account, signed NDA, Dev Kit, official NDA-gated Godot console middleware (e.g., W4 Games / Godot Foundation console templates), and a private Rust target. The ETC2/ASTC texture imports, graphics quality tiers, dual-stack IPv6 networking, and controller support built here carry forward directly if an official console port is pursued later.
