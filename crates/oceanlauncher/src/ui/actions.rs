//! Background worker actions wired to ocean-services.

use std::thread;
use std::time::Duration;

use gpui::Context;
use serde_json::{Value, json};
use ocean_services::progress::{AppEvent, RefreshKind, Reporter};
use ocean_services::{catalogue_sync, deps, install, option_menu, ports, saves_ops, sessions, store};

use super::app::OceanApp;
use super::options::OptionsState;
use super::state::Toast;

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
                                    app.push_log(format!(
                                        "{port} exited with code {exit_code} after {elapsed_secs}s"
                                    ));
                                    if !output.trim().is_empty() {
                                        app.push_log(output);
                                    }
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

    pub fn open_port_folder(&mut self, port_id: &str, cx: &mut Context<Self>) {
        match install::open_port_folder(&self.snapshot.local_root, &self.snapshot.settings, port_id) {
            Ok(msg) => self.show_toast(msg, true, cx),
            Err(err) => self.show_toast(err, false, cx),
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
        let flags = recipe
            .map(|r| r.flags)
            .unwrap_or_default();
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
            Ok(()) => self.show_toast(format!("Saved options for {}", state.port_name), true, cx),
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
        if let Some(folder) = rfd::FileDialog::new()
            .set_title("Select GTA VI game folder")
            .pick_folder()
        {
            let path_str = folder.to_string_lossy().into_owned();
            self.save_setting("gameFolder", json!(path_str), cx);
            self.reload_state(RefreshKind::Ports);
        }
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
}
