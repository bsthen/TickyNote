<div align="center">
  <img src="https://github.com/bsthen/TickyNote/blob/main/assets/logo.png?raw=true" alt="TickyNote Logo" width="96" height="96" />
  <h1>TickyNote</h1>
  <p>
    A lightweight, modern, frameless <strong>Sticky Note &amp; To-Do List</strong> desktop application built with Rust (<code>eframe</code> / <code>egui</code>).
  </p>
  <p>
    <a href="https://github.com/bsthen/TickyNote/releases/latest"><strong>Download Latest Release</strong></a> ·
    <a href="https://github.com/bsthen/TickyNote/issues">Report Bug</a>
  </p>
</div>

---

## Overview

**TickyNote** is an open-source, single-binary desktop utility designed for developers and everyday users who want a fast, distraction-free task list pinned neatly to the edge of their screen. It runs completely offline with zero external runtime dependencies, making it ideal even for stripped-down OS environments such as Windows 10 Enterprise LTSC.

## Screenshots

| Minimal Sticky Mode | Expanded Workspace Mode |
| :---: | :---: |
| <img src="https://github.com/bsthen/TickyNote/blob/main/assets/screenshot_min.png?raw=true" alt="TickyNote Minimal Mode" width="320" /> | <img src="https://github.com/bsthen/TickyNote/blob/main/assets/screenshot_full.png?raw=true" alt="TickyNote Full Screen Mode" width="520" /> |

## Features

- **Frameless Sticky Design:** Custom title bar with rounded corners (`16px`), soft window shadow, and smooth resizing.
- **Minimal & Expanded Modes:** Launches in a compact `320×460` sticky window near the right edge of your screen, with a one-click toggle (or double-click title bar) to expand into a full workspace dashboard.
- **Always on Top (Pin):** Keep your daily tasks floating above other windows without blocking your workflow.
- **Rich Task Management:**
  - Quick add (`Enter`), one-click completion checkboxes, and *Clear completed* cleanup.
  - Full inline editing (`✎` or double-click) for task text, emoji, priority status, and due dates.
  - Color-coded status levels (*Normal*, *Low*, *In progress*, *Medium*, *High*, *Urgent*, *On hold*).
  - Built-in **48-emoji picker** with full Unicode/emoji font fallback across Windows, macOS, and Linux.
- **Dark & Light Themes:** Low-glare Dark Slate default theme with a quick header toggle for Light Mode.
- **Hardware-Friendly Renderer:** Powered by OpenGL (`glow`) so it runs smoothly even on older GPUs and virtual machines.
- **Local JSON Storage:** All tasks and preferences are saved automatically offline:

| Operating System | Storage Path |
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
  Because the app is ad-hoc signed (not notarized with a paid Apple Developer ID), macOS Gatekeeper will block it on first launch with a *"damaged and can't be opened"* or *"unidentified developer"* warning.
  1. Download the `.dmg` (or extract the `.zip`) and drag **`TickyNote.app`** into your **`/Applications`** folder.
  2. Open **Terminal** and run the following command to clear the quarantine flag and refresh the Dock icon:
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

## Building from Source

Requires a recent stable [Rust toolchain](https://rustup.rs).

```bash
git clone [https://github.com/bsthen/TickyNote.git](https://github.com/bsthen/TickyNote.git)
cd TickyNote
cargo run --release
```

On Debian/Ubuntu Linux, install the required GUI development libraries first:

```bash
sudo apt-get install -y libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libssl-dev libgtk-3-dev libwayland-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev pkg-config
```

## Contributing

Contributions, bug reports, and feature ideas are welcome! Feel free to **fork** this repository and submit a Pull Request.

## License

This project is open-source and available under the [MIT License](LICENSE).