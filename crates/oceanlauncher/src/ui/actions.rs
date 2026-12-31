//! Background worker actions wired to ocean-services.

use std::thread;
use std::time::Duration;

use gpui::Context;
use serde_json::{Value, json};
use ocean_services::progress::{AppEvent, RefreshKind, Reporter};
use ocean_services::{
    catalogue_sync, deps, gallery, ini_editor, install, log_analyzer, option_menu, ports, presets,
    runtimes, save_editor, saves_ops, sessions, shortcuts, store, updates, wallpapers,
};

const SHORTCUT_ICON_ICO: &[u8] = include_bytes!("../../assets/icons/gtavi-shortcut.ico");

use super::app::OceanApp;
use super::options::OptionsState;
use super::setup::SetupStep;
use super::state::{Tab, Toast};

fn default_pictures_dir() -> std::path::PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(std::path::PathBuf::from);
    if let Some(h) = home {
        let pics = h.join("Pictures");
        if pics.is_dir() {
            return pics;
        }
        if h.is_dir() {
            return h;
        }
    }
    std::path::PathBuf::new()
}

fn decode_gallery_preview(photo: &gallery::GalleryPhoto) -> Option<std::sync::Arc<gpui::RenderImage>> {
    let bytes = gallery::extract_image_bytes(photo).ok()?;
    let mut img = image::load_from_memory(&bytes).ok()?;
    if img.width() > 960 {
        let new_h = ((u64::from(img.height()) * 960) / u64::from(img.width().max(1))).max(1) as u32;
        img = img.resize_exact(960, new_h, image::imageops::FilterType::Triangle);
    }
    let mut buf = img.to_rgba8();
    for px in buf.as_mut().chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(std::sync::Arc::new(gpui::RenderImage::new([
        image::Frame::new(buf),
    ])))
}

impl OceanApp {
    pub fn show_toast(&mut self, text: impl Into<String>, ok: bool, cx: &mut Context<Self>) {
        self.toast_seq += 1;
        let seq = self.toast_seq;
        self.toast = Some(Toast {
            text: text.into(),
            ok,
            seq,
        });
        cx.notify();
    }

    pub fn push_log(&mut self, line: impl Into<String>) {
        self.log_lines.push(line.into());
        if self.log_lines.len() > 400 {
            let drain = self.log_lines.len() - 400;
            self.log_lines.drain(0..drain);
        }
    }

    pub fn reload_state(&mut self, kind: RefreshKind) {
        let root = &self.snapshot.local_root;
        let assets = self.snapshot.assets.as_ref();
        match kind {
            RefreshKind::None => {}
            RefreshKind::Settings => {
                self.snapshot.settings = store::load_settings(root);
            }
            RefreshKind::Ports => {
                self.ports = ports::PortsSnapshot::load(
                    root,
                    &self.snapshot.settings,
                    &self.snapshot.catalog,
                    assets,
                );
                self.refresh_runtimes();
            }
            RefreshKind::Sessions => {
                self.sessions = sessions::SessionsSnapshot::load(root);
            }
            RefreshKind::Saves => {
                self.reload_saves();
            }
            RefreshKind::All => {
                self.snapshot.settings = store::load_settings(root);
                self.ports = ports::PortsSnapshot::load(
                    root,
                    &self.snapshot.settings,
                    &self.snapshot.catalog,
                    assets,
                );
                self.sessions = sessions::SessionsSnapshot::load(root);
                self.reload_saves();
                self.refresh_runtimes();
            }
        }
    }

    pub fn reload_saves(&mut self) {
        let port_id = self
            .saves_port
            .clone()
            .or_else(|| self.selected_port.clone())
            .or_else(|| self.ports.rows.iter().find(|r| r.installed).map(|r| r.id.clone()));
        if let Some(pid) = port_id {
            self.saves_port = Some(pid.clone());
            self.save_view = Some(ocean_services::save_manager::SaveManagerView::load(
                &self.snapshot.local_root,
                &self.snapshot.settings,
                &pid,
                &self.snapshot.catalog,
                self.snapshot.assets.as_ref(),
            ));
        } else {
            self.save_view = None;
        }
    }

    pub fn reload_saves_async(&mut self, cx: &mut Context<Self>) {
        let port_id = self
            .saves_port
            .clone()
            .or_else(|| self.selected_port.clone())
            .or_else(|| self.ports.rows.iter().find(|r| r.installed).map(|r| r.id.clone()));
        let Some(pid) = port_id else {
            self.save_view = None;
            cx.notify();
            return;
        };
        self.saves_port = Some(pid.clone());
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let assets = self.snapshot.assets.clone();
        cx.spawn(async move |this, cx| {
            let view = cx
                .background_executor()
                .spawn(async move {
                    ocean_services::save_manager::SaveManagerView::load(
                        &local_root,
                        &settings,
                        &pid,
                        &catalog,
                        assets.as_ref(),
                    )
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.save_view = Some(view);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn start_event_pump(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut tick: u64 = 0;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
                tick += 1;
                let keep_going = this
                    .update(cx, |app, cx| {
                        let mut changed = false;
                        while let Ok(ev) = app.rx.try_recv() {
                            changed = true;
                            match ev {
                                AppEvent::Progress {
                                    task,
                                    port,
                                    percent,
                                    detail,
                                } => {
                                    app.active_task = Some((task, detail.clone(), percent));
                                    if let Some(p) = port {
                                        app.port_progress.insert(p, percent.unwrap_or(-1.0));
                                    }
                                }
                                AppEvent::Log { line, .. } => {
                                    app.push_log(line);
                                }
                                AppEvent::Done {
                                    port,
                                    ok,
                                    message,
                                    refresh,
                                    ..
                                } => {
                                    app.active_task = None;
                                    if let Some(p) = port {
                                        app.port_progress.remove(&p);
                                    }
                                    app.reload_state(refresh);
                                    app.show_toast(message, ok, cx);
                                }
                                AppEvent::LaunchFailed {
                                    port,
                                    exit_code,
                                    elapsed_secs,
                                    output,
                                } => {
                                    app.last_exit_code = Some(exit_code as i64);
                                    app.push_log(format!(
                                        "{port} exited with code {exit_code} after {elapsed_secs}s"
                                    ));
                                    if !output.trim().is_empty() {
                                        app.push_log(output.clone());
                                    }
                                    let mut lines: Vec<String> = ocean_services::console::snapshot()
                                        .map(|s| s.lines)
                                        .unwrap_or_default();
                                    for l in output.lines() {
                                        lines.push(l.to_owned());
                                    }
                                    if lines.len() < 5
                                        && let Some(log_path) = log_analyzer::find_latest_launch_log(
                                            &app.snapshot.local_root,
                                            &app.snapshot.settings,
                                            &port,
                                        )
                                    {
                                        lines.extend(log_analyzer::read_log_tail(&log_path, 400));
                                    }
                                    app.log_analysis =
                                        Some(log_analyzer::analyze_log(&lines, Some(exit_code as i64)));
                                    app.show_toast(
                                        format!("{port} exited (code {exit_code})"),
                                        false,
                                        cx,
                                    );
                                    app.console_open = true;
                                }
                            }
                        }
                        if tick % 10 == 0 {
                            let prev_count = app.running_ports.len();
                            app.running_ports.clear();
                            for row in &app.ports.rows {
                                if row.installed && install::is_running(&row.id) {
                                    app.running_ports.insert(row.id.clone());
                                }
                            }
                            let pad = ocean_platform::detected_controller();
                            if pad != app.controller {
                                app.controller = pad;
                                changed = true;
                            }
                            if prev_count != app.running_ports.len() || app.console_open {
                                changed = true;
                            }
                        }
                        if changed {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn launch_port(&mut self, port_id: String, cx: &mut Context<Self>) {
        if self.running_ports.contains(&port_id) {
            self.console_open = true;
            cx.notify();
            return;
        }
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let tx = self.tx.clone();
        let pid = port_id.clone();

        self.selected_port = Some(port_id.clone());
        self.save_setting_silent("selectedPort", json!(port_id));
        if settings.boolean("showConsole", true) {
            self.console_open = true;
        }
        self.show_toast(format!("Launching {pid}..."), true, cx);

        thread::spawn(move || {
            let rep = Reporter::new(tx, format!("launch-{pid}"), Some(pid.clone()));
            let res = install::launch(&local_root, &settings, &catalog, &pid, &rep);
            rep.done(res, RefreshKind::Sessions);
        });
    }

    pub fn stop_port(&mut self, port_id: String, cx: &mut Context<Self>) {
        let tx = self.tx.clone();
        self.show_toast(format!("Stopping {port_id}..."), true, cx);
        thread::spawn(move || {
            let rep = Reporter::new(tx, format!("stop-{port_id}"), Some(port_id.clone()));
            let res = install::stop(&port_id);
            rep.done(res, RefreshKind::Ports);
        });
    }

    pub fn install_port(&mut self, port_id: String, cx: &mut Context<Self>) {
        let Some(recipe) = store::recipe_for_id(&self.snapshot.catalog, &port_id) else {
            self.show_toast(format!("No recipe found for {port_id}"), false, cx);
            return;
        };
        let local_root = self.snapshot.local_root.clone();
        let assets = self.snapshot.assets.clone();
        let settings = self.snapshot.settings.clone();
        let tx = self.tx.clone();
        self.port_progress.insert(port_id.clone(), -1.0);
        self.show_toast(format!("Installing {port_id}..."), true, cx);
        thread::spawn(move || {
            let rep = Reporter::new(tx, format!("install-{port_id}"), Some(port_id.clone()));
            let res = install::install(&local_root, assets.as_ref(), &settings, &port_id, &recipe, &rep);
            rep.done(res, RefreshKind::All);
        });
    }

    pub fn uninstall_port(&mut self, port_id: String, _cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let rep = Reporter::new(tx, format!("uninstall-{port_id}"), Some(port_id.clone()));
            let res = install::uninstall(&local_root, &settings, &port_id);
            rep.done(res, RefreshKind::All);
        });
    }

    pub fn prepare_shaders(&mut self, port_id: String, cx: &mut Context<Self>) {
        let Some(recipe) = store::recipe_for_id(&self.snapshot.catalog, &port_id) else {
            self.show_toast(format!("No recipe found for {port_id}"), false, cx);
            return;
        };
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let tx = self.tx.clone();
        self.show_toast(format!("Preparing shaders for {port_id}..."), true, cx);
        thread::spawn(move || {
            let rep = Reporter::new(tx, format!("shaders-{port_id}"), Some(port_id.clone()));
            let res = install::prepare_shaders(&local_root, &settings, &port_id, &recipe, &rep);
            rep.done(res, RefreshKind::Ports);
        });
    }

    pub fn repair_links(&mut self, port_id: String, cx: &mut Context<Self>) {
        let Some(recipe) = store::recipe_for_id(&self.snapshot.catalog, &port_id) else {
            self.show_toast(format!("No recipe found for {port_id}"), false, cx);
            return;
        };
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let rep = Reporter::new(tx, format!("repair-{port_id}"), Some(port_id.clone()));
            let res = install::repair_links(&local_root, &settings, &port_id, &recipe, &rep);
            rep.done(res, RefreshKind::Ports);
        });
    }

    pub fn open_donate(&mut self, cx: &mut Context<Self>) {
        match ocean_platform::open_url("https://buymeacoffee.com/gaveshsaparamadu") {
            Ok(()) => self.show_toast("Opening buymeacoffee.com/gaveshsaparamadu...", true, cx),
            Err(err) => self.show_toast(err, false, cx),
        }
    }

    pub fn open_github(&mut self, cx: &mut Context<Self>) {
        match ocean_platform::open_url("https://github.com/gavesh-uhh/OceanLauncher") {
            Ok(()) => self.show_toast("Opening github.com/gavesh-uhh/OceanLauncher...", true, cx),
            Err(err) => self.show_toast(err, false, cx),
        }
    }

    pub fn open_port_folder(&mut self, port_id: &str, cx: &mut Context<Self>) {
        match install::open_port_folder(&self.snapshot.local_root, &self.snapshot.settings, port_id) {
            Ok(msg) => self.show_toast(msg, true, cx),
            Err(err) => self.show_toast(err, false, cx),
        }
    }

    pub fn create_port_shortcut(
        &mut self,
        port_id: String,
        port_name: String,
        cx: &mut Context<Self>,
    ) {
        let exe = match std::env::current_exe() {
            Ok(p) => p,
            Err(err) => {
                self.show_toast(format!("Could not locate OceanLauncher binary: {err}"), false, cx);
                return;
            }
        };
        match shortcuts::create_port_shortcut(
            &self.snapshot.local_root,
            &exe,
            &port_id,
            &port_name,
            SHORTCUT_ICON_ICO,
        ) {
            Ok(link_path) => {
                let label = link_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Play GTA VI");
                self.show_toast(format!("Created Desktop shortcut: {label}"), true, cx);
            }
            Err(err) => self.show_toast(format!("Shortcut failed: {err}"), false, cx),
        }
    }

    pub fn refresh_catalogue(&mut self, cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let assets = self.snapshot.assets.clone();
        let tx = self.tx.clone();
        self.show_toast("Refreshing catalogue...", true, cx);
        thread::spawn(move || {
            let rep = Reporter::new(tx, "refresh-ports", None);
            let res = catalogue_sync::refresh_ports(&local_root, &settings, assets.as_ref(), &rep);
            rep.done(res, RefreshKind::Ports);
        });
    }

    pub fn open_options_drawer(&mut self, port_id: &str, cx: &mut Context<Self>) {
        let name = self
            .ports
            .rows
            .iter()
            .find(|r| r.id.eq_ignore_ascii_case(port_id))
            .map(|r| r.name.clone())
            .unwrap_or_else(|| port_id.to_owned());
        let recipe = store::recipe_for_id(&self.snapshot.catalog, port_id);
        let flags = store::effective_flags(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            port_id,
            recipe.as_ref(),
        );
        let options = store::load_options(&self.snapshot.local_root, &self.snapshot.settings, port_id);
        self.options_state = Some(OptionsState {
            port_id: port_id.to_owned(),
            port_name: name,
            flags,
            options,
            dirty: false,
        });
        cx.notify();
    }

    pub fn toggle_option_flag(&mut self, key: &str, cx: &mut Context<Self>) {
        if let Some(state) = &mut self.options_state {
            let flag = state.flags.iter().find(|f| f.key == key);
            let cur = flag
                .map(|f| option_menu::resolve_state(f, &state.options).0)
                .unwrap_or(false);
            state
                .options
                .insert(key.to_owned(), Value::String(if cur { "0" } else { "1" }.to_owned()));
            state.dirty = true;
            cx.notify();
        }
    }

    pub fn set_option_choice(&mut self, key: &str, val: &str, cx: &mut Context<Self>) {
        if let Some(state) = &mut self.options_state {
            state
                .options
                .insert(key.to_owned(), Value::String("1".to_owned()));
            state
                .options
                .insert(format!("{key}:value"), Value::String(val.to_owned()));
            state.dirty = true;
            cx.notify();
        }
    }

    pub fn save_options_drawer(&mut self, cx: &mut Context<Self>) {
        let Some(state) = self.options_state.take() else {
            return;
        };
        match store::save_options(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            &state.port_id,
            &state.options,
        ) {
            Ok(()) => {
                store::sync_port_flags_json(
                    &self.snapshot.local_root,
                    &self.snapshot.settings,
                    &state.port_id,
                    &state.options,
                );
                self.show_toast(format!("Saved options for {}", state.port_name), true, cx);
            }
            Err(e) => self.show_toast(format!("Save failed: {e}"), false, cx),
        }
    }

    pub fn capture_save(&mut self, port_id: String, name: String, cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let tx = self.tx.clone();
        let slot_name = if name.trim().is_empty() {
            format!("Backup {}", store::now_iso().chars().take(16).collect::<String>())
        } else {
            name.trim().to_owned()
        };
        self.save_name_input.clear();
        self.search_focus = None;
        self.show_toast(format!("Backing up {port_id} saves..."), true, cx);
        thread::spawn(move || {
            let rep = Reporter::new(tx, "save-capture", Some(port_id.clone()));
            let res = saves_ops::capture(&local_root, &settings, &catalog, &port_id, &slot_name, "", &rep);
            rep.done(res, RefreshKind::Saves);
        });
    }

    pub fn apply_save_slot(&mut self, port_id: String, slot: String, _cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let rep = Reporter::new(tx, "save-restore", Some(port_id.clone()));
            let res = saves_ops::apply_slot(&local_root, &settings, &catalog, &port_id, &slot, &rep);
            rep.done(res, RefreshKind::Saves);
        });
    }

    pub fn delete_save_slot(&mut self, port_id: String, slot: String, cx: &mut Context<Self>) {
        match saves_ops::delete_slot(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            &self.snapshot.catalog,
            &port_id,
            &slot,
        ) {
            Ok(msg) => {
                self.reload_saves();
                self.show_toast(msg, true, cx);
            }
            Err(e) => self.show_toast(e, false, cx),
        }
    }

    pub fn apply_save_auto(&mut self, port_id: String, archive: String, _cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let rep = Reporter::new(tx, "save-restore-auto", Some(port_id.clone()));
            let res = saves_ops::apply_auto(&local_root, &settings, &catalog, &port_id, &archive, &rep);
            rep.done(res, RefreshKind::Saves);
        });
    }

    pub fn delete_save_auto(&mut self, port_id: String, archive: String, cx: &mut Context<Self>) {
        match saves_ops::delete_auto(&self.snapshot.local_root, &self.snapshot.settings, &port_id, &archive) {
            Ok(msg) => {
                self.reload_saves();
                self.show_toast(msg, true, cx);
            }
            Err(e) => self.show_toast(e, false, cx),
        }
    }

    pub fn export_saves_zip(&mut self, port_id: String, _cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let tx = self.tx.clone();
        thread::spawn(move || {
            let rep = Reporter::new(tx, "save-export", Some(port_id.clone()));
            let res = saves_ops::export_saves_zip(&local_root, &settings, &catalog, &port_id);
            rep.done(res, RefreshKind::None);
        });
    }

    pub fn pick_game_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Game Folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let folder = match rx.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Folder picker failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let Some(folder) = folder else {
                return;
            };
            let path_str = folder.to_string_lossy().into_owned();
            let _ = this.update(cx, |app, cx| {
                app.save_setting("gameFolder", json!(path_str), cx);
                app.reload_state(RefreshKind::Ports);
            });
        })
        .detach();
    }

    pub fn pick_ports_folder(&mut self, cx: &mut Context<Self>) {
        let game_folder = self.snapshot.settings.game_folder().map(std::path::PathBuf::from);
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Ports Folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let folder = match rx.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Folder picker failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let Some(folder) = folder else {
                return;
            };
            let check = ports::validate_ports_workspace(&folder, game_folder.as_deref());
            let path_str = folder.to_string_lossy().into_owned();
            let _ = this.update(cx, |app, cx| match check {
                Ok(()) => {
                    app.save_setting("workspaceRoot", json!(path_str), cx);
                    app.reload_state(RefreshKind::All);
                    app.show_toast(format!("Ports folder set to {path_str}"), true, cx);
                }
                Err(err) => {
                    app.show_toast(err, false, cx);
                }
            });
        })
        .detach();
    }

    pub fn reset_ports_folder_default(&mut self, cx: &mut Context<Self>) {
        self.save_setting("workspaceRoot", Value::Null, cx);
        self.reload_state(RefreshKind::All);
        self.show_toast("Reset ports folder to default", true, cx);
    }

    pub fn open_ports_workspace_folder(&mut self, cx: &mut Context<Self>) {
        let folder = ports::workspace_path(&self.snapshot.local_root, &self.snapshot.settings);
        let _ = std::fs::create_dir_all(&folder);
        if let Err(err) = ocean_platform::open_path(&folder) {
            self.show_toast(err, false, cx);
        }
    }

    // -----------------------------------------------------------------------
    // First-Run Setup wizard actions
    // -----------------------------------------------------------------------

    pub fn open_setup_wizard(&mut self, cx: &mut Context<Self>) {
        self.setup_draft = super::app::SetupDraft::from_settings(&self.snapshot.settings);
        self.show_setup = true;
        self.options_state = None;
        self.console_open = false;
        cx.notify();
    }

    pub fn set_setup_step(&mut self, step: SetupStep, cx: &mut Context<Self>) {
        if step == SetupStep::Done && !self.setup_draft.saved {
            self.commit_setup_and_advance(cx);
            return;
        }
        self.setup_draft.step = step;
        cx.notify();
    }

    pub fn step_setup(&mut self, delta: isize, cx: &mut Context<Self>) {
        let cur = self.setup_draft.step;
        if delta > 0 && cur == SetupStep::Verify && !self.setup_draft.saved {
            self.commit_setup_and_advance(cx);
            return;
        }
        let target = if delta < 0 { cur.prev() } else { cur.next() };
        if target != cur {
            self.setup_draft.step = target;
            cx.notify();
        }
    }

    pub fn clear_setup_game_folder(&mut self, cx: &mut Context<Self>) {
        self.setup_draft.game_folder.clear();
        self.setup_draft.saved = false;
        if !self.setup_draft.ports_folder.trim().is_empty() {
            let ws = std::path::Path::new(self.setup_draft.ports_folder.trim());
            self.setup_draft.error = ports::validate_ports_workspace(ws, None).err();
        } else {
            self.setup_draft.error = None;
        }
        cx.notify();
    }

    pub fn pick_setup_game_folder(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Game Folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let folder = match rx.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Folder picker failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let Some(folder) = folder else {
                return;
            };
            let path_str = folder.to_string_lossy().into_owned();
            let _ = this.update(cx, |app, cx| {
                app.setup_draft.game_folder = path_str;
                app.setup_draft.saved = false;
                if !app.setup_draft.ports_folder.trim().is_empty() {
                    let ws = std::path::Path::new(app.setup_draft.ports_folder.trim());
                    let g = std::path::Path::new(app.setup_draft.game_folder.trim());
                    app.setup_draft.error = ports::validate_ports_workspace(ws, Some(g)).err();
                } else {
                    app.setup_draft.error = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn pick_setup_ports_folder(&mut self, cx: &mut Context<Self>) {
        let game = (!self.setup_draft.game_folder.trim().is_empty())
            .then(|| std::path::PathBuf::from(self.setup_draft.game_folder.trim()));
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Ports Folder".into()),
        });
        cx.spawn(async move |this, cx| {
            let folder = match rx.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Folder picker failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let Some(folder) = folder else {
                return;
            };
            let check = ports::validate_ports_workspace(&folder, game.as_deref());
            let path_str = folder.to_string_lossy().into_owned();
            let _ = this.update(cx, |app, cx| match check {
                Ok(()) => {
                    app.setup_draft.ports_folder = path_str;
                    app.setup_draft.saved = false;
                    app.setup_draft.error = None;
                    cx.notify();
                }
                Err(err) => {
                    app.setup_draft.error = Some(err);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn reset_setup_ports_folder(&mut self, cx: &mut Context<Self>) {
        self.setup_draft.ports_folder.clear();
        self.setup_draft.saved = false;
        self.setup_draft.error = None;
        cx.notify();
    }

    pub fn commit_setup_and_advance(&mut self, cx: &mut Context<Self>) {
        let game_str = self.setup_draft.game_folder.trim().to_owned();
        let ports_str = self.setup_draft.ports_folder.trim().to_owned();
        let game_path = (!game_str.is_empty()).then(|| std::path::Path::new(game_str.as_str()));
        if !ports_str.is_empty()
            && let Err(err) =
                ports::validate_ports_workspace(std::path::Path::new(&ports_str), game_path)
        {
            self.setup_draft.error = Some(err);
            self.setup_draft.step = SetupStep::PortsFolder;
            cx.notify();
            return;
        }
        if !game_str.is_empty() {
            self.save_setting_silent("gameFolder", json!(game_str));
        } else {
            self.save_setting_silent("gameFolder", Value::Null);
        }
        if ports_str.is_empty() {
            self.save_setting_silent("workspaceRoot", Value::Null);
        } else {
            self.save_setting_silent("workspaceRoot", json!(ports_str));
        }
        self.save_setting_silent("initialSetupDone", json!(true));
        self.reload_state(RefreshKind::All);
        self.setup_draft.saved = true;
        self.setup_draft.error = None;
        self.setup_draft.step = SetupStep::Done;
        cx.notify();
    }

    pub fn enter_launcher_after_setup(&mut self, target_tab: Tab, cx: &mut Context<Self>) {
        self.show_setup = false;
        self.select_tab(target_tab, cx);
        self.show_toast("Setup complete", true, cx);
    }

    pub fn skip_setup(&mut self, cx: &mut Context<Self>) {
        self.save_setting_silent("initialSetupDone", json!(true));
        self.show_setup = false;
        cx.notify();
    }

    pub fn check_deps(&mut self, cx: &mut Context<Self>) {
        self.check_deps_async(true, cx);
    }

    pub fn check_deps_async(&mut self, notify_toast: bool, cx: &mut Context<Self>) {
        if self.deps_loading {
            return;
        }
        self.deps_loading = true;
        cx.spawn(async move |this, cx| {
            let items = cx
                .background_executor()
                .spawn(async move { deps::check() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.deps = items;
                app.deps_loading = false;
                if notify_toast {
                    app.show_toast("Dependency check complete", true, cx);
                } else {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn save_setting(&mut self, key: &str, val: Value, cx: &mut Context<Self>) {
        match store::set_setting(&self.snapshot.local_root, key, val) {
            Ok(updated) => {
                self.snapshot.settings = updated;
                cx.notify();
            }
            Err(e) => self.show_toast(format!("Failed saving {key}: {e}"), false, cx),
        }
    }

    pub fn save_setting_silent(&mut self, key: &str, val: Value) {
        if let Ok(updated) = store::set_setting(&self.snapshot.local_root, key, val) {
            self.snapshot.settings = updated;
        }
    }

    pub fn active_tuning_config(&self) -> presets::TuningConfig {
        if self.active_preset_id == "custom" {
            return self.custom_preset.clone();
        }
        presets::built_in_presets()
            .into_iter()
            .find(|p| p.id == self.active_preset_id)
            .map(|p| p.config)
            .unwrap_or_else(presets::TuningConfig::ps5_8gb_3x)
    }

    pub fn select_preset(&mut self, preset_id: &str, cx: &mut Context<Self>) {
        self.active_preset_id = preset_id.to_owned();
        self.save_setting_silent("activePreset", json!(preset_id));
        self.auto_apply_active_preset(false, cx);
        cx.notify();
    }

    pub fn mutate_custom_preset(
        &mut self,
        mutate: impl FnOnce(&mut presets::TuningConfig),
        cx: &mut Context<Self>,
    ) {
        if self.active_preset_id != "custom" {
            let mut next = self.active_tuning_config();
            next.is_stock_reset = false;
            self.custom_preset = next;
            self.active_preset_id = "custom".to_owned();
            self.save_setting_silent("activePreset", json!("custom"));
        }
        self.custom_preset.is_stock_reset = false;
        mutate(&mut self.custom_preset);
        if let Err(err) = presets::save_custom_preset(&self.snapshot.local_root, &self.custom_preset)
        {
            self.show_toast(format!("Failed saving custom preset: {err}"), false, cx);
            return;
        }
        self.auto_apply_active_preset(false, cx);
        cx.notify();
    }

    fn auto_apply_active_preset(&mut self, show_success_toast: bool, cx: &mut Context<Self>) {
        let Some(port) = self.active_port_row().cloned() else {
            return;
        };
        if !port.installed || self.running_ports.contains(&port.id) {
            return;
        }
        let all = presets::all_presets(&self.custom_preset);
        let preset_name = all
            .iter()
            .find(|p| p.id == self.active_preset_id)
            .map(|p| p.name)
            .unwrap_or("Custom");
        let config = self.active_tuning_config();
        match presets::apply_preset_for_port(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            &self.snapshot.catalog,
            &port.id,
            &config,
        ) {
            Ok(outcome) => {
                if show_success_toast {
                    let target = if outcome.ini_updated {
                        "options.json + flags.json + settings.ini"
                    } else {
                        "options.json + flags.json"
                    };
                    self.show_toast(
                        format!("Applied {preset_name} to {} ({target})", port.name),
                        true,
                        cx,
                    );
                }
            }
            Err(err) => {
                self.show_toast(format!("Failed applying preset: {err}"), false, cx);
            }
        }
    }

    pub fn apply_active_preset(&mut self, cx: &mut Context<Self>) {
        let Some(port) = self.active_port_row().cloned() else {
            self.show_toast("Select an installed port first", false, cx);
            return;
        };
        if !port.installed {
            self.show_toast(format!("{} is not installed yet", port.name), false, cx);
            return;
        }
        self.auto_apply_active_preset(true, cx);
    }

    pub fn import_live_into_custom(&mut self, cx: &mut Context<Self>) {
        let port_id = self.active_port_row().map(|r| r.id.clone());
        let live = presets::read_live_tuning(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            port_id.as_deref(),
            presets::game_settings_ini_path().as_deref(),
        );
        self.custom_preset = live;
        self.active_preset_id = "custom".to_owned();
        self.save_setting_silent("activePreset", json!("custom"));
        match presets::save_custom_preset(&self.snapshot.local_root, &self.custom_preset) {
            Ok(()) => self.show_toast("Loaded live port & game settings into Custom", true, cx),
            Err(err) => self.show_toast(format!("Failed saving custom preset: {err}"), false, cx),
        }
    }

    // -----------------------------------------------------------------------
    // Native GTA VI Save Editor actions
    // -----------------------------------------------------------------------

    pub fn reload_save_editor_async(&mut self, cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let catalog = self.snapshot.catalog.clone();
        let port_id = self
            .saves_port
            .clone()
            .or_else(|| self.active_port_row().map(|r| r.id.clone()))
            .unwrap_or_else(|| "vodka".to_owned());
        let target_idx = self.save_editor_slot_idx;
        self.save_editor_busy = true;
        self.save_editor_error = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let Some(keys) = save_editor::load_keys(&local_root) else {
                        return (false, Vec::new(), 0usize, None, None);
                    };
                    let Some(save_root) =
                        save_editor::resolve_save_root(&local_root, &settings, &port_id, &catalog)
                    else {
                        return (
                            true,
                            Vec::new(),
                            0usize,
                            None,
                            Some("No GTA VI save directory found for this port.".to_owned()),
                        );
                    };
                    let slots = save_editor::discover_slots(&save_root);
                    if slots.is_empty() {
                        return (
                            true,
                            slots,
                            0usize,
                            None,
                            Some(format!("No SARC save slots found in {}", save_root.display())),
                        );
                    }
                    let idx = target_idx.min(slots.len() - 1);
                    match save_editor::load_editable_save(&keys, &slots[idx]) {
                        Ok(ed) => (true, slots, idx, Some(ed), None),
                        Err(err) => (true, slots, idx, None, Some(err.to_string())),
                    }
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                let (keys_ok, slots, idx, loaded, err) = result;
                app.save_editor_busy = false;
                app.save_editor_keys_ok = keys_ok;
                app.save_editor_slots = slots;
                app.save_editor_slot_idx = idx;
                app.save_editor_draft = loaded
                    .as_ref()
                    .map(super::app::SaveEditorDraft::from_editable);
                app.save_editor_loaded = loaded;
                app.save_editor_error = err;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn select_save_editor_slot(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.save_editor_slots.len();
        if len <= 1 {
            return;
        }
        self.save_editor_slot_idx =
            (self.save_editor_slot_idx as isize + delta).rem_euclid(len as isize) as usize;
        self.search_focus = None;
        self.reload_save_editor_async(cx);
    }

    pub fn fetch_save_keys_async(&mut self, cx: &mut Context<Self>) {
        if self.save_editor_busy {
            return;
        }
        let local_root = self.snapshot.local_root.clone();
        self.save_editor_busy = true;
        self.show_toast("Fetching verified community save keys...", true, cx);

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { save_editor::fetch_community_keys(&local_root) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.save_editor_busy = false;
                match res {
                    Ok(_) => {
                        app.save_editor_keys_ok = true;
                        app.show_toast("Save keys verified and stored locally", true, cx);
                        app.reload_save_editor_async(cx);
                    }
                    Err(err) => {
                        app.save_editor_error = Some(err.to_string());
                        app.show_toast(format!("Key fetch failed: {err}"), false, cx);
                    }
                }
            });
        })
        .detach();
    }

    pub fn import_save_keys_file(&mut self, cx: &mut Context<Self>) {
        let local_root = self.snapshot.local_root.clone();
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import Keys".into()),
        });
        cx.spawn(async move |this, cx| {
            let path = match rx.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("File picker failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let Some(path) = path else {
                return;
            };
            let res = cx
                .background_executor()
                .spawn(async move {
                    let bytes =
                        std::fs::read(&path).map_err(|err| format!("Failed reading key file: {err}"))?;
                    let keys = save_editor::parse_keys_from_bytes(&bytes)
                        .map_err(|err| format!("Invalid key file: {err}"))?;
                    save_editor::save_keys(&local_root, &keys)
                        .map_err(|err| format!("Failed saving keys: {err}"))?;
                    Ok::<(), String>(())
                })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => {
                    app.save_editor_keys_ok = true;
                    app.show_toast("Imported save keys into OceanLauncher config", true, cx);
                    app.reload_save_editor_async(cx);
                }
                Err(msg) => app.show_toast(msg, false, cx),
            });
        })
        .detach();
    }

    pub fn commit_save_edits_async(&mut self, cx: &mut Context<Self>) {
        if self.save_editor_busy {
            return;
        }
        let (Some(loaded), Some(draft)) = (
            self.save_editor_loaded.clone(),
            self.save_editor_draft.clone(),
        ) else {
            self.show_toast("No save loaded to edit", false, cx);
            return;
        };
        let Some(keys) = save_editor::load_keys(&self.snapshot.local_root) else {
            self.save_editor_keys_ok = false;
            self.show_toast("Save keys missing; fetch or import them first", false, cx);
            return;
        };
        let parse_i64 = |raw: &str, fallback: i64| -> i64 {
            let clean: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
            clean.parse::<i64>().unwrap_or(fallback)
        };
        let edits = save_editor::SaveEdits {
            title: draft.title.trim().to_owned(),
            cash: parse_i64(&draft.cash, loaded.cash),
            checking: parse_i64(&draft.checking, loaded.checking),
            savings: parse_i64(&draft.savings, loaded.savings),
            health: if draft.health.trim().is_empty() {
                loaded.health
            } else {
                draft.health.trim().parse::<f32>().ok().or(loaded.health)
            },
            armor: if draft.armor.trim().is_empty() {
                loaded.armor
            } else {
                draft.armor.trim().parse::<f32>().ok().or(loaded.armor)
            },
        };
        let local_root = self.snapshot.local_root.clone();
        let port_id = self
            .saves_port
            .clone()
            .or_else(|| self.active_port_row().map(|r| r.id.clone()))
            .unwrap_or_else(|| "vodka".to_owned());
        self.save_editor_busy = true;
        self.search_focus = None;
        self.show_toast(format!("Saving {}...", loaded.summary.slot), true, cx);

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    save_editor::commit_save_edits(
                        &local_root,
                        &port_id,
                        &keys,
                        &loaded.summary,
                        &edits,
                        true,
                    )
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.save_editor_busy = false;
                match res {
                    Ok(out) => {
                        app.show_toast(
                            format!(
                                "Saved {} as v{} (v{} backed up)",
                                out.slot, out.new_version, out.old_version
                            ),
                            true,
                            cx,
                        );
                        app.reload_save_editor_async(cx);
                    }
                    Err(err) => {
                        app.save_editor_error = Some(err.to_string());
                        app.show_toast(format!("Save failed: {err}"), false, cx);
                    }
                }
            });
        })
        .detach();
    }

    // -----------------------------------------------------------------------
    // #3 Runtime Manager actions
    // -----------------------------------------------------------------------

    pub fn refresh_runtimes(&mut self) {
        let Some(port) = self.active_port_row() else {
            self.runtimes.clear();
            return;
        };
        let app_dir = store::app_dir(&self.snapshot.local_root, &self.snapshot.settings, &port.id);
        self.runtimes = runtimes::scan_port_runtimes(&app_dir);
    }

    pub fn import_runtime_dlls(&mut self, kind: runtimes::RuntimeKind, cx: &mut Context<Self>) {
        let Some(port) = self.active_port_row().cloned() else {
            self.show_toast("Select an installed port first", false, cx);
            return;
        };
        let local_root = self.snapshot.local_root.clone();
        let settings = self.snapshot.settings.clone();
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Import DLLs".into()),
        });
        cx.spawn(async move |this, cx| {
            let files = match rx.await {
                Ok(Ok(Some(paths))) => paths,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("File picker failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let dlls: Vec<std::path::PathBuf> = files
                .into_iter()
                .filter(|p| {
                    p.extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| e.eq_ignore_ascii_case("dll"))
                })
                .collect();
            if dlls.is_empty() {
                let _ = this.update(cx, |app, cx| {
                    app.show_toast("Select one or more .dll files", false, cx);
                });
                return;
            }
            let res = cx
                .background_executor()
                .spawn(async move {
                    runtimes::import_runtime_dlls(&local_root, &settings, &port.id, kind, &dlls)
                })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(copied) => {
                    app.refresh_runtimes();
                    app.show_toast(
                        format!("Imported {} DLL(s) into {}", copied.len(), kind.folder_name()),
                        true,
                        cx,
                    );
                }
                Err(err) => app.show_toast(format!("Import failed: {err}"), false, cx),
            });
        })
        .detach();
    }

    pub fn open_runtime_folder(&mut self, kind: runtimes::RuntimeKind, cx: &mut Context<Self>) {
        let Some(port) = self.active_port_row().cloned() else {
            self.show_toast("Select an installed port first", false, cx);
            return;
        };
        let folder = store::app_dir(&self.snapshot.local_root, &self.snapshot.settings, &port.id)
            .join(kind.folder_name());
        if let Err(err) = std::fs::create_dir_all(&folder) {
            self.show_toast(format!("Failed creating folder: {err}"), false, cx);
            return;
        }
        if let Err(err) = ocean_platform::open_path(&folder) {
            self.show_toast(err, false, cx);
        }
    }

    // -----------------------------------------------------------------------
    // #4 settings.ini Visual Editor actions
    // -----------------------------------------------------------------------

    pub fn reload_ini_values(&mut self) {
        self.ini_path = presets::game_settings_ini_path();
        if let Some(path) = self.ini_path.as_deref() {
            self.ini_values = ini_editor::load_ini_map(path);
            self.ini_has_backup = ini_editor::backup_path_for(path).is_file();
        } else {
            self.ini_values.clear();
            self.ini_has_backup = false;
        }
    }

    pub fn set_ini_field(
        &mut self,
        section: &str,
        key: &str,
        value: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = self.ini_path.clone().or_else(presets::game_settings_ini_path) else {
            self.show_toast("settings.ini path is unavailable on this OS", false, cx);
            return;
        };
        match ini_editor::update_ini_value(&path, section, key, value) {
            Ok(()) => {
                self.ini_path = Some(path.clone());
                self.ini_values
                    .insert(key.to_ascii_lowercase(), value.to_owned());
                self.ini_has_backup = ini_editor::backup_path_for(&path).is_file();
                cx.notify();
            }
            Err(err) => self.show_toast(format!("Failed writing settings.ini: {err}"), false, cx),
        }
    }

    pub fn restore_ini_backup(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.ini_path.clone().or_else(presets::game_settings_ini_path) else {
            self.show_toast("settings.ini path is unavailable on this OS", false, cx);
            return;
        };
        match ini_editor::restore_ini_backup(&path) {
            Ok(()) => {
                self.reload_ini_values();
                self.show_toast("Restored settings.ini from .ini.bak", true, cx);
            }
            Err(err) => self.show_toast(format!("Restore failed: {err}"), false, cx),
        }
    }

    pub fn open_settings_ini(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.ini_path.clone().or_else(presets::game_settings_ini_path) else {
            self.show_toast("settings.ini path is unavailable on this OS", false, cx);
            return;
        };
        let target = if path.exists() {
            path
        } else if let Some(parent) = path.parent() {
            parent.to_path_buf()
        } else {
            path
        };
        if let Err(err) = ocean_platform::open_path(&target) {
            self.show_toast(err, false, cx);
        }
    }

    // -----------------------------------------------------------------------
    // #6 In-App Self-Update Check actions
    // -----------------------------------------------------------------------

    pub fn check_app_update_async(&mut self, notify_toast: bool, cx: &mut Context<Self>) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_error = None;
        let settings = self.snapshot.settings.clone();
        let current = env!("CARGO_PKG_VERSION").to_owned();
        if notify_toast {
            self.show_toast("Checking GitHub releases...", true, cx);
        } else {
            cx.notify();
        }
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { updates::check_latest_release(Some(&settings), &current) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.update_checking = false;
                match res {
                    Ok(info) => {
                        let has = info.has_update;
                        let latest = info.latest_version.clone();
                        app.available_update = Some(info);
                        app.update_error = None;
                        if notify_toast {
                            if has {
                                app.show_toast(
                                    format!("Update v{latest} is available"),
                                    true,
                                    cx,
                                );
                            } else {
                                app.show_toast(
                                    format!("OceanLauncher v{} is up to date", env!("CARGO_PKG_VERSION")),
                                    true,
                                    cx,
                                );
                            }
                        } else {
                            cx.notify();
                        }
                    }
                    Err(err) => {
                        app.update_error = Some(err.clone());
                        if notify_toast {
                            app.show_toast(format!("Update check failed: {err}"), false, cx);
                        } else {
                            cx.notify();
                        }
                    }
                }
            });
        })
        .detach();
    }

    pub fn open_update_release(&mut self, cx: &mut Context<Self>) {
        let url = self
            .available_update
            .as_ref()
            .map(|u| u.html_url.clone())
            .unwrap_or_else(|| updates::RELEASES_PAGE_URL.to_owned());
        match ocean_platform::open_url(&url) {
            Ok(()) => self.show_toast("Opening release page...", true, cx),
            Err(err) => self.show_toast(err, false, cx),
        }
    }

    // -----------------------------------------------------------------------
    // #9 Crash / Log Analyzer actions
    // -----------------------------------------------------------------------

    pub fn analyze_current_log(&mut self, cx: &mut Context<Self>) {
        let mut lines: Vec<String> = ocean_services::console::snapshot()
            .map(|s| s.lines)
            .unwrap_or_default();
        if lines.is_empty() {
            lines.extend(self.log_lines.iter().cloned());
        }
        if lines.len() < 5
            && let Some(port) = self.active_port_row()
            && let Some(log_path) = log_analyzer::find_latest_launch_log(
                &self.snapshot.local_root,
                &self.snapshot.settings,
                &port.id,
            )
        {
            lines.extend(log_analyzer::read_log_tail(&log_path, 600));
        }
        if lines.is_empty() {
            self.log_analysis = Some(log_analyzer::LogAnalysis::default());
            self.show_toast("No log lines or launch.log found yet", false, cx);
            return;
        }
        let analysis = log_analyzer::analyze_log(&lines, self.last_exit_code);
        let count = analysis.findings.len();
        self.log_analysis = Some(analysis);
        self.show_toast(format!("Log analyzed ({count} finding(s))"), true, cx);
    }

    pub fn open_latest_launch_log(&mut self, cx: &mut Context<Self>) {
        let Some(port) = self.active_port_row() else {
            self.show_toast("Select an installed port first", false, cx);
            return;
        };
        let Some(path) = log_analyzer::find_latest_launch_log(
            &self.snapshot.local_root,
            &self.snapshot.settings,
            &port.id,
        ) else {
            self.show_toast("No launch.log found for this port yet", false, cx);
            return;
        };
        if let Err(err) = ocean_platform::open_path(&path) {
            self.show_toast(err, false, cx);
        }
    }

    // -----------------------------------------------------------------------
    // Built-in GTA VI Wallpaper Downloader & Blur Processor
    // -----------------------------------------------------------------------

    pub fn fetch_wallpapers_async(
        &mut self,
        force: bool,
        notify_toast: bool,
        cx: &mut Context<Self>,
    ) {
        if self.wallpapers_fetching {
            return;
        }
        let local_root = self.snapshot.local_root.clone();
        let assets_base = self.assets_base.clone();
        let out_dir = wallpapers::wallpapers_dir(&local_root);
        let data_dir = assets_base.join("Data").join("wallpapers");

        let queue: Vec<wallpapers::WallpaperSource> = wallpapers::fetch_order()
            .into_iter()
            .filter(|src| {
                force
                    || (!wallpapers::has_wallpaper_set(&data_dir, src.id)
                        && !wallpapers::has_wallpaper_set(&out_dir, src.id))
            })
            .collect();

        if queue.is_empty() {
            if notify_toast {
                self.show_toast("All backgrounds are already cached", true, cx);
            }
            return;
        }

        let total = queue.len();
        let settings = self.snapshot.settings.clone();
        self.wallpapers_fetching = true;
        self.active_task = Some((
            "wallpapers".to_owned(),
            format!("Downloading backgrounds (0/{total})..."),
            Some(0.0),
        ));
        if notify_toast {
            self.show_toast(format!("Downloading {total} background(s)..."), true, cx);
        } else {
            cx.notify();
        }

        cx.spawn(async move |this, cx| {
            let mut ok_count = 0usize;
            let mut first_err: Option<String> = None;

            for (idx, src) in queue.into_iter().enumerate() {
                let target_dir = out_dir.clone();
                let settings_clone = settings.clone();
                let res = cx
                    .background_executor()
                    .spawn(async move {
                        wallpapers::fetch_one(&target_dir, src, Some(&settings_clone))
                    })
                    .await;

                let done = idx + 1;
                let pct = (done as f64 / total as f64) * 100.0;
                match res {
                    Ok(()) => ok_count += 1,
                    Err(err) => {
                        if first_err.is_none() {
                            first_err = Some(err);
                        }
                    }
                }

                let still_open = this
                    .update(cx, |app, cx| {
                        let had_none = app.wallpapers.is_empty();
                        app.wallpapers = super::assets::discover_wallpapers_with_fallback(
                            &app.assets_base,
                            &app.snapshot.local_root,
                        );
                        if force {
                            app.decoded_wallpapers.clear();
                        }
                        if had_none && !app.wallpapers.is_empty() {
                            app.wallpaper_idx = app
                                .wallpapers
                                .iter()
                                .position(|w| {
                                    w.sharp
                                        .file_stem()
                                        .and_then(|s| s.to_str())
                                        .is_some_and(|s| s.eq_ignore_ascii_case("wall_03"))
                                })
                                .unwrap_or(0);
                            app.wallpaper_seq = app.wallpaper_seq.wrapping_add(1);
                        }
                        if !app.wallpapers.is_empty() {
                            app.wallpaper_idx = app.wallpaper_idx.min(app.wallpapers.len() - 1);
                            app.ensure_wallpaper_loaded(app.wallpaper_idx, cx);
                        }
                        app.active_task = Some((
                            "wallpapers".to_owned(),
                            format!("Downloading backgrounds ({done}/{total})..."),
                            Some(pct),
                        ));
                        cx.notify();
                    })
                    .is_ok();
                if !still_open {
                    return;
                }
            }

            let _ = this.update(cx, |app, cx| {
                app.wallpapers_fetching = false;
                app.active_task = None;
                if ok_count > 0 {
                    if notify_toast || first_err.is_none() {
                        app.show_toast(
                            format!("Downloaded {ok_count}/{total} backgrounds"),
                            first_err.is_none(),
                            cx,
                        );
                    } else if let Some(err) = first_err {
                        app.show_toast(format!("Wallpaper fetch warning: {err}"), false, cx);
                    }
                } else if let Some(err) = first_err {
                    app.show_toast(format!("Wallpaper download failed: {err}"), false, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn open_wallpapers_folder(&mut self, cx: &mut Context<Self>) {
        let data_dir = self.assets_base.join("Data").join("wallpapers");
        let cache_dir = wallpapers::wallpapers_dir(&self.snapshot.local_root);
        let target = if data_dir.is_dir() && !wallpapers::has_wallpaper_set(&cache_dir, "wall_03") {
            data_dir
        } else {
            let _ = std::fs::create_dir_all(&cache_dir);
            cache_dir
        };
        if let Err(err) = ocean_platform::open_path(&target) {
            self.show_toast(err, false, cx);
        }
    }

    // -----------------------------------------------------------------------
    // In-Game Photo Gallery actions
    // -----------------------------------------------------------------------

    pub fn reload_gallery_async(&mut self, cx: &mut Context<Self>) {
        if self.gallery_loading {
            return;
        }
        self.gallery_loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let photos = cx
                .background_executor()
                .spawn(async move { gallery::discover_photos() })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.gallery_loading = false;
                app.gallery_photos = photos;
                if app.gallery_photos.is_empty() {
                    app.gallery_idx = 0;
                } else {
                    app.gallery_idx = app.gallery_idx.min(app.gallery_photos.len() - 1);
                    app.decode_gallery_batch_async(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn decode_gallery_batch_async(&mut self, cx: &mut Context<Self>) {
        let total = self.gallery_photos.len();
        if total == 0 {
            return;
        }
        let mut queue: Vec<gallery::GalleryPhoto> = Vec::new();
        let push_if_needed = |idx: usize,
                                  photos: &[gallery::GalleryPhoto],
                                  decoded: &std::collections::HashMap<
            String,
            std::sync::Arc<gpui::RenderImage>,
        >,
                                  decoding: &mut std::collections::HashSet<String>,
                                  out: &mut Vec<gallery::GalleryPhoto>| {
            if let Some(photo) = photos.get(idx)
                && !decoded.contains_key(&photo.id)
                && decoding.insert(photo.id.clone())
            {
                out.push(photo.clone());
            }
        };

        push_if_needed(
            self.gallery_idx,
            &self.gallery_photos,
            &self.gallery_decoded,
            &mut self.gallery_decoding,
            &mut queue,
        );
        for idx in 0..total.min(60) {
            push_if_needed(
                idx,
                &self.gallery_photos,
                &self.gallery_decoded,
                &mut self.gallery_decoding,
                &mut queue,
            );
        }
        if queue.is_empty() {
            return;
        }

        cx.spawn(async move |this, cx| {
            let mut decoded_since_notify = 0usize;
            for photo in queue {
                let id = photo.id.clone();
                let rendered = cx
                    .background_executor()
                    .spawn(async move { decode_gallery_preview(&photo) })
                    .await;
                decoded_since_notify += 1;
                let should_notify = decoded_since_notify >= 3;
                if should_notify {
                    decoded_since_notify = 0;
                }
                let ok = this
                    .update(cx, |app, cx| {
                        app.gallery_decoding.remove(&id);
                        if let Some(img) = rendered {
                            if app.gallery_decoded.len() >= 80 {
                                app.gallery_decoded.clear();
                            }
                            app.gallery_decoded.insert(id, img);
                        }
                        if should_notify {
                            cx.notify();
                        }
                    })
                    .is_ok();
                if !ok {
                    return;
                }
            }
            let _ = this.update(cx, |_app, cx| {
                cx.notify();
            });
        })
        .detach();
    }

    pub fn ensure_gallery_photo_decoded(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(photo) = self.gallery_photos.get(idx).cloned() else {
            return;
        };
        if self.gallery_decoded.contains_key(&photo.id)
            || self.gallery_decoding.contains(&photo.id)
        {
            return;
        }
        let id = photo.id.clone();
        self.gallery_decoding.insert(id.clone());
        cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move { decode_gallery_preview(&photo) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.gallery_decoding.remove(&id);
                if let Some(img) = decoded {
                    if app.gallery_decoded.len() >= 80 {
                        app.gallery_decoded.clear();
                    }
                    app.gallery_decoded.insert(id, img);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn export_selected_photo(&mut self, cx: &mut Context<Self>) {
        let Some(photo) = self.gallery_photos.get(self.gallery_idx).cloned() else {
            self.show_toast("No photo selected", false, cx);
            return;
        };
        let suggested = gallery::suggested_filename(&photo);
        let dir = default_pictures_dir();
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn(async move |this, cx| {
            let dest = match rx.await {
                Ok(Ok(Some(mut path))) => {
                    if path.extension().is_none() {
                        path.set_extension("png");
                    }
                    path
                }
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Save dialog failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let res = cx
                .background_executor()
                .spawn(async move { gallery::export_photo(&photo, &dest) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("photo");
                    app.show_toast(format!("Exported {name}"), true, cx);
                }
                Err(err) => app.show_toast(format!("Export failed: {err}"), false, cx),
            });
        })
        .detach();
    }

    pub fn export_selected_photo_raw(&mut self, cx: &mut Context<Self>) {
        let Some(photo) = self.gallery_photos.get(self.gallery_idx).cloned() else {
            self.show_toast("No photo selected", false, cx);
            return;
        };
        let suggested = gallery::suggested_raw_filename(&photo);
        let dir = default_pictures_dir();
        let rx = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn(async move |this, cx| {
            let dest = match rx.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Save dialog failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let res = cx
                .background_executor()
                .spawn(async move { gallery::export_photo_raw(&photo, &dest) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(path) => {
                    let name = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("photo");
                    app.show_toast(format!("Exported original {name}"), true, cx);
                }
                Err(err) => app.show_toast(format!("Export failed: {err}"), false, cx),
            });
        })
        .detach();
    }

    pub fn export_all_gallery_photos(&mut self, cx: &mut Context<Self>) {
        if self.gallery_photos.is_empty() {
            self.show_toast("No photos to export", false, cx);
            return;
        }
        let photos = self.gallery_photos.clone();
        let rx = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Export Here".into()),
        });
        cx.spawn(async move |this, cx| {
            let dest_dir = match rx.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    let _ = this.update(cx, |app, cx| {
                        app.show_toast(format!("Folder picker failed: {err}"), false, cx);
                    });
                    return;
                }
            };
            let Some(dest_dir) = dest_dir else {
                return;
            };
            let _ = this.update(cx, |app, cx| {
                app.show_toast(format!("Exporting {} photo(s)...", photos.len()), true, cx);
            });
            let dir_copy = dest_dir.clone();
            let res = cx
                .background_executor()
                .spawn(async move { gallery::export_all_photos(&photos, &dir_copy) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(n) => {
                    let _ = ocean_platform::open_path(&dest_dir);
                    app.show_toast(format!("Exported {n} photo(s)"), true, cx);
                }
                Err(err) => app.show_toast(format!("Export all failed: {err}"), false, cx),
            });
        })
        .detach();
    }

    pub fn copy_selected_photo_clipboard(&mut self, cx: &mut Context<Self>) {
        let Some(photo) = self.gallery_photos.get(self.gallery_idx).cloned() else {
            self.show_toast("No photo selected", false, cx);
            return;
        };
        let local_root = self.snapshot.local_root.clone();
        self.show_toast("Copying photo to clipboard...", true, cx);
        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { gallery::copy_photo_to_clipboard(&local_root, &photo) })
                .await;
            let _ = this.update(cx, |app, cx| match res {
                Ok(()) => app.show_toast("Copied photo to clipboard (Ctrl+V to share)", true, cx),
                Err(err) => app.show_toast(format!("Copy failed: {err}"), false, cx),
            });
        })
        .detach();
    }

    pub fn open_selected_photo_external(&mut self, cx: &mut Context<Self>) {
        let Some(photo) = self.gallery_photos.get(self.gallery_idx).cloned() else {
            self.show_toast("No photo selected", false, cx);
            return;
        };
        match gallery::open_photo_in_viewer(&self.snapshot.local_root, &photo) {
            Ok(_) => self.show_toast("Opened photo in viewer", true, cx),
            Err(err) => self.show_toast(format!("Could not open photo: {err}"), false, cx),
        }
    }

    pub fn open_gallery_source_folder(&mut self, cx: &mut Context<Self>) {
        let target = self
            .gallery_photos
            .get(self.gallery_idx)
            .and_then(|p| p.path.parent().map(std::path::Path::to_path_buf))
            .or_else(|| gallery::default_larp_data_dir().map(|d| d.join("7952987A").join("storage")));
        let Some(folder) = target else {
            self.show_toast("Game photo folder not found", false, cx);
            return;
        };
        if let Err(err) = ocean_platform::open_path(&folder) {
            self.show_toast(err, false, cx);
        }
    }
}
