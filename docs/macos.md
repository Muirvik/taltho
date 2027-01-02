# Smidvi on macOS

Smidvi runs on Apple Silicon Macs (macOS 13 and newer) as a native desktop app (`Smidvi.app`) distributed in a disk image (`Smidvi-<version>-arm64.dmg`).

## Installing

1. Open `Smidvi-<version>-arm64.dmg` and drag **Smidvi** into **Applications**.
2. Because this build is not notarized with an Apple Developer certificate yet, macOS Gatekeeper can warn on first launch. Right-click `Smidvi.app` and choose **Open**, or allow it under *System Settings > Privacy & Security*.
3. Choose whether to connect to an existing Smidvi server or run Smidvi locally on this Mac with full rights.

## Data and settings

- Desktop settings: `~/Library/Application Support/smidvi-desktop/config.json`
- Local server data: `~/Library/Application Support/Smidvi/`
- Start at login (optional): `~/Library/LaunchAgents/com.smidvi.desktop.plist`
- Shielded mode with Docker Desktop is not tested on macOS yet and is disabled in the wizard.

## Building from source

From a macOS machine with Xcode Command Line Tools and Rust (`rustup`) installed (and `web/dist` already built):

```sh
bash packaging/macos/build.sh
```

The script checks the web bundle for stale sources, verifies the app signature and runs `hdiutil verify` on the disk image. Use a new `SMIDVI_MAC_OUT` directory to keep earlier builds intact.

The app bundle (`Smidvi.app`) and disk image (`Smidvi-<version>-arm64.dmg`) are written to `.test/macos-build/` (or `SMIDVI_MAC_OUT`).
