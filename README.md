# OceanLauncher

A clean-room, zero-bloat native desktop launcher for **GTA VI PC compatibility layers**, built in **Rust** and [**GPUI 0.3.0**](https://gpui.rs/).

Designed directly after GTA VI's in-game interface: crisp `0px` geometry, full-bleed HD artwork with a seamless blurred-black bottom gradient on the `PLAY` screen, frosted Vice-plum blur menus, hairline-divided scroll lists, and zero dashboard clutter.

---

## Features

- **Full-Bleed `PLAY` Screen** — Random official HD wallpaper on launch, seamless blurred-black bottom gradient behind the single solid-white `PLAY` button and controls, and instant `[W]` wallpaper cycling.
- **`PORTS` Catalogue & Manager** — Compatibility discovery with rig-fit scoring (GPU, VRAM, RAM), sorting/filtering/search, and one-click install, launch, shader preparation, hardlink repair, uninstall, and folder access.
- **Per-Port `OPTIONS` Menu** — Scrollable environment-flag editor with GTA VI `Off/On` pill toggles, `< >` value steppers, inline text entry, and instant persistence.
- **Live `CONSOLE` & Telemetry** — Streaming stdout/stderr log viewer alongside live FPS, average FPS, 1% low, CPU, RAM, and VRAM readouts and curve charts.
- **`SESSIONS` History** — Recorded play sessions with FPS / 1% low and CPU / RAM telemetry graphs plus frame-time band breakdowns.
- **`SAVES` Manager** — Named snapshots, automatic pre/post-launch backups, restore/delete confirmation dialogs, and portable ZIP export.
- **`SETTINGS`** — Shared game folder picker, wallpaper cycle, console/report/auto-backup/motion toggles, and asynchronous toolchain checks (Git, Rust, Visual C++ runtime, DXC).
- **Fast & Responsive** — Pre-decoded `RenderImage` wallpaper caching (`1080p` sharp / `540p` blur), zero-clone scroll lists, non-blocking background checks, responsive 16:9 startup sizing, and native Windows minimize / maximize / restore / close & Snap Layouts (`WindowControlArea`).
- **Full Keyboard & Mouse Navigation** — Every screen is navigable with mouse or keyboard (`Q`/`E` switch tabs, `1`–`5` jump to tabs, `Up`/`Down` move selection, `Left`/`Right` step filters/values, `Enter` activate, `W` cycle wallpaper, `O` options, `C` console, `R` refresh, `Esc` back/close).
- **Portable Mode** — Drop an empty `portable.txt` beside the executable to keep all settings, cache, saves, and sessions in a local `data/` folder.

### Measured Cold Performance (Release Build, Windows)

| Metric | Value |
|---|---|
| Startup & catalogue load | ~20 ms |
| Ports snapshot load (11 ports) | ~32 ms |
| Wallpaper decode (`1080p` + `540p` blur + `540p` overlay) | ~19 ms |
| Idle memory footprint | ~95 MB RAM |

---

## Architecture

| Path | Description |
|---|---|
| `crates/ocean-core` | Platform-neutral models, recipe/runner parsers, path safety checks, and settings storage |
| `crates/ocean-platform` | OS boundary (data paths, process tree stop/suspend/resume, desktop shortcuts, shell open) |
| `crates/ocean-services` | Catalogue sync, rig-fit scoring, install/launch pipeline, console parser, session reports, save backups, dependency checks |
| `crates/oceanlauncher` | Native GPUI `0.3.0` UI (embedded SVG icons, cached `RenderImage` wallpapers, hairline scroll menus) |
| `Data/` | Canonical recipes (`Recipes/`), runners (`runners.json`), fallback snapshots, and local wallpaper target (`wallpapers/`) |
| `scripts/` | `fetch-wallpapers.py` (downloads & generates blurred backdrops) and `compile-gpui-shaders.py` (compiles D3D11 shaders without `fxc.exe`) |
| `remotion/` | Standalone 1080p60 showcase video project built with Remotion |

---

## Building from Source

### Prerequisites

- **Rust `1.100.1`** (pinned in [`rust-toolchain.toml`](rust-toolchain.toml))
- **Python 3** with **Pillow** (`pip install pillow`) for wallpaper generation
- **Windows:** MSVC toolchain with Windows SDK (recommended), **or** MinGW-w64 GNU (see shader step below)
- **Linux:** Standard system development libraries required by GPUI (`wayland`/`x11`/`fontconfig`)

### 1. Fetch Wallpapers (Optional)

Wallpapers are not checked into git. Generate the sharp `1920×1080`, frosted Vice-plum `960×540`, and `PLAY` blurred-black overlay sets locally:

```sh
python scripts/fetch-wallpapers.py
```

*(The launcher still starts cleanly without wallpapers using its solid plum fallback.)*

### 2. Compile GPUI Shaders (Windows MinGW-w64 GNU Only)

If building on Windows without the Windows SDK (`fxc.exe`), compile `gpui_renderer_d3d11`'s HLSL shaders using `System32\d3dcompiler_47.dll`:

```sh
cargo fetch
python scripts/compile-gpui-shaders.py
copy .cargo\config.example.toml .cargo\config.toml
```

### 3. Test & Build

```sh
cargo test --workspace
cargo build --release -p oceanlauncher
```

Launch via [`OceanLauncher.cmd`](OceanLauncher.cmd) or run `target/release/oceanlauncher.exe`.

### CLI Flags

| Flag | Description |
|---|---|
| `--version` | Print OceanLauncher version |
| `--help` / `-h` | Show usage text |
| `--diag` | Print load timings, asset root, installed ports, sessions, and wallpaper decode check |
| `--selftest` | Run backend integrity self-tests and write `selftest.log` |

---

## Showcase Video (`remotion/`)

A standalone 20-second `1920×1080` `60fps` showcase video matching OceanLauncher's UI and Vice-plum aesthetic lives in [`remotion/`](remotion/):

```sh
cd remotion
npm install
npm run setup     # syncs Data/wallpapers/* and synthesizes public/audio/ocean_theme.wav
npm run dev       # opens Remotion Studio
npm run render    # outputs out/oceanlauncher-showcase.mp4
```

*(If you don't want Remotion to download Chromium, pass `--browser-executable="/path/to/chrome"`.)*

---

## Data & Storage

By default, OceanLauncher stores settings, cache, sessions, and save backups in:

- **Windows:** `%LOCALAPPDATA%\OceanLauncher`
- **Linux:** `$XDG_DATA_HOME/OceanLauncher` (default `~/.local/share/OceanLauncher`)

Create an empty `portable.txt` next to the binary to isolate everything inside `./data/` instead.

---

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for workspace boundaries, safe-Rust rules (`unsafe_code = "deny"`), and test instructions.

## License & Disclaimer

Licensed under the [**Apache License 2.0**](LICENSE).

OceanLauncher is an independent open-source launcher frontend. It does **not** include game files, executables, proprietary SDKs, or copyrighted artwork. Trademarks and game titles belong to their respective owners.
