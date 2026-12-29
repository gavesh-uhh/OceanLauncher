# OceanLauncher

A fast, clean-room desktop launcher for **GTA VI PC compatibility layers**, written in **Rust** and [**GPUI 0.3.0**](https://gpui.rs/).

Most launchers get cluttered fast. OceanLauncher goes the other way: sharp `0px` edges, a full-bleed wallpaper with a single `PLAY` button up front, frosted plum-tinted menus behind the tabs, and keyboard support everywhere.

## What it does

- **Play screen:** Opens straight onto a random HD wallpaper with a blurred black fade behind the `PLAY` button and bottom key hints. Hit `W` whenever you want to swap artwork.
- **Ports:** Browse available compatibility ports with rig-fit scoring (based on your GPU, VRAM, and RAM), filter/sort/search, and install, launch, prepare shaders, repair links, uninstall, or open the folder in one click.
- **Options:** Per-port environment flag editor with `Off/On` toggles, `< >` value steppers, and text fields. Changes save directly to disk.
- **Live console:** Streams stdout/stderr while a port runs, next to live FPS, average FPS, 1% low, CPU, RAM, and VRAM numbers and graphs.
- **Sessions:** Keeps past play sessions with frame rate and system-load graphs plus frame-time band bars.
- **Saves:** Create named backups, toggle automatic backups before launch or after exit, restore/delete snapshots, or export everything to a ZIP.
- **Settings:** Set your game folder, cycle wallpapers, toggle the console/reports/auto-backups/reduced motion, and check local tools (Git, Rust, Visual C++ runtime, DXC).
- **Controls:** Everything works with a mouse or keyboard (`Q`/`E` to switch tabs, `1`-`5` to jump straight to one, arrow keys to move and step values, `Enter` to activate, `W` for wallpaper, `O` for options, `C` for console, `R` to refresh, `Esc` to go back).
- **Portable mode:** Drop an empty `portable.txt` next to the executable and all settings, caches, saves, and sessions stay inside `./data/`.

It also caches decoded wallpapers in memory (`1080p` sharp, `540p` blurred), keeps slow checks off the UI thread, sizes the window to a sensible 16:9 fit on launch, and hooks into native Windows minimize, maximize, restore, and Snap Layouts.

On a local Windows release build, cold startup and catalogue loading take about `20 ms`, loading 11 ports takes around `32 ms`, decoding a wallpaper set takes roughly `19 ms`, and idle RAM sits around `95 MB`.

## Repo layout

| Path | What's in it |
|---|---|
| `crates/ocean-core` | Shared models, recipe/runner parsers, path checks, and settings |
| `crates/ocean-platform` | OS boundary (data folders, process stop/suspend/resume, shortcuts, shell open) |
| `crates/ocean-services` | Catalogue sync, fit scoring, install/launch, console parser, sessions, saves, dep checks |
| `crates/oceanlauncher` | GPUI `0.3.0` desktop UI, embedded SVG icons, wallpaper caching |
| `Data/` | Port recipes (`Recipes/`), runner definitions (`runners.json`), fallback snapshots, local wallpaper folder |
| `scripts/` | Helper scripts for fetching wallpapers and compiling D3D11 shaders |
| `remotion/` | Standalone 20-second `1080p60` showcase video project |

## Building from source

You'll need **Rust `1.100.1`** (pinned in [`rust-toolchain.toml`](rust-toolchain.toml)) and **Python 3** with Pillow (`pip install pillow`) if you want the wallpapers. On Windows, MSVC with the Windows SDK is the easiest path; MinGW-w64 GNU works too with the shader step below. On Linux, install the system libraries GPUI expects (`wayland`/`x11`/`fontconfig`).

### 1. Wallpapers (optional)

Wallpapers aren't committed to git. To grab them and build the blurred backdrops locally:

```sh
python scripts/fetch-wallpapers.py
```

If you skip this, the app still runs fine on its solid plum background.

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

## Showcase video (`remotion/`)

There's a small Remotion project in [`remotion/`](remotion/) that builds a 20-second `1920x1080` `60fps` promo matching the launcher's look and feel:

```sh
cd remotion
npm install
npm run setup     # copies Data/wallpapers/* and generates public/audio/ocean_theme.wav
npm run dev       # opens Remotion Studio
npm run render    # renders out/oceanlauncher-showcase.mp4
```

To use an existing Chrome install instead of letting Remotion download one, pass `--browser-executable="/path/to/chrome"`.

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
