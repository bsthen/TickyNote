# 📝 TickyNote

A modern, frameless **Sticky Note & To-Do List** desktop app written in Rust with
[`eframe`/`egui`](https://github.com/emilk/egui). Tiny single binary, no runtime needed. Uses the OpenGL (glow) renderer so it runs on older GPUs and drivers.

## Features

- Frameless window with a custom title bar, rounded corners (16 px) and a soft shadow
- Dark slate theme by default, plus a low-glare light theme (toggle in the header)
- Compact **320×460** sticky mode, placed near the right edge of your screen on launch
- Drag the title bar anywhere · resize from the bottom-right grip
- 📌 **Pin** = always on top · minimize & close buttons
- **Expand** button (or double-click the title bar) → full workspace view with stats and
  task timestamps; click again to return to the exact sticky size and position
- Add (`Enter`), tick, inline edit (double-click or ✎), delete (hover ×), *Clear completed*
- Quick **emoji picker** (📌 🔥 ✅ ⚡ 💻 🚀 📅 ⚠ 🎯 💡 🛠 📝) and system emoji/Unicode font fallbacks
- Everything (tasks, theme, pin state) is saved automatically to `tasks.json`:

| OS      | Location                                                  |
|---------|-----------------------------------------------------------|
| Windows | `%APPDATA%\TickyNote\tasks.json`                        |
| macOS   | `~/Library/Application Support/TickyNote/tasks.json`    |
| Linux   | `~/.config/TickyNote/tasks.json`                        |

## Local development

Requires a recent stable Rust toolchain (<https://rustup.rs>).

```bash
cargo run              # debug build
cargo test             # unit tests for the data model / persistence
cargo run --release    # optimized, size-minimal build
```

**Linux build dependencies** (Debian/Ubuntu):

```bash
sudo apt-get install -y libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libxkbcommon-x11-dev libssl-dev libgtk-3-dev libwayland-dev \
  libx11-dev libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dev pkg-config
```

The release profile uses `opt-level = "z"`, `lto = true`, `strip = true`, `codegen-units = 1`
and `panic = "abort"` for a small binary. On Windows release builds the console window is
hidden via `windows_subsystem = "windows"` (debug builds keep the console for logs). Startup errors and panics are written to `error.log` next to `tasks.json`.

## Push to GitHub

```bash
git init
git add .
git commit -m "Initial commit"
git branch -M main
git remote add origin https://github.com/<your-user>/<your-repo>.git
git push -u origin main
```

## Automated cross-platform releases

`.github/workflows/release.yml` builds in parallel and publishes a GitHub Release.

**Option A – push a version tag**

```bash
git tag v0.1.0
git push origin v0.1.0
```

**Option B – manual run**: GitHub → *Actions* → *Release* → *Run workflow*, and enter a tag
such as `v0.1.0`.

Attached to the release:

| Platform | Target | Files |
|----------|--------|-------|
| Windows  | `x86_64-pc-windows-msvc`  | `.exe` and `.zip` |
| Linux    | `x86_64-unknown-linux-gnu`| binary and `.tar.gz` |
| macOS (Apple Silicon) | `aarch64-apple-darwin` | `.dmg` and `.zip` (`TickyNote.app`) |
| macOS (Intel)         | `x86_64-apple-darwin`  | `.dmg` and `.zip` (`TickyNote.app`) |

Make sure *Settings → Actions → General → Workflow permissions* allows read & write
(the workflow also requests `contents: write` itself).

> **macOS note:** the app is ad-hoc signed, not notarized. On first launch, right-click the
> app → **Open**. **Linux:** `chmod +x tickynote` before running the raw binary.

## Project layout

```
Cargo.toml
src/main.rs      window setup, viewport flags, font fallbacks
src/app.rs       title bar, drag, pin, expand/restore, theme, emoji picker, task UI
src/models.rs    Task / AppState, JSON persistence, unit tests
.github/workflows/release.yml
```
