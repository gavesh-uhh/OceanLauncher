pub mod actions;
pub mod app;
pub mod assets;
pub mod console;
pub mod options;
pub mod pages;
pub mod setup;
pub mod state;
pub mod theme;
pub mod widgets;

use std::env;
use std::path::PathBuf;

use gpui::{App, AppContext, Bounds, QuitMode, TaskExt, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use ocean_services::startup::load_startup;

pub fn run() {
    run_with_options(false);
}

pub fn run_with_options(force_setup: bool) {
    let local_root = ocean_platform::app_local_root();
    let exe_dir = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .unwrap_or_else(|| local_root.clone());
    let snapshot = load_startup(&local_root, &exe_dir);
    let reduce_motion = snapshot.settings.reduce_motion();
    let assets_base = snapshot
        .assets
        .as_ref()
        .map(|layout| layout.root().to_path_buf())
        .unwrap_or(exe_dir);

    gpui_platform::application()
        .with_assets(assets::OceanAssets::new(assets_base))
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            theme::init_fonts(&cx.text_system().all_font_names());
            cx.set_reduce_motion(reduce_motion);
            let (win_w, win_h) = cx
                .primary_display()
                .map(|display| {
                    let s = display.bounds().size;
                    let disp_w = f32::from(s.width);
                    let disp_h = f32::from(s.height);
                    let mut w = (disp_w * 0.80).clamp(1120.0, 1440.0);
                    let mut h = (w * 9.0 / 16.0).round();
                    let max_h = (disp_h * 0.84).max(580.0);
                    if h > max_h {
                        h = max_h;
                        w = (h * 16.0 / 9.0).round().min(disp_w * 0.92);
                    }
                    (w.round(), h.round())
                })
                .unwrap_or((1280.0, 720.0));
            let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(960.0), px(540.0))),
                    app_id: Some("oceanlauncher".to_owned()),
                    titlebar: Some(TitlebarOptions {
                        title: Some("OceanLauncher".into()),
                        appears_transparent: cfg!(target_os = "windows"),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |_, cx| cx.new(|cx| app::OceanApp::new_with_options(snapshot, force_setup, cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
