<div align="center">

<img src="assets/icon.png" width="96" height="96" alt="Hue Studio icon" />

# Hue Studio (`hue-gpui`)

**A fast, GPU-accelerated Philips Hue desktop & macOS menu bar client built in Rust with [GPUI](https://crates.io/crates/gpui) and the Philips Hue CLIP v2 local HTTPS API.**

![Rust](https://img.shields.io/badge/Rust-2024-orange?logo=rust&logoColor=white)
![GPUI](https://img.shields.io/badge/GPUI-0.2-blue)
![Philips Hue](https://img.shields.io/badge/Hue-CLIP%20v2-a855f7)
![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows-22c55e)

<br />

<img src="assets/screenshot-studio.png" alt="Hue Studio 3-pane desktop interface with Light Inspector" width="100%" />

</div>

---

## Highlights

- **Dual-Window Native Experience** — Lives cleanly in your macOS top menu bar (`NSStatusItem`) and **Windows System Tray** (live on/off bulb icon, tooltip, left-click quick-control popover, and right-click menu), with a full 3-pane **Hue Studio** window featuring a custom dark titlebar on Windows.
- **Luminous Dark Ambient UI** — Every room hero card, scene chip, and light card dynamically glows with each bulb's actual CIE xy / Kelvin color, rendered at native refresh rates on the GPU via GPUI.
- **Full Philips Hue CLIP v2 Local API**:
  - **Network-Wide Auto-Discovery** — Scans all local IPv4 subnets, mDNS (`_hue._tcp.local`), SSDP/UPnP, and MeetHue cloud in parallel, or enter a Bridge IP manually.
  - One-click **Link Button Pairing** (`POST /api`) with persistent local config storage.
  - **Real-time SSE Event Stream** (`/eventstream/clip/v2`) so physical Hue dimmer switches, motion sensors, and mobile app changes stay synced live.
  - Rooms, Zones, Individual Lights, Master Room Brightness, and **All On / All Off** controls.
  - **Scenes** with extracted color palette swatches and both **Static** and **Dynamic (`▶`)** playback.
- **Precision Light Inspector** — GPU-painted draggable sliders for **Brightness**, **0°–360° Hue Spectrum**, **Saturation**, and **2000K–6500K White Color Temperature**, plus curated color swatches, Kelvin presets, configurable fade transition speed (`Instant`, `Crisp`, `Smooth`, `Slow`), and **Hue Dynamic Effects** (`Candle`, `Fire`, `Prism`, `Sparkle`, `Opal`, `Glisten`).
- **Built-in Demo Mode** — Launches immediately with a realistic 4-room, 10-light, 10-scene virtual home when no Bridge is configured, so you can explore every control before pairing.

---

## More Views

<table>
  <tr>
    <td width="34%" align="center" valign="top">
      <img src="assets/screenshot-popover.png" alt="macOS Menu Bar Quick-Control Popover" width="100%" />
      <br />
      <sub><b>macOS Menu Bar Popover</b> — Instant room switching, master dimming, scenes, and inline quick-edit controls docked under the menu bar icon.</sub>
    </td>
    <td width="66%" align="center" valign="top">
      <img src="assets/screenshot-effects.png" alt="All Lights and Dynamic Effects Inspector" width="100%" />
      <br />
      <sub><b>Whole Home & Dynamic Effects</b> — Browse all rooms, zones, and 10+ scenes at once, or trigger native Hue dynamic effects like <i>Prism</i>, <i>Candle</i>, and <i>Fire</i>.</sub>
    </td>
  </tr>
</table>

---

## Quick Start

```bash
git clone git@github.com:alekangelov/hue-gpui.git
cd hue-gpui
cargo run --release
```

On macOS, `hue-gpui` opens its docked menu bar popover on launch (click **Studio ↗** to open the full window). On Linux and Windows, it opens directly into the full Hue Studio window.

### Install on Windows

Download **`HueStudio-Setup-x64.exe`** (installer) or **`hue-gpui-windows-x64.zip`** (portable) from [GitHub Releases](https://github.com/alekangelov/hue-gpui/releases), or install locally from source:

```powershell
.\scripts\install-windows.ps1 -DesktopShortcut -StartWithWindows
```

This installs `hue-gpui.exe` to `%LOCALAPPDATA%\Programs\Hue Studio`, creates Start Menu / Desktop shortcuts, and registers an uninstaller in Windows **Apps & Features**.

### Package as a macOS `.app` Bundle

Install **Hue Studio.app** directly into `/Applications` (complete with generated squircle `.icns` app icon, `LSUIElement` menu-bar-only Dock behavior, and ad-hoc code signing):

```bash
./scripts/package-macos-app.sh
```

You can also pass a custom install directory as the first argument:

```bash
./scripts/package-macos-app.sh ~/Applications
```

---

## Connecting Your Philips Hue Bridge

1. Open **Bridge Settings** in the Hue Studio sidebar.
2. Click **Auto-Discover on LAN** (or enter your Bridge IP manually, e.g. `192.168.1.50`).
3. Press the physical **Link** button on top of your Hue Bridge and click **Pair** in the app.

Credentials are saved locally to your platform config directory:

- **macOS**: `~/Library/Application Support/hue-gpui/config.json`
- **Linux**: `~/.config/hue-gpui/config.json`
- **Windows**: `%APPDATA%\hue-gpui\config.json`

### Environment Variable Overrides (Optional)

You can bypass or override saved credentials via environment variables:

```bash
HUE_BRIDGE_IP=192.168.1.50 HUE_APP_KEY=your-hue-app-key cargo run --release
```

---

## Keyboard Shortcuts

| Shortcut | Action |
| --- | --- |
| `Cmd/Ctrl + R` | Refresh full state from the Hue Bridge |
| `Esc` | Close the Light Inspector panel |
| `Cmd/Ctrl + Q` | Quit Hue Studio |

---

## Architecture

```text
src/
├── main.rs            # GPUI application bootstrap, macOS tray observer & window launch
├── config.rs          # Persistent JSON config & env var overrides
├── platform_tray.rs   # Native macOS NSStatusItem menu bar icon, tooltip & anchor geometry
├── hue/
│   ├── client.rs      # Async CLIP v2 HTTPS client, pairing, discovery & SSE event stream
│   ├── color.rs       # CIE xy <-> sRGB <-> HSV and Mirek <-> Kelvin color conversions
│   ├── mock.rs        # Built-in 4-room, 10-light, 10-scene Demo Mode home
│   └── types.rs       # CLIP v2 resource models (Light, Room, Zone, Scene, GroupedLight)
└── ui/
    ├── app.rs         # Shared HueApp entity, AppShell window coordinator & live SSE sync
    ├── popover.rs     # Docked macOS menu bar quick-control popover
    ├── sidebar.rs     # Rooms, Zones, connection status & All On/Off controls
    ├── stage.rs       # Room hero header, scene cards & glowing light grid
    ├── inspector.rs   # Brightness, Color, Whites, Effects & fade transition inspector
    ├── connect.rs     # Bridge discovery & Link Button pairing view
    ├── slider.rs      # GPU-painted draggable sliders (brightness, hue, saturation, Kelvin)
    ├── components.rs  # Reusable light orbs, toggles & badges
    ├── text_input.rs  # Native GPUI text input component
    └── theme.rs       # Obsidian dark theme palette & luminous color helpers
scripts/
└── package-macos-app.sh  # Release bundler + procedural 1024px .icns generator for macOS
```

---

## Platform Build Dependencies

- **macOS**: Xcode Command Line Tools (`Metal` backend)
- **Windows**: Visual Studio Build Tools (`DirectX` backend)
- **Linux (Ubuntu/Debian)**:
  ```bash
  sudo apt-get install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
    libx11-xcb-dev libxcb1-dev libxcb-render0-dev libxcb-shape0-dev \
    libxcb-xfixes0-dev libvulkan-dev libasound2-dev pkg-config clang
  ```
