# Beacon & Pulse 📡⚡

**Hardware-accelerated, ultra-low-latency LAN & WAN remote desktop platform for high-FPS screen sharing, remote control, and unattended device management.**

Beacon & Pulse connects Windows workstations, Linux environments, and Android mobile devices through a lightweight, zero-cloud architecture designed for ultra-smooth desktop streaming, remote administration, and sub-15ms interaction.

> **CAPTURE → ENCODE → PACKETIZE → TRANSMIT → DECODE → DISPLAY → CONTROL**

[![Release](https://img.shields.io/badge/Release-v1.2.0-success.svg)](https://github.com/adarsh0044321/beacon-pulse/releases)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11%20%7C%20Linux%20%7C%20Android-brightgreen.svg)](https://developer.microsoft.com/en-us/windows/)
[![Rust](https://img.shields.io/badge/Rust-1.77%2B-orange.svg)](https://www.rust-lang.org)
[![React](https://img.shields.io/badge/React-18-blue.svg)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.4-blue.svg)](https://www.typescriptlang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-purple.svg)](https://tauri.app/)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

---

## 📦 Direct Downloads (v1.2.0 Release)

Pre-compiled production binaries and installers configured to run out-of-the-box across supported operating systems:

| Application / Package | Target Audience / Platform | Package Name | Download |
| :--- | :--- | :--- | :--- |
| **Beacon Host Setup** | Windows Broadcasters & Screen Sharers | `BeaconSetup.exe` | [📥 Download Host Setup (v1.2.0)](https://github.com/adarsh0044321/beacon-pulse/releases/download/v1.2.0/BeaconSetup.exe) |
| **Pulse Player Setup** | Windows Remote Viewers & Administrators | `PulseSetup.exe` | [📥 Download Player Setup (v1.2.0)](https://github.com/adarsh0044321/beacon-pulse/releases/download/v1.2.0/PulseSetup.exe) |
| **Pulse Player Android** | Android 8.0+ Mobile Viewers & Admins | `PulsePlayer-debug.apk` | [📥 Download Android APK (v1.2.0)](https://github.com/adarsh0044321/beacon-pulse/releases/download/v1.2.0/PulsePlayer-debug.apk) |
| **Windows Portable Bundle** | Portable / Zero-Install Users | `release-windows.zip` | [📥 Download Windows ZIP](https://github.com/adarsh0044321/beacon-pulse/releases/download/v1.2.0/release-windows.zip) |
| **Linux Portable Bundle** | Linux Headless Hosts & CLI Viewers | `release-linux.zip` | [📥 Download Linux ZIP](https://github.com/adarsh0044321/beacon-pulse/releases/download/v1.2.0/release-linux.zip) |

*The complete changelog, release assets, and release verification records are available on the [Official GitHub Releases Page](https://github.com/adarsh0044321/beacon-pulse/releases).*

> **Windows SmartScreen Note:** The standalone `.exe` installers are currently unsigned. If Windows Defender SmartScreen shows *"Windows protected your PC"*, click **More info → Run anyway**, or build directly from source using the instructions below.

---

## 📌 Overview & Problem Statement

Conventional remote desktop and screen sharing platforms suffer from inherent architectural compromises:
* **High Latency & Mandatory Cloud Relays**: Traditional tools (TeamViewer, AnyDesk, Chrome Remote Desktop) route video packets through third-party cloud brokers, inducing 80–250ms input lag, high jitter, and enterprise privacy vulnerabilities.
* **Excessive CPU Overhead & Electron Bloat**: Mainstream applications consume gigabytes of memory and multiple CPU cores just for rendering UI controls, causing frame drops and thermal throttling during intensive tasks or 3D gaming.
* **Rigid Capture Boundaries**: Existing solutions frequently force the user to broadcast their entire physical desktop, lacking granular single-window isolation, multi-window application grids, or selective dual-monitor presentation.
* **Fragile Sessions & Disconnect Freezes**: Network jitter or temporary host daemon crashes terminate sessions permanently, requiring manual host intervention, screen re-selection, and code re-sharing.
* **Unreliable Remote Administration**: Users lack integrated, low-latency command consoles, live process inspection tools, and clean offline loopback connections when disconnected from the internet.

**Beacon & Pulse** replaces these compromised tools with an ultra-lightweight, hardware-accelerated streaming and remote administration engine built in **Rust** and **React**. Operating directly over local networks (LAN) or across routers (WAN), it leverages zero-copy GPU capture, native Media Foundation H.264 encoding, RTP over UDP with XOR Forward Error Correction (FEC), sliding-window sequence tracking, and a resilient watchdog supervisor to deliver deterministic 60 FPS remote desktop streaming at sub-15ms latency.

---

## 📸 Application Interface Tour

Beacon & Pulse provides a clean, responsive glassmorphic user interface accessible via native desktop wrappers or standard modern web browsers:

### 🖥️ 1. Beacon Host Experience (Broadcast & Capture Engine)

| Capture Engine & Target Selector | Connected Devices & Live Telemetry | System Tray & Watchdog Supervisor |
| :---: | :---: | :---: |
| <img src="apps/ui/public/logo.png" width="220" alt="Capture Target Selector" /> | <img src="apps/ui/public/logo.png" width="220" alt="Connected Devices Dashboard" /> | <img src="apps/ui/public/logo.png" width="220" alt="Tray Supervisor" /> |
| *Single-window, full-display, or multi-window grid* | *Real-time bitrate, FPS, encoder stats, and viewer audit* | *Background crash recovery and silent tray operations* |

* **Dynamic Capture Targets**: Choose between single window capture, full physical display, multi-window grid, or dual-window side-by-side mode.
* **Live Telemetry & Diagnostics**: Monitor real-time encoding latency, network RTT, active frame rate (30 vs 60 FPS), and connected client IP addresses.
* **Dual UI Deployment Modes**: Run as a visual foreground dashboard at `http://localhost:45199` or as a silent background daemon monitored by the watchdog.

---

### 👁️ 2. Pulse Player Experience (Low-Latency Remote Workbench)

| Hardware-Accelerated Stream Viewport | Interactive Remote Shell & Task Killer | Android Mobile Client & Virtual Mouse |
| :---: | :---: | :---: |
| <img src="apps/ui/public/logo.png" width="220" alt="Stream Viewport" /> | <img src="apps/ui/public/logo.png" width="220" alt="Remote Administration" /> | <img src="apps/ui-android/app/src/main/res/mipmap-xxhdpi/ic_launcher.png" width="180" alt="Android Player" /> |
| *Sub-15ms WebCodecs H.264 decoding on HTML5 canvas* | *Full remote command console and host process management* | *MediaCodec acceleration, QR scanner, and touch trackpad* |

* **Hardware WebCodecs Playback**: Length-prefixed AVCC conversion and out-of-band SPS/PPS parameter generation enable zero-copy hardware video decoding inside modern browsers without extensions.
* **Integrated Administration Suite**: Execute shell commands via an interactive remote terminal (`cmd.exe`/`sh`), inspect active host tasks with PID-based process termination, and transfer files bidirectionally.
* **Mobile-First Android Client**: Native Android app equipped with MediaCodec acceleration, absolute canvas touch cursor, floating click triggers, and QR camera pairing.

---

## 🔄 Detailed Operational Flowcharts

### 1. End-to-End Operational Lifecycle & Actor Interaction
The following diagram illustrates how desktop frames are captured, encoded, transmitted over custom RTP/UDP, and rendered on the player client alongside bidirectional control and telemetry feedback:

```mermaid
flowchart TD
    subgraph HostCapture["🖥️ 1. Beacon Host Capture Pipeline (Rust Core)"]
        H1["Direct3D11 / DXGI DDA / WGC Hook"] --> H2["Zero-Copy Desktop Surface Acquisition"]
        H2 --> H3["Windows Media Foundation HW Encoder (NVENC/AMF/QSV)"]
        H3 --> H4["H.264 Annex-B Bitstream Generation"]
        H4 --> H5["RTP Packetizer & XOR FEC Parity Calculation"]
        H5 --> H6["2 MB Socket Buffer UDP Sender (Port 45100)"]
    end

    subgraph NetworkTransport["🌐 2. Network & NAT Traversal Layer"]
        N1["LAN Broadcast (Port 45199) / mDNS Discovery"]
        N2["Direct UDP Video Stream (Port 45100 → 45102)"]
        N3["TCP Control & Input Channel (Port 45101)"]
        N4["WebSocket Signaling Broker (Port 45188 / 8080)"]
    end

    subgraph PlayerEngine["👁️ 3. Pulse Player Engine (WebCodecs & React/Tauri)"]
        P1["UdpReceiver Socket & Sliding-Window SeqTracker"] --> P2["XOR FEC Loss Reconstruction & AVCC NAL Packager"]
        P2 --> P3["WebCodecs Hardware VideoDecoder (avc1.640033)"]
        P3 --> P4["HTML5 Canvas High-Frequency Render Loop"]
        P4 --> P5["Input Interceptor (Scan-Code Translation & ExtraInfo: 0xBEAC0D)"]
    end

    subgraph Supervision["🛡️ 4. Watchdog & Recovery Supervisor"]
        W1["Beacon Watchdog Daemon (beacon-watchdog.exe)"] --> W2{"Host Process Alive?"}
        W2 -- "Crashed / Terminated" --> W3["Read Registry Target & Exponential Back-Off Restart"]
        W2 -- "Healthy" --> W4["Sleep & Heartbeat Monitoring"]
        W3 --> H1
    end

    H6 ==> N2
    N2 ==> P1
    P5 ==> N3
    N3 ==> H1
    N1 -.-> P1
    N4 -.-> H1
    N4 -.-> P1
    W1 -.-> H1
```

---

### 2. Deterministic State Machine Flowchart
Beacon & Pulse enforces strict state transitions across both Host and Player services to prevent orphaned capture handles, port exhaustion, and frame transmission deadlocks:

```mermaid
stateDiagram-v2
    [*] --> IDLE : Service initializes & binds dual-stack IPC pipe

    IDLE --> CONFIGURING : User launches UI or Watchdog reads registry
    CONFIGURING --> BROADCASTING : Selects Window / Display / Grid target
    
    BROADCASTING --> PAIRING : Host generates 6-digit PIN or awaits unattended challenge
    
    PAIRING --> CONNECTED : Client connects over TCP & verifies challenge
    PAIRING --> IDLE : User clicks 'Stop Sharing' / timeout
    
    CONNECTED --> STREAMING : GPU encoder starts & UDP video pipeline opens
    
    STREAMING --> KEYFRAME_RECOVERY : Packet loss > 3% OR WebCodecs decode error
    KEYFRAME_RECOVERY --> STREAMING : Host delivers IDR slice (3s cooldown applied)
    
    STREAMING --> RECONNECTING : Network interface transition or signal drop
    RECONNECTING --> CONNECTED : Auto-reconnect succeeds via signaling broker
    RECONNECTING --> IDLE : Session closed / peer disconnected
    
    CONNECTED --> TERMINATING : UI closed / Stop Service clicked
    TERMINATING --> IDLE : Sockets released & watchdog cleared
    IDLE --> [*] : Process exit
```

---

### 3. Multi-Layer Security, Handshake & Pairing Flowchart
To safeguard unattended remote machines from unauthorized access, input loops, and network eavesdropping:

```mermaid
flowchart TD
    subgraph ClientAuth["📱 1. Player Connection Request"]
        C1["User Enters Host IP / Selects Discovered Peer"] --> C2{"Authentication Mode?"}
        C2 -- "Standard Mode" --> C3["6-Digit Ephemeral Pairing PIN"]
        C2 -- "Unattended Access" --> C4["Persistent Machine Password (UnattendedPin)"]
    end

    subgraph HandshakeValidation["🔒 2. Host Challenge-Response Engine"]
        H1["TCP Control Socket Accept (Port 45101)"] --> H2["Generate 32-Byte Cryptographic Nonce"]
        H2 --> H3["Transmit Nonce to Client"]
        C3 --> H4["Compute HMAC-SHA256(Nonce, Secret)"]
        C4 --> H4
        H4 --> H5["Verify Hash Against Host Registry Secret"]
        H5 -- "Match Failure" --> H6["❌ Reject Connection & Close TCP Socket"]
        H5 -- "Match Success" --> H7["Assign Client ID & Send Handshake Ack"]
    end

    subgraph InputSafety["🛡️ 3. Safe Remote Execution & Input Isolation"]
        H7 --> S1["Initialize Dedicated Remote Input Hook"]
        S1 --> S2["Inject Keyboard & Mouse via SendInput API"]
        S2 --> S3["Tag Injection ExtraInfo = 0xBEAC0D"]
        S3 --> S4["Filter Out Local Echoes & Prevent Recursion Loops"]
    end
```

---

## 🏗️ Core Modules & Architectural Features

### 📡 1. Beacon Host Core Service (`services/core` - Feature: `host`)
- **Zero-Copy Capture**: Direct3D11 surfaces are extracted via the **Windows Graphics Capture (WGC)** API or **DXGI Desktop Duplication API (DDA)** and maintained in VRAM without CPU memory copies.
- **Hardware Encoder Auto-Detection**: Dynamically loads GPU encoder MFTs through **Windows Media Foundation (WMF)**—prioritizing NVIDIA NVENC, AMD AMF, and Intel QuickSync, with automatic fallback to OpenH264.
- **Audio Capture & Streaming**: Captures system loopback audio via **CPAL** (WASAPI loopback on Windows) and encodes audio into low-bitrate **Opus** packets.
- **In-Process Signaling Broker**: Hosts an embedded WebSocket signaling server (`port 45188`) to facilitate WAN NAT traversal, SDP exchanges, and remote packet relaying.
- **Dual-Stack Loopback Binding**: Binds TCP listeners to `[::]:port` by default, guaranteeing seamless `localhost` access on both IPv4 and IPv6 even when the machine is disconnected from WiFi.

### 👁️ 2. Pulse Player Client & Multi-Platform Viewer (`apps/ui`)
- **WebCodecs API Hardware Decoding**: Converts incoming H.264 Annex-B streams into length-prefixed AVCC format on-the-fly and generates dynamic SPS/PPS `AVCDecoderConfigurationRecord` blocks to eliminate browser playback lag.
- **Aspect-Ratio & Letterbox Awareness**: Canvas coordinate normalizer compensates for client-side window aspect-ratio mismatches, mapping clicks precisely to remote screen coordinates.
- **Remote Administration Suite**:
  - **Interactive Terminal Shell**: Embedded CLI console executing `cmd.exe` or `sh` on the remote host with lossy UTF-8 transcoding.
  - **Host Process Explorer**: Real-time table of running processes with single-click process termination (`kill_host_process`).
  - **Chunked File Explorer**: Two-way file manager supporting uploads, downloads, renames, and deletions over the TCP control link.
- **Clean Service Termination**: Includes an integrated **Stop Service** button invoking the IPC `shutdown` command to stop background services and watchdogs cleanly.

### 🛡️ 3. Watchdog Process Supervisor (`services/watchdog`)
- **Crash Recovery**: Monitors `beacon.exe` and restarts it automatically with exponential back-off (starting at 3,000ms up to 30,000ms) upon unexpected termination.
- **Registry State Persistence**: Restores previous sharing parameters (`LastSharingTarget`, `LastSharingMode`, `Quality`, `Fps`) from `HKCU\Software\Beacon` on system boot.
- **Stale Process Cleansing**: Executes silent process termination of orphaned instances on startup using `CREATE_NO_WINDOW` flags to free up streaming and control ports.

### 📱 4. Android Mobile Client (`apps/ui-android`)
- **MediaCodec + SurfaceView Acceleration**: High-performance Android video pipeline decoding 1080p60 streams on mobile GPUs.
- **Dual Touch Interaction Modes**:
  - **Virtual Mouse Mode**: Canvas-drawn arrow cursor with touch acceleration and persistent on-screen Left/Right click trigger buttons.
  - **Direct Touch Mode**: Direct viewport touch mapping with long-press right-click detection.
- **QR Pairing Scanner**: Built-in ZXing camera scanner that parses host pairing codes instantly.

### ⚡ 5. Network Protocol & Transport Architecture (`shared`, `services/core/src/network`)
- **RTP over UDP with XOR FEC**: Slices large H.264 frames into sub-1200 byte packets (1173-byte payload) to avoid WAN Path MTU fragmentation. Generates parity packets via XOR operations to reconstruct lost packets without retransmissions.
- **Sliding-Window Sequence Tracker**: Implements a 64-packet bitmask in `SeqTracker` to filter duplicate, out-of-order, or delayed UDP datagrams.
- **2 MB Socket Buffers**: Configures `SO_RCVBUF` and `SO_SNDBUF` to 2,097,152 bytes across all UDP sockets, preventing kernel buffer overflows during 100 KB IDR keyframe bursts.
- **Adaptive Bitrate Scaling (ABR)**: Continuously evaluates packet loss and round-trip time via RTCP probe echo packets, dynamically dialing down bitrate or throttling frame rates (60 → 30 FPS) under network congestion.

---

## 🛠️ Complete IPC & Control Protocol Directory

| Command (`cmd`) | Parameters / Payload | Initiator | Role / Feature | Description |
| :--- | :--- | :--- | :--- | :--- |
| `start_share` | `target: CaptureTarget` | UI | Host | Initiates desktop or window capture pipeline |
| `stop_share` | — | UI | Host | Halts capture pipeline, releases GPU, and clears stream |
| `get_active_share` | — | UI | Host | Retrieves active capture target metadata and encoder FPS |
| `list_windows` | — | UI | Host | Enumerates visible desktop windows with HWNDs and titles |
| `list_monitors` | — | UI | Host | Enumerates active physical displays and monitor handles |
| `generate_pairing_code` | — | UI | Host | Generates new 6-digit challenge code with expiry |
| `get_active_clients` | — | UI | Host | Lists all currently connected remote viewer sessions |
| `kick_client` | `client_id: String` | UI | Host | Forcefully terminates a specific client's control socket |
| `set_bitrate` | `kbps: u32` | UI | Host | Dynamically updates GPU encoder bitrate |
| `discover_hosts` | — | UI | Player | Scans local subnet and listens for UDP broadcast beacons |
| `join_stream` | `host_ip, port, recv_port, code` | UI | Player | Connects to remote host control port and starts stream |
| `leave_stream` | — | UI | Player | Disconnects from host and resets local decoders |
| `request_keyframe` | — | UI | Player / Host | Forces host GPU encoder to emit an immediate IDR keyframe |
| `send_input` | `event: InputMsg` | UI | Player | Forwards scan-code keyboard or mouse inputs to host |
| `start_shell` | — | UI | Player | Spawns remote interactive terminal process (`cmd.exe`/`sh`) |
| `send_shell_input` | `text: String` | UI | Player | Sends text command into active remote shell stdin |
| `list_host_processes`| — | UI | Player | Retrieves list of running processes with PIDs and memory |
| `kill_host_process` | `pid: u32` | UI | Player | Terminates a process on the host machine |
| `send_file_start` | `name: String, size: u64` | UI | Player | Initiates chunked file transfer to host Downloads folder |
| `send_file_chunk` | `data: String` (base64) | UI | Player | Sends slice of file data to host file writer |
| `send_file_end` | — | UI | Player | Closes file handle and verifies file integrity |
| `send_wol_packet` | `mac: String` | UI | Player | Broadcasts Wake-on-LAN magic packet across subnet |
| `save_settings` | `settings: Value` | UI | Host / Player | Writes configuration keys to Registry and `settings.json` |
| `load_settings` | — | UI | Host / Player | Loads configuration keys from Registry / file storage |
| `shutdown` | — | UI | Host / Player | Stops watchdog, terminates service, and closes background processes |

---

## 💻 Technology Stack Reference

| Layer | Technology | Purpose |
| :--- | :--- | :--- |
| **Host & Core Backend** | Rust 1.77+, Tokio, Socket2 | Low-latency async runtime, raw socket control, multi-threading |
| **Video Capture** | Windows Graphics Capture (WGC), DXGI DDA, Direct3D11 | Zero-copy GPU desktop framebuffer acquisition |
| **Hardware Encoding** | Windows Media Foundation (NVENC / AMF / QSV), OpenH264 | Hardware H.264 video compression with software fallback |
| **Audio Capture** | CPAL, Opus-rs | WASAPI loopback audio capture and real-time Opus encoding |
| **Desktop UI / Frontend** | React 18, TypeScript 5.4, Vite, Zustand, TailwindCSS | High-performance dashboard, settings management, and canvas render |
| **Desktop Shell** | Tauri v2 | Lightweight native webview window container |
| **Mobile Client** | Kotlin, Android SDK 34, MediaCodec, SurfaceView | Native Android player application with hardware acceleration |
| **Networking & Streaming** | Custom RTP, XOR FEC, RTCP Probes, mDNS, UDP | Low-overhead datagram transmission with packet loss recovery |
| **Inter-Process Comm.** | Windows Named Pipes (`\\.\pipe\Beacon`, `\\.\pipe\Pulse`), WebSockets | IPC bridge between Rust background service and React UI |
| **Process Supervision** | Rust Watchdog Daemon (`beacon-watchdog.exe`), Win32 Registry | Crash recovery, auto-start, and configuration persistence |
| **Packaging & Installers** | C# (.NET Framework `csc.exe`) | Self-contained, single-file executable installers |

---

## 📂 Verified Project Structure

```text
beacon-pulse/
├── apps/
│   ├── ui/                       # React 18 / Tauri v2 Desktop & Web Interface
│   │   ├── src/                  # React application source code
│   │   │   ├── components/       # Reusable UI widgets (DebugOverlay, FileManager, etc.)
│   │   │   ├── pages/            # Viewports (Client.tsx, Host.tsx, Settings.tsx, Home.tsx)
│   │   │   └── store/            # Zustand state stores (ipc.ts, sessionStore.ts, settingsStore.ts)
│   │   ├── src-tauri/            # Tauri native Rust backend integration
│   │   ├── dist-host/            # Compiled static web assets embedded into Host binary
│   │   ├── dist-player/          # Compiled static web assets embedded into Player binary
│   │   └── package.json          # Node dependencies & Vite build scripts
│   └── ui-android/               # Native Android Player Client Application (Kotlin)
│       └── app/src/main/         # Activities, MediaCodec decoders, QR scanner, Touch handlers
├── services/
│   ├── core/                     # Core Rust Streaming Engine (beacon-pulse crate)
│   │   ├── src/
│   │   │   ├── bin/              # Binary entry points: host.rs (beacon) & player.rs (pulse)
│   │   │   ├── capture/          # DXGI and Windows Graphics Capture (WGC) implementations
│   │   │   ├── encoder/          # Media Foundation GPU encoder & OpenH264 fallback
│   │   │   ├── input/            # Win32 SendInput emulation & scan-code mapper
│   │   │   ├── ipc/              # Named Pipe server & embedded HTTP/WebSocket web server
│   │   │   ├── network/          # RTP packetizer, XOR FEC, UDP receiver, TCP listener, signaling
│   │   │   ├── audio/            # CPAL loopback capture & Opus audio encoding
│   │   │   └── registry.rs       # Windows Registry configuration abstraction
│   │   └── Cargo.toml            # Core crate dependencies and feature flags
│   └── watchdog/                 # Rust Watchdog Daemon Service (beacon-watchdog)
│       ├── src/main.rs           # Process monitoring, crash recovery, and registry restore
│       └── Cargo.toml            # Watchdog dependencies
├── shared/                       # Shared Data Structures & Wire Protocols
│   └── src/lib.rs                # Shared commands, events, telemetry structs, and packet headers
├── installer/                    # Standalone C# Setup Compilers & Manifests
│   ├── BeaconSetup.cs            # Host self-extracting installer source
│   ├── host/                     # Host resources (beacon.exe, beacon-watchdog.exe)
│   ├── player/                   # Player resources (pulse.exe, PulseSetup.cs)
│   └── Output/                   # Intermediate installer compilation artifacts
├── dist/                         # Packaged Production Binaries & Distributables
│   ├── BeaconSetup.exe           # Windows Host installer
│   ├── PulseSetup.exe            # Windows Player installer
│   ├── PulsePlayer-debug.apk     # Android Player release APK
│   ├── beacon.exe                # Standalone Host binary
│   ├── pulse.exe                 # Standalone Player binary
│   └── beacon-watchdog.exe       # Standalone Watchdog binary
├── scripts/                      # Auxiliary Automation & Helper Scripts
│   ├── package_installers.py     # C# compiler automation & asset packaging script
│   └── signaling_server.py       # Standalone Python WebSocket signaling server
├── docs/                         # Comprehensive Architecture & Extension Documentation
│   ├── ARCHITECTURE.md           # In-depth architectural blueprint
│   ├── BUILDING.md               # Detailed multi-platform build instructions
│   ├── SECURITY.md               # Threat modeling & security policy
│   └── CONTRIBUTING.md           # Guidelines for community contributions
├── Cargo.toml                    # Root Cargo workspace manifest
├── LICENSE                       # MIT Open Source License
└── README.md                     # Master project documentation
```

---

## 🚀 Getting Started & Local Development

### Prerequisites
* **Rust 1.77+** (with `x86_64-pc-windows-msvc` toolchain on Windows)
* **Node.js 18+** with `npm`
* **Visual Studio C++ Build Tools** (Windows SDK 10.0.19041+ for WGC/DXGI headers)
* **.NET Framework 4.5+ SDK** (`csc.exe` for C# installer packaging)
* **Android Studio** (Koala or Jellyfish, JDK 17, Android SDK 34) for Android builds

---

### 1. Clone the Repository
```bash
git clone https://github.com/adarsh0044321/beacon-pulse.git
cd beacon-pulse
```

---

### 2. Build the Web Frontends
The core Rust binaries embed the static React frontend assets using `rust-embed`. Build both Host and Player frontend bundles before compiling the backend:

```powershell
cd apps/ui
npm install

# Build the Host web interface (outputs to apps/ui/dist-host/)
npm run build:host

# Build the Player web interface (outputs to apps/ui/dist-player/)
npm run build:player

cd ../..
```

---

### 3. Compile the Rust Core Engine & Watchdog
Build all workspace crates in release mode:

```powershell
cargo build --release
```

Compiled binaries will be generated in `target/release/`:
* `target/release/beacon.exe` (Host streaming daemon)
* `target/release/pulse.exe` (Player streaming client)
* `target/release/beacon-watchdog.exe` (Supervisor daemon)

---

### 4. Compile Standalone Installers
To build the self-contained C# installers (`BeaconSetup.exe` and `PulseSetup.exe`) that bundle the release binaries as embedded resources:

```powershell
python scripts/package_installers.py
```
*Generated setup packages will be output directly to the `dist/` directory.*

---

### 5. Build the Android Player Application
```powershell
cd apps/ui-android
./gradlew assembleDebug
```
*Generated APK will be located in `apps/ui-android/app/build/outputs/apk/debug/app-debug.apk`.*

---

## 🔑 Default Ports & Network Configuration

| Port | Protocol | Default Interface | Traffic Direction | Purpose |
| :--- | :--- | :--- | :--- | :--- |
| **`45100`** | UDP | `0.0.0.0` / `[::]` | Host → Player | Hardware-accelerated H.264 video RTP packet stream with XOR FEC |
| **`45101`** | TCP | `0.0.0.0` / `[::]` | Inbound to Host | Control channel, challenge handshake, mouse/keyboard input injection |
| **`45102`** | UDP | `0.0.0.0` / `[::]` | Player Local Bind | Dedicated receiving socket on player for incoming video datagrams |
| **`45188`** | TCP / WS | `127.0.0.1` / `0.0.0.0` | Bidirectional | Built-in WebSocket signaling server for WAN NAT traversal |
| **`45199`** | TCP / HTTP | `[::]` / `0.0.0.0` | Inbound to Host | Host Localhost Web UI & Named Pipe IPC bridge (`\\.\pipe\Beacon`) |
| **`45199`** | UDP | Subnet Broadcast | Inbound / Outbound | Local area network auto-discovery beacons (`255.255.255.255:45199`) |
| **`45200`** | TCP / HTTP | `[::]` / `0.0.0.0` | Inbound to Player | Player Localhost Web UI & Named Pipe IPC bridge (`\\.\pipe\Pulse`) |

---

## 🧪 Automated Testing & Verification

Beacon & Pulse includes automated testing and verification protocols across its Rust crates and frontend components:

### 1. Run Rust Core Workspace Tests
```bash
cargo test --workspace
```
*Validates RTP packet slicing, FEC parity reconstruction, sliding-window `SeqTracker` mask verification, challenge-response auth hashing, and input scan-code translation tables.*

### 2. Verify Windows PE Subsystem Flags (Console Hiding)
Ensure release binaries are compiled with the GUI subsystem (`IMAGE_SUBSYSTEM_WINDOWS_GUI`) to prevent command prompt windows from opening:
```powershell
$bytes = [System.IO.File]::ReadAllBytes("target/release/beacon.exe")
$pe_offset = [BitConverter]::ToUInt32($bytes, 0x3c)
$subsystem = [BitConverter]::ToUInt16($bytes, $pe_offset + 92)
if ($subsystem -eq 2) { Write-Host "✓ Subsystem Verified: Windows GUI (No Console)" }
```

---

## 🗺️ Roadmap

Current and upcoming milestones for Beacon & Pulse:

| Milestone | Target Date | Focus Area | Key Deliverables |
| :--- | :--- | :--- | :--- |
| **v1.2.0** | **Completed** | **WAN Stability & Multi-Stack** | Signaling reconnection back-off, dual-stack `[::]` binding, 2 MB socket buffers, stop player UI controls |
| **v1.3.0** | Q3 2026 | **Virtual Extended Displays** | User-mode Indirect Display Driver (IDD) helper allowing clients to add secondary virtual monitors |
| **v1.4.0** | Q4 2026 | **WebRTC DataChannels** | Unify control, file transfer, and shell traffic under a single UDP channel alongside video |
| **v1.5.0** | Q1 2027 | **Cross-Platform Host** | Native Linux GPU capture via PipeWire/Wayland and macOS ScreenCaptureKit integration |

---

## 🔒 Security & Defense-in-Depth

* **Zero-Cloud Architecture**: Video frames and control inputs never transit external servers or third-party cloud infrastructure. All data flows peer-to-peer.
* **Cryptographic Challenge-Response Authentication**: Host machines verify connecting viewers using HMAC-SHA256 challenge-response handshakes against ephemeral 6-digit session codes or persistent unattended PINs.
* **Input Isolation & Anti-Recursion**: Injected mouse and keyboard actions are tagged with an OS signature (`dwExtraInfo = 0xBEAC0D`), allowing the client to ignore its own loopback actions and eliminate infinite input loops.
* **Memory-Only Processing**: Encoded video slices and audio frames exist solely in RAM and GPU VRAM buffers. No decrypted stream content is ever written to disk.
* **Elevated Installer Separation**: Standalone installers configure necessary Windows Firewall port rules during initial setup, ensuring the background services execute strictly under standard user privileges without runtime UAC elevation prompts.

For full vulnerability reporting procedures, see [`docs/SECURITY.md`](docs/SECURITY.md).

---

## 🤝 Contributing

Contributions, bug reports, and pull requests are welcome:
1. Fork the repository.
2. Create your feature branch (`git checkout -b feature/enhanced-fec`).
3. Commit your modifications (`git commit -m "feat: implement adaptive parity block sizing"`).
4. Run workspace tests to verify stability (`cargo test --workspace`).
5. Push your branch (`git push origin feature/enhanced-fec`).
6. Open a detailed Pull Request explaining your changes.

See [`docs/CONTRIBUTING.md`](docs/CONTRIBUTING.md) for full style guides and development conventions.

---

## 📄 License

Distributed under the **MIT License**. See [`LICENSE`](LICENSE) for complete terms.

---

## 👨‍💻 Author

**Adarsh Kumar Singh**  
*Built as an independent systems software project focused on applying hardware-accelerated GPU pipelines and low-latency networking to modern remote desktop architectures.*
