//! Background worker actions wired to ocean-services.

use std::thread;
use std::time::Duration;

use gpui::Context;
use serde_json::{Value, json};
use ocean_services::progress::{AppEvent, RefreshKind, Reporter};
use ocean_services::{
    catalogue_sync, deps, install, option_menu, ports, presets, save_editor, saves_ops, sessions,
    store,
};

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
        let Some(path) = rfd::FileDialog::new()
            .set_title("Select save-keys.json or gta6_save_tool.py")
            .add_filter("Key file", &["json", "py"])
            .pick_file()
        else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(err) => {
                self.show_toast(format!("Failed reading key file: {err}"), false, cx);
                return;
            }
        };
        let keys = match save_editor::parse_keys_from_bytes(&bytes) {
            Ok(k) => k,
            Err(err) => {
                self.show_toast(format!("Invalid key file: {err}"), false, cx);
                return;
            }
        };
        match save_editor::save_keys(&self.snapshot.local_root, &keys) {
            Ok(()) => {
                self.save_editor_keys_ok = true;
                self.show_toast("Imported save keys into OceanLauncher config", true, cx);
                self.reload_save_editor_async(cx);
            }
            Err(err) => self.show_toast(format!("Failed saving keys: {err}"), false, cx),
        }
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
}
