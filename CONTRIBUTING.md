# Contributing to Beacon & Pulse

Thank you for your interest in contributing to **Beacon & Pulse**! Whether you are fixing a bug, improving documentation, optimizing capture/encoding pipelines, or adding cross-platform support, we welcome your pull requests.

---

## Repository Layout

```text
lanshare/
├── apps/
│   ├── ui/             # React + TypeScript + Vite frontend & Tauri desktop wrapper
│   └── ui-android/     # Kotlin / Jetpack Compose Android Player (PulsePlayer)
├── services/
│   ├── core/           # Rust core library & host (`beacon`) / player (`pulse`) binaries
│   └── watchdog/       # Background supervisor (`beacon-watchdog`)
├── shared/             # Shared Rust protocols & security primitives
├── installer/          # C# single-file setup wrappers (`BeaconSetup.cs`, `PulseSetup.cs`)
└── scripts/            # Standalone signaling server (`signaling_server.py`) & helpers
```

---

## Development Setup

### Prerequisites
* **Rust** (`1.77+` with `rustfmt` and `clippy`)
* **Node.js** (`20+`) and **npm**
* **Windows 10/11** (for DXGI Desktop Duplication, Windows Graphics Capture, and C# installer builds via `.NET Framework csc.exe`)
* **Android Studio / JDK 17+** *(optional, for `apps/ui-android`)*

### 1. Build & Test the Rust Core
```powershell
cargo test --workspace
cargo clippy --all-targets --all-features
cargo fmt --all -- --check
```

### 2. Build the Web / Tauri Frontend
```powershell
cd apps/ui
npm install
npm run build:host
npm run build:player
```

### 3. Build the Android Client *(Optional)*
```powershell
cd apps/ui-android
./gradlew assembleDebug
```

---

## High-Impact Areas for Contributors

Looking for a place to start? Check our open issues tagged `good first issue` or `help wanted`, or consider tackling one of these areas:

1. **Linux Wayland Capture**: Add PipeWire / xdg-desktop-portal capture support alongside X11 in `services/core/src/capture/`.
2. **macOS Host Support**: Implement ScreenCaptureKit / VideoToolbox capture & encode backends.
3. **File Transfer Compression**: Add LZ4 or Zstd compression for directory listings and large file transfers.
4. **Audio Pipeline Latency**: Tune jitter-buffer and Web Audio Worklet playback in `apps/ui` and `services/core`.
5. **UI / Accessibility Polish**: Keyboard shortcut presets, multi-language localization, and mobile touch gesture refinements.

---

## Pull Request Checklist

Before opening a pull request, please make sure:
1. `cargo fmt --all -- --check` passes with no diffs.
2. `cargo test --workspace` passes with all tests green.
3. `npm run build:host` and `npm run build:player` compile cleanly without TypeScript errors.
4. Your PR describes **what** changed, **why**, and how you tested it.
5. Do not include local build artifacts (`target/`, `node_modules/`, `*.log`) in your commits.

---

## Security Disclosures

Please do **not** open public GitHub issues for security vulnerabilities. Review [docs/SECURITY.md](docs/SECURITY.md) for responsible disclosure instructions.
