<div align="center">
  <img src="https://github.com/bsthen/TickyNote/blob/main/assets/logo.png?raw=true" alt="TickyNote Logo" width="96" height="96" />
  <h1>TickyNote</h1>
  <p>
    A lightweight, zero-GPU (<strong>CPU-only</strong>) <strong>Sticky Note &amp; KPI Task Manager</strong> desktop application built with <strong>Rust</strong> and <strong>Slint</strong>, designed with a clean <strong>Monochrome Radix / Base UI</strong> aesthetic.
  </p>
  <p>
    <a href="https://github.com/bsthen/TickyNote/releases/latest"><strong>Download Latest Release</strong></a> ·
    <a href="https://github.com/bsthen/TickyNote/issues">Report Bug</a>
  </p>
</div>

---

## Overview

**TickyNote** is an open-source, single-binary desktop task utility built for developers and everyday professionals who want a fast, distraction-free workspace anchored neatly to the corner of their screen. Powered by Slint's pure CPU software renderer, it uses **0% GPU** and **~15–20 MB RAM**, running completely offline with zero external runtime dependencies—ideal for laptops (without waking discrete GPUs), virtual machines, and stripped-down OS environments such as Windows 10/11 Enterprise LTSC.

## Screenshots

| Compact Sticky Mode | Full-Screen KPI Workspace |
| :---: | :---: |
| <img src="https://github.com/bsthen/TickyNote/blob/main/assets/screenshot_min.png?raw=true" alt="TickyNote Compact Mode" width="320" /> | <img src="https://github.com/bsthen/TickyNote/blob/main/assets/screenshot_full.png?raw=true" alt="TickyNote Full Screen Workspace" width="520" /> |

## Features

- **Monochrome Radix / Base UI Design System:**
  - Minimalist Zinc monochrome palette with `1px` hairline borders, sharp corners (`4px–8px`), custom select menus, rounded-square checkboxes, and keyboard `Esc` dismissal.
  - Native OS window frame with automatic Dark/Light title bar synchronization (`dwmapi` on Windows) and **Dark / Light Mode** switching.
  - Compact header overflow menu (`⋯`) to keep the workspace clutter-free.
- **Responsive Compact & Full-Screen Modes:**
  - Launches in a compact sticky window anchored cleanly at the bottom-right corner above the taskbar.
  - Automatically expands into a split-pane **Workspace Overview** dashboard when widened or maximized (`≥ 720px`), displaying **Completion Rate**, **On-Time Delivery %**, KPI stat tiles, and **Active Workload Breakdown**.
- **Bilingual Interface & Typography (ភាសាខ្មែរ / English):**
  - Instant one-click language switching between **English** and **Khmer (ភាសាខ្មែរ)** with persisted language preference.
  - Embedded **Kantumruy Pro** TrueType fonts for crisp Khmer and Latin rendering across all platforms without requiring system font installation.
- **Rich Task Management & Smart UX:**
  - Quick add (`Enter`), one-click completion checkboxes, and *Clear completed* cleanup.
  - **Drag-and-Drop Reordering** via the 6-dot drag handle (`⋮⋮`) with a live drop-slot indicator line.
  - Full modal editing (`✎` or double-click) for task title, emoji tag, priority status, and due date.
  - Color-coded status levels (*Normal*, *Low*, *In progress*, *Medium*, *High*, *Urgent*, *On hold*) and a built-in **48-emoji tag picker**.
  - **Smart Hover Tooltips:** Automatically displays full text when hovering over truncated long task titles and explains unlock dates on future-dated locked tasks.
- **Interactive Calendar Date Picker & Date Tabs:**
  - Visual monthly calendar grid (`Su–Sa`) with month navigation, quick presets (*Today*, *Tomorrow*, *Clear*), and manual `YYYY-MM-DD` entry.
  - Dynamic date filter tabs and automatic task locking for future-dated items until their scheduled date arrives.
- **Executive True-Vector KPI PDF Export:**
  - Generates multi-page A4 vector PDF performance reports in the background without freezing the UI.
  - Includes KPI summary cards, a vector Donut breakdown chart, a Daily Productivity bar chart, structured task tables, and a sign-off block.
  - Full **Khmer (Kantumruy Pro)** OpenType shaping (`rustybuzz`) and selectable Unicode text (`ToUnicode` CMap) when exported in Khmer or English.
- **Offline JSON Storage, Backup & Smart Merge:**
  - Export tasks to `tasks.json` and import with **Smart Merge** (deduplicating and syncing completion states) or **Replace All**.
  - All tasks and preferences are stored locally offline:

| Operating System | Storage Directory |
| :--- | :--- |
| **Windows** | `%APPDATA%\TickyNote\tasks.json` |
| **macOS** | `~/Library/Application Support/TickyNote/tasks.json` |
| **Linux** | `~/.config/TickyNote/tasks.json` |

## Download & Installation

Pre-built binaries for **Windows**, **macOS**, and **Linux** are available on the [GitHub Releases](https://github.com/bsthen/TickyNote/releases/latest) page:

| Platform | Architecture | Download File |
| :--- | :--- | :--- |
| **Windows** | 64-bit (`x86_64`) | `TickyNote.exe` or `.zip` |
| **macOS** | Apple Silicon (`arm64`) | `.dmg` or `.zip` (`TickyNote.app`) |
| **macOS** | Intel (`x86_64`) | `.dmg` or `.zip` (`TickyNote.app`) |
| **Linux** | 64-bit (`x86_64`) | `tickynote` binary or `.tar.gz` |

### Platform Setup & First Launch

- **Windows:**
  No installation required—run `TickyNote.exe` directly. To launch automatically on startup, press `Win + R`, run `shell:startup`, and place a shortcut to `TickyNote.exe` inside.

- **macOS (Apple Silicon & Intel):**
  Because the app is ad-hoc signed (not notarized with a paid Apple Developer ID), macOS Gatekeeper may block it on first launch with an *"unidentified developer"* or *"damaged and can't be opened"* warning.
  1. Download the `.dmg` (or extract the `.zip`) and drag **`TickyNote.app`** into your **`/Applications`** folder.
  2. Open **Terminal** and run:
     ```bash
     xattr -cr /Applications/TickyNote.app && killall Dock
     ```
  3. Launch **TickyNote** normally from Spotlight, Launchpad, or `/Applications`.

- **Linux:**
  Make the downloaded binary executable before running (built on Ubuntu 22.04 LTS for `glibc >= 2.35`):
  ```bash
  chmod +x tickynote-x86_64-unknown-linux-gnu
  ./tickynote-x86_64-unknown-linux-gnu
  ```

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

## Building from Source

Requires a recent stable [Rust toolchain](https://rustup.rs).

```bash
git clone [https://github.com/bsthen/TickyNote.git](https://github.com/bsthen/TickyNote.git)
cd TickyNote
cargo run --release
```

On Debian/Ubuntu Linux, install the required X11/Wayland windowing and font development libraries first:

```bash
sudo apt-get install -y libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libx11-dev libxcursor-dev \
  libxrandr-dev libxi-dev libfontconfig1-dev pkg-config
```

## Contributing

Contributions, bug reports, and feature ideas are welcome! Feel free to **fork** this repository and submit a Pull Request.

## License

This project is open-source and available under the [MIT License](LICENSE).