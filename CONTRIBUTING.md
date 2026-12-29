# Contributing to OceanLauncher

Thanks for contributing! OceanLauncher is a clean-room native Rust + GPUI desktop launcher focused on speed, simplicity, and authentic UI craft.

## Workspace Boundaries

Keep dependencies strictly directional:

- `crates/ocean-core` — pure, platform-neutral models, recipe/runner parsers, path validation, and settings. No I/O side effects, no UI.
- `crates/ocean-platform` — OS boundary (Windows/Linux data paths, process control, shortcuts, shell open).
- `crates/ocean-services` — runtime services (catalogue loading/sync, rig-fit scoring, install/launch, console telemetry, session reports, save backups, dependency checks). No UI types.
- `crates/oceanlauncher` — native GPUI `0.3.0` frontend only.

## Code Guidelines

- **Safe Rust by default:** The workspace sets `unsafe_code = "deny"`. Do not add `unsafe` outside strictly scoped OS boundaries in `ocean-platform`.
- **Non-blocking UI:** Never perform subprocess calls, network requests, or heavy disk/image decoding directly on the GPUI render thread. Use GPUI's background executor or worker threads.
- **Zero-clutter UI:** Stick to sharp `0px` geometry across tabs, buttons, rows, and overlays (only the `Off/On` pill toggle is rounded).
- **No copyrighted assets:** Do not commit game files, binaries, rendered videos, or fetched wallpapers.

## Local Setup & Checks

1. Fetch wallpapers locally (optional — the launcher falls back cleanly to solid Vice-plum):
   ```sh
   python scripts/fetch-wallpapers.py
   ```
2. On Windows without the Windows SDK (`fxc.exe`), compile GPUI shaders once and enable the Cargo env override:
   ```sh
   python scripts/compile-gpui-shaders.py
   copy .cargo\config.example.toml .cargo\config.toml
   ```
3. Run tests and verify diagnostics:
   ```sh
   cargo test --workspace
   cargo build --release -p oceanlauncher
   ./target/release/oceanlauncher --selftest
   ```
4. If editing `remotion/`:
   ```sh
   cd remotion
   npm install
   npm run setup
   npx tsc --noEmit
   ```

## Pull Requests

- Keep changes focused and well-scoped.
- Include test coverage for changes to `ocean-core`, `ocean-platform`, or `ocean-services`.
- Ensure `cargo test --workspace` passes with zero new warnings.
