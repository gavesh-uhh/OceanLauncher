#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::fs::OpenOptions;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::Instant;

const HELP: &str = "\
OceanLauncher - Leonida Edition

  --version       Print the version
  --help          Show this text
  --selftest      Run the backend self-test
  --diag          Print startup, catalogue, and wallpaper diagnostics
  --setup         Open the first-run folder setup wizard
  --launch <id>   Launch a port directly in the background (no window)";

fn run_headless_launch(port_id: &str) -> ExitCode {
    let port_id = port_id.trim();
    if port_id.is_empty() {
        return ExitCode::from(2);
    }
    let local_root = ocean_platform::app_local_root();
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| local_root.clone());
    let snapshot = ocean_services::startup::load_startup(&local_root, &exe_dir);
    let (tx, rx) = mpsc::channel();
    // Drain background reporter events silently; install::launch writes full logs to launch.log.
    let _drainer = std::thread::spawn(move || {
        while rx.recv().is_ok() {}
    });
    let reporter = ocean_services::progress::Reporter::new(
        tx,
        format!("shortcut-{port_id}"),
        Some(port_id.to_owned()),
    );
    match ocean_services::install::launch(
        &snapshot.local_root,
        &snapshot.settings,
        &snapshot.catalog,
        port_id,
        &reporter,
    ) {
        Ok(_) => ExitCode::SUCCESS,
        Err(err) => {
            let log_path = local_root.join("shortcut-launch.log");
            let _ = std::fs::create_dir_all(&local_root);
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
                let _ = writeln!(
                    file,
                    "[{}] {port_id}: {err}",
                    ocean_services::store::now_iso()
                );
            }
            ExitCode::from(1)
        }
    }
}

fn run_diag() -> ExitCode {
    let t0 = Instant::now();
    let local_root = ocean_platform::app_local_root();
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(PathBuf::from))
        .unwrap_or_else(|| local_root.clone());

    let t_startup = Instant::now();
    let snapshot = ocean_services::startup::load_startup(&local_root, &exe_dir);
    let startup_ms = t_startup.elapsed().as_secs_f64() * 1000.0;

    let t_ports = Instant::now();
    let ports = ocean_services::ports::PortsSnapshot::load(
        &snapshot.local_root,
        &snapshot.settings,
        &snapshot.catalog,
        snapshot.assets.as_ref(),
    );
    let ports_ms = t_ports.elapsed().as_secs_f64() * 1000.0;

    let t_sess = Instant::now();
    let sessions = ocean_services::sessions::SessionsSnapshot::load(&snapshot.local_root);
    let sess_ms = t_sess.elapsed().as_secs_f64() * 1000.0;

    let assets_base = snapshot
        .assets
        .as_ref()
        .map(|l| l.root().to_path_buf())
        .unwrap_or(exe_dir);
    let wallpapers = oceanlauncher_app::ui::assets::discover_wallpapers_with_fallback(
        &assets_base,
        &local_root,
    );

    let t_wall = Instant::now();
    let wall_dims = wallpapers.first().and_then(|w| {
        let s = oceanlauncher_app::ui::assets::decode_render_image(&w.sharp)?;
        let b = oceanlauncher_app::ui::assets::decode_render_image(&w.menu_blur)?;
        let p = w
            .play_blur
            .as_deref()
            .and_then(oceanlauncher_app::ui::assets::decode_render_image)
            .map(|img| img.size(0));
        Some((s.size(0), b.size(0), p))
    });
    let wall_ms = t_wall.elapsed().as_secs_f64() * 1000.0;

    let installed: Vec<&str> = ports
        .rows
        .iter()
        .filter(|r| r.installed)
        .map(|r| r.id.as_str())
        .collect();
    let vodka_installed = ports
        .rows
        .iter()
        .any(|r| r.id.eq_ignore_ascii_case("vodka") && r.installed);

    println!("local_root: {}", local_root.display());
    println!("asset_root: {}", assets_base.display());
    println!("startup:    {startup_ms:.1} ms");
    println!(
        "ports:      {} total ({} installed: {:?}, vodka_installed={vodka_installed}) in {ports_ms:.1} ms",
        ports.rows.len(),
        installed.len(),
        installed
    );
    println!("sessions:   {} total in {sess_ms:.1} ms", sessions.reports.len());
    println!("wallpapers: {} sets", wallpapers.len());
    println!("controller: {:?}", ocean_platform::detected_controller());
    if let Some((s, b, p)) = wall_dims {
        println!("wall_dec:   sharp={s:?} menu_blur={b:?} play_blur={p:?} in {wall_ms:.1} ms");
    } else {
        println!("wall_dec:   FAILED in {wall_ms:.1} ms");
    }
    println!("total:      {:.1} ms", t0.elapsed().as_secs_f64() * 1000.0);

    if ports.rows.is_empty() || wallpapers.is_empty() || wall_dims.is_none() {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}

fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        let local_root = ocean_platform::app_local_root();
        let _ = std::fs::create_dir_all(&local_root);
        let log_path = local_root.join("crash.log");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_owned());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_owned()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_owned()
        };
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&log_path) {
            let _ = writeln!(
                file,
                "[{}] PANIC at {location}: {payload}",
                ocean_services::store::now_iso()
            );
        }
    }));
}

fn main() -> ExitCode {
    install_panic_hook();
    if let Some(flag) = env::args().nth(1) {
        // Silent background launch for Desktop shortcuts: NEVER attach a console or open the UI.
        if flag.eq_ignore_ascii_case("--launch") {
            let Some(port_id) = env::args().nth(2) else {
                return ExitCode::from(2);
            };
            return run_headless_launch(&port_id);
        }

        if flag.eq_ignore_ascii_case("--setup") {
            oceanlauncher_app::ui::run_with_options(true);
            return ExitCode::SUCCESS;
        }

        ocean_platform::attach_parent_console();
        match flag.to_ascii_lowercase().as_str() {
            "--version" => {
                println!("OceanLauncher {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--help" | "-h" => {
                println!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "--selftest" => {
                let log_path = ocean_platform::app_local_root().join("selftest.log");
                let failures = ocean_services::selftest::run(&log_path).clamp(0, 255);
                return ExitCode::from(failures as u8);
            }
            "--diag" => {
                return run_diag();
            }
            _ => {
                eprintln!("Unknown argument: {flag}. Try --help.");
                return ExitCode::from(2);
            }
        }
    }
    oceanlauncher_app::ui::run();
    ExitCode::SUCCESS
}
