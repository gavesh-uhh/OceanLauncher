# OceanLauncher

A fast, clean-room desktop launcher for **GTA VI PC compatibility layers**, written in **Rust** and [**GPUI 0.3.0**](https://gpui.rs/).

Most launchers get cluttered fast. OceanLauncher goes the other way: sharp `0px` edges, a full-bleed wallpaper with a single `PLAY` button up front, frosted plum-tinted menus behind the tabs, and keyboard support everywhere.

![OceanLauncher Play Screen](docs/screenshots/play.jpg)

## What it does

- **Play screen:** Opens straight onto the default HD wallpaper with a blurred black fade behind the `PLAY` button and bottom key hints. Hit `W` whenever you want to swap artwork.
- **Ports:** Browse available compatibility ports with rig-fit scoring (based on your GPU, VRAM, and RAM), filter/sort/search, and install, launch, prepare shaders, repair links, uninstall, or open the folder in one click.
- **Options:** Per-port environment flag editor that merges shipped recipe flags with each port's local `flags.json`. Uses `Off/On` toggles, `< >` value steppers, and text fields, and automatically detects local runtime DLL folders (`dlss`, `fsr`, `xess`, `streamline`) on launch.
- **Live console:** Streams stdout/stderr while a port runs (including the resolved launch env), next to live FPS, average FPS, 1% low, CPU, RAM, and VRAM numbers and graphs.
- **Sessions:** Keeps past play sessions with frame rate and system-load graphs plus frame-time band bars.
- **Saves & Save Editor:** Create named backups, toggle automatic backups before launch or after exit, restore/delete snapshots, or export everything to a ZIP. Switch to the `SAVE EDITOR` sub-tab to edit Pocket Cash, BuckMe Checking, Family Savings, Player Health, Player Armor, and Save Title with automatic backups, decryption read-back checks, and safe `v<N+1>` commits. Encryption keys are never bundled in the repo and stay local in `%LOCALAPPDATA%\OceanLauncher\save-keys.json`.
- **Gallery:** Automatically reads in-game phone camera photos straight out of `7952987A\storage\` (`ASAV` containers with embedded JPEGs) and `screenshots\`, deduplicates thumbnails, shows live previews, copies images to the clipboard for instant sharing (`Ctrl+V`), opens them in your viewer, or exports individual and batch `.jpg`/`.png` files.
- **Settings & Presets:** Split into `PRESETS & TUNING` (6 built-in profiles plus an editable, persistent `Custom` profile that auto-applies to `options.json`, `flags.json`, and `settings.ini`), `GRAPHICS INI`, `RUNTIMES`, and `LAUNCHER` (game folder, wallpaper auto-download, console, reports, auto-backups, update checks, reduced motion, and tool checks).
- **Controls:** Everything works with a mouse or keyboard (`Q`/`E` to switch tabs, `1`-`6` to jump straight to one, `Tab` to switch sub-tabs, arrow keys to move and step values, `Enter` to activate, `W` for wallpaper, `O` for options, `C` for console, `R` to refresh, `Esc` to go back). You can also drag the window from anywhere across the top header or open Play wallpaper.
- **Portable mode:** Drop an empty `portable.txt` next to the executable and all settings, caches, saves, and sessions stay inside `./data/`.

It also caches decoded wallpapers in memory (`1080p` sharp, `540p` blurred), keeps slow checks off the UI thread, sizes the window to a sensible 16:9 fit on launch, and hooks into native Windows minimize, maximize, restore, and Snap Layouts.

On a local Windows release build, cold startup and catalogue loading take about `20 ms`, loading 11 ports takes around `32 ms`, decoding a wallpaper set takes roughly `19 ms`, and idle RAM sits around `95 MB`.

## Screenshots

### Ports
![OceanLauncher Ports Menu](docs/screenshots/ports.jpg)

### Sessions & Telemetry
![OceanLauncher Sessions Telemetry](docs/screenshots/sessions.jpg)

## Repo layout

| Path | What's in it |
|---|---|
| `crates/ocean-core` | Shared models, recipe/runner parsers, path checks, and settings |
| `crates/ocean-platform` | OS boundary (data folders, process stop/suspend/resume, controller detection, shortcuts, shell open) |
| `crates/ocean-services` | Catalogue sync, fit scoring, tuning presets, install/launch, save editor, console parser, sessions, saves, dep checks |
| `crates/oceanlauncher` | GPUI `0.3.0` desktop UI, embedded SVG icons, wallpaper caching |
| `Data/` | Port recipes (`Recipes/`), runner definitions (`runners.json`), fallback snapshots, local wallpaper folder |
| `scripts/` | Helper scripts for fetching wallpapers and compiling D3D11 shaders |

## Building from source

You'll need **Rust `1.100.1`** (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)) and **Python 3** with Pillow (`pip install pillow`) if you want the wallpapers. On Windows, MSVC with the Windows SDK is the easiest path; MinGW-w64 GNU works too with the shader step below. On Linux, install the system libraries GPUI expects (`wayland`/`x11`/`fontconfig`).

### 1. Wallpapers (automatic)

OceanLauncher automatically downloads all 6 official HD artworks and generates the frosted Vice-plum and blurred-black Play overlays in pure Rust on first launch (no Python needed). You can also re-download them anytime in `SETTINGS -> LAUNCHER -> Wallpaper`.

If you want to pre-populate `Data/wallpapers/` from source for offline packaging, the optional helper script is still included:

```sh
python scripts/fetch-wallpapers.py
```

### 2. GPUI shaders (Windows MinGW-w64 only)

If you're building on Windows without `fxc.exe` from the Windows SDK, compile the D3D11 shaders via `System32\d3dcompiler_47.dll`:

```sh
cargo fetch
python scripts/compile-gpui-shaders.py
copy .cargo\config.example.toml .cargo\config.toml
```

### 3. Test and build

```sh
cargo test --workspace
cargo build --release -p oceanlauncher
```

Run `target/release/oceanlauncher.exe` directly or use [`OceanLauncher.cmd`](OceanLauncher.cmd).

### CLI flags

| Flag | What it does |
|---|---|
| `--version` | Prints the version |
| `--help`, `-h` | Prints usage info |
| `--diag` | Prints load timings, asset root, installed ports, session count, and wallpaper check |
| `--selftest` | Runs backend integrity checks and writes `selftest.log` |

## Where data lives

- **Windows:** `%LOCALAPPDATA%\OceanLauncher`
- **Linux:** `$XDG_DATA_HOME/OceanLauncher` (usually `~/.local/share/OceanLauncher`)

Put an empty `portable.txt` next to the binary to store everything in `./data/` instead.

## Support

If OceanLauncher saves you time, you can support it on [Buy Me a Coffee](https://buymeacoffee.com/gaveshsaparamadu).

## Contributing

See [`CONTRIBUTING.md`](CONTRIBUTING.md) for crate boundaries, the `unsafe_code = "deny"` rule, and local checks.

## License

[Apache License 2.0](LICENSE). OceanLauncher is an independent open-source frontend and doesn't ship game files, executables, proprietary SDKs, or copyrighted artwork. Trademarks and game titles belong to their respective owners.
