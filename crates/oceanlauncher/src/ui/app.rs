//! Root OceanApp entity: full-bleed GTA VI wallpaper + Vice-plum blur transitions,
//! minimal floating tab rail, 0px sharp overlays, and full keyboard/mouse navigation.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FocusHandle, FontWeight, KeyDownEvent,
    ObjectFit, Render, RenderImage, Role, ScrollHandle, SharedString, Window, div, ease_out_quint,
    img, linear_color_stop, linear_gradient, px, rgb, rgba, svg,
};
use serde_json::Value;
use ocean_services::progress::AppEvent;
use ocean_services::startup::StartupSnapshot;

use super::assets;
use super::options::OptionsState;
use super::state::{
    ConfirmAction, ConfirmDialog, PortsFilter, PortsSort, SaveEditorField, SavesSection,
    SearchFocus, SettingsSection, Tab, Toast,
};
use super::theme::{self, colors};
use super::{console, options, pages, setup, widgets};

#[derive(Debug, Clone, Default)]
pub struct SetupDraft {
    pub step: setup::SetupStep,
    pub saved: bool,
    pub game_folder: String,
    pub ports_folder: String,
    pub error: Option<String>,
    pub rig_summary: String,
}

impl SetupDraft {
    pub fn from_settings(settings: &ocean_core::settings::Settings) -> Self {
        let rig = ocean_services::score::detect_rig(settings.string("gpuAdapter"));
        let gpu = if rig.gpu_name.trim().is_empty() {
            "Unknown GPU".to_owned()
        } else {
            rig.gpu_name
        };
        let rig_summary = format!("{gpu}  ·  {} GB VRAM  ·  {} GB RAM", rig.vram_gb, rig.ram_gb);
        Self {
            step: setup::SetupStep::Welcome,
            saved: false,
            game_folder: settings.game_folder().unwrap_or("").to_owned(),
            ports_folder: settings.workspace_root().unwrap_or("").to_owned(),
            error: None,
            rig_summary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntroPhase {
    Reveal,
    FadeOut,
    Done,
}

#[derive(Debug, Clone, Default)]
pub struct SaveEditorDraft {
    pub title: String,
    pub cash: String,
    pub checking: String,
    pub savings: String,
    pub health: String,
    pub armor: String,
}

impl SaveEditorDraft {
    pub fn from_editable(ed: &ocean_services::save_editor::EditableSave) -> Self {
        Self {
            title: ed.summary.title.clone(),
            cash: ed.cash.to_string(),
            checking: ed.checking.to_string(),
            savings: ed.savings.to_string(),
            health: ed
                .health
                .map(|h| format!("{}", h.round() as i32))
                .unwrap_or_default(),
            armor: ed
                .armor
                .map(|a| format!("{}", a.round() as i32))
                .unwrap_or_default(),
        }
    }
}

pub struct OceanApp {
    pub snapshot: StartupSnapshot,
    pub ports: ocean_services::ports::PortsSnapshot,
    pub sessions: ocean_services::sessions::SessionsSnapshot,
    pub save_view: Option<ocean_services::save_manager::SaveManagerView>,
    pub deps: Vec<ocean_services::deps::DepItem>,

    pub active_tab: Tab,
    pub selected_port: Option<String>,
    pub selected_session: Option<String>,
    pub saves_port: Option<String>,

    // Per-menu active row indices for keyboard Up/Down & solid white bar highlight
    pub settings_section: SettingsSection,
    pub settings_row_idx: usize,
    pub saves_section: SavesSection,
    pub saves_row_idx: usize,
    pub options_row_idx: usize,

    // Native GTA VI Save Editor state
    pub save_editor_slots: Vec<ocean_services::save_editor::SaveSlotSummary>,
    pub save_editor_slot_idx: usize,
    pub save_editor_loaded: Option<ocean_services::save_editor::EditableSave>,
    pub save_editor_draft: Option<SaveEditorDraft>,
    pub save_editor_keys_ok: bool,
    pub save_editor_error: Option<String>,
    pub save_editor_row_idx: usize,
    pub save_editor_busy: bool,

    // Tuning presets (built-in + persistent custom preset)
    pub active_preset_id: String,
    pub custom_preset: ocean_services::presets::TuningConfig,

    // #3 Runtime Manager
    pub runtimes: Vec<ocean_services::runtimes::RuntimeStatus>,

    // #4 settings.ini Visual Editor
    pub ini_values: std::collections::BTreeMap<String, String>,
    pub ini_path: Option<PathBuf>,
    pub ini_has_backup: bool,

    // #6 Self-Update Check
    pub available_update: Option<ocean_services::updates::UpdateInfo>,
    pub update_checking: bool,
    pub update_error: Option<String>,

    // #7 Session Compare Baseline
    pub compare_baseline_session: Option<String>,

    // #9 Crash / Log Analyzer
    pub log_analysis: Option<ocean_services::log_analyzer::LogAnalysis>,
    pub last_exit_code: Option<i64>,

    // In-game Photo Gallery
    pub gallery_photos: Vec<ocean_services::gallery::GalleryPhoto>,
    pub gallery_idx: usize,
    pub gallery_decoded: HashMap<String, Arc<RenderImage>>,
    pub gallery_decoding: HashSet<String>,
    pub gallery_loading: bool,

    pub ports_filter: PortsFilter,
    pub ports_sort: PortsSort,
    pub ports_search: String,
    pub save_name_input: String,
    pub search_focus: Option<SearchFocus>,

    pub console_open: bool,
    pub show_setup: bool,
    pub setup_draft: SetupDraft,
    pub options_state: Option<OptionsState>,
    pub confirm: Option<ConfirmDialog>,
    pub toast: Option<Toast>,
    pub toast_seq: u64,

    // Full-bleed HD GTA VI wallpapers: sharp 1080p, menu plum-blur, PLAY blurred-black overlay
    pub assets_base: PathBuf,
    pub wallpapers: Vec<assets::WallpaperPaths>,
    pub wallpapers_fetching: bool,
    pub decoded_wallpapers:
        HashMap<usize, (Arc<RenderImage>, Arc<RenderImage>, Option<Arc<RenderImage>>)>,
    wallpaper_loading: HashSet<usize>,
    pub wallpaper_idx: usize,
    pub wallpaper_seq: u64,
    pub deps_loading: bool,

    pub ports_scroll: ScrollHandle,
    pub sessions_scroll: ScrollHandle,
    pub saves_scroll: ScrollHandle,
    pub save_editor_scroll: ScrollHandle,
    pub gallery_scroll: ScrollHandle,
    pub options_scroll: ScrollHandle,
    pub settings_scroll: ScrollHandle,

    pub active_task: Option<(String, String, Option<f64>)>,
    pub port_progress: HashMap<String, f64>,
    pub running_ports: HashSet<String>,
    pub controller: Option<ocean_platform::ControllerKind>,
    pub show_donate_banner: bool,
    pub log_lines: Vec<String>,

    pub tx: Sender<AppEvent>,
    pub rx: Receiver<AppEvent>,
    pub focus: FocusHandle,
    page_seq: u64,
    blur_seq: u64,
    last_tab: Tab,
    last_blurred: bool,
    started_bg: bool,
    pub intro_phase: IntroPhase,
}

impl OceanApp {
    pub fn new(snapshot: StartupSnapshot, cx: &mut Context<Self>) -> Self {
        Self::new_with_options(snapshot, false, cx)
    }

    pub fn new_with_options(
        snapshot: StartupSnapshot,
        force_setup: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let (tx, rx) = channel();
        let ports = ocean_services::ports::PortsSnapshot::load(
            &snapshot.local_root,
            &snapshot.settings,
            &snapshot.catalog,
            snapshot.assets.as_ref(),
        );
        let sessions = ocean_services::sessions::SessionsSnapshot::load(&snapshot.local_root);

        let selected_port = snapshot
            .settings
            .selected_port()
            .filter(|id| ports.rows.iter().any(|r| r.id.eq_ignore_ascii_case(id)))
            .map(str::to_owned)
            .or_else(|| ports.rows.iter().find(|r| r.installed).map(|r| r.id.clone()))
            .or_else(|| ports.rows.first().map(|r| r.id.clone()));
        let selected_session = sessions.reports.first().map(|r| r.key.clone());

        let assets_base = snapshot
            .assets
            .as_ref()
            .map(|l| l.root().to_path_buf())
            .or_else(|| {
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(PathBuf::from))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        let wallpapers =
            assets::discover_wallpapers_with_fallback(&assets_base, &snapshot.local_root);
        // Default to the 3rd artwork (wall_03.jpg) on launch.
        let wallpaper_idx = wallpapers
            .iter()
            .position(|w| {
                w.sharp
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("wall_03"))
            })
            .unwrap_or_else(|| {
                if wallpapers.is_empty() {
                    0
                } else {
                    2.min(wallpapers.len() - 1)
                }
            });

        // Always open on the clean full-bleed GTA VI wallpaper front screen.
        let active_tab = Tab::Play;

        let active_preset_id = snapshot
            .settings
            .string("activePreset")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("ps5_8gb_3x")
            .to_owned();
        let custom_preset = ocean_services::presets::load_or_seed_custom(
            &snapshot.local_root,
            &snapshot.settings,
            selected_port.as_deref(),
        );

        let save_editor_keys_ok =
            ocean_services::save_editor::load_keys(&snapshot.local_root).is_some();

        let ini_path = ocean_services::presets::game_settings_ini_path();
        let ini_values = ini_path
            .as_deref()
            .map(ocean_services::ini_editor::load_ini_map)
            .unwrap_or_default();
        let ini_has_backup = ini_path
            .as_deref()
            .is_some_and(|p| ocean_services::ini_editor::backup_path_for(p).is_file());
        let runtimes = selected_port
            .as_deref()
            .map(|pid| {
                let app_dir = ocean_services::store::app_dir(
                    &snapshot.local_root,
                    &snapshot.settings,
                    pid,
                );
                ocean_services::runtimes::scan_port_runtimes(&app_dir)
            })
            .unwrap_or_default();

        let show_setup = force_setup
            || (snapshot.settings.game_folder().is_none()
                && !snapshot.settings.boolean("initialSetupDone", false));
        let setup_draft = SetupDraft::from_settings(&snapshot.settings);

        let intro_phase = if snapshot.settings.reduce_motion() || force_setup {
            IntroPhase::Done
        } else {
            IntroPhase::Reveal
        };

        let mut app = Self {
            snapshot,
            ports,
            sessions,
            save_view: None,
            deps: Vec::new(),
            active_tab,
            selected_port: selected_port.clone(),
            selected_session,
            saves_port: selected_port,
            settings_section: SettingsSection::Presets,
            settings_row_idx: 0,
            saves_section: SavesSection::Backups,
            saves_row_idx: 0,
            options_row_idx: 0,
            save_editor_slots: Vec::new(),
            save_editor_slot_idx: 0,
            save_editor_loaded: None,
            save_editor_draft: None,
            save_editor_keys_ok,
            save_editor_error: None,
            save_editor_row_idx: 0,
            save_editor_busy: false,
            active_preset_id,
            custom_preset,
            runtimes,
            ini_values,
            ini_path,
            ini_has_backup,
            available_update: None,
            update_checking: false,
            update_error: None,
            compare_baseline_session: None,
            log_analysis: None,
            last_exit_code: None,
            gallery_photos: Vec::new(),
            gallery_idx: 0,
            gallery_decoded: HashMap::new(),
            gallery_decoding: HashSet::new(),
            gallery_loading: false,
            ports_filter: PortsFilter::All,
            ports_sort: PortsSort::Fit,
            ports_search: String::new(),
            save_name_input: String::new(),
            search_focus: None,
            console_open: false,
            show_setup,
            setup_draft,
            options_state: None,
            confirm: None,
            toast: None,
            toast_seq: 0,
            assets_base,
            wallpapers,
            wallpapers_fetching: false,
            decoded_wallpapers: HashMap::new(),
            wallpaper_loading: HashSet::new(),
            wallpaper_idx,
            wallpaper_seq: 0,
            deps_loading: false,
            ports_scroll: ScrollHandle::new(),
            sessions_scroll: ScrollHandle::new(),
            saves_scroll: ScrollHandle::new(),
            save_editor_scroll: ScrollHandle::new(),
            gallery_scroll: ScrollHandle::new(),
            options_scroll: ScrollHandle::new(),
            settings_scroll: ScrollHandle::new(),
            active_task: None,
            port_progress: HashMap::new(),
            running_ports: HashSet::new(),
            controller: ocean_platform::detected_controller(),
            show_donate_banner: true,
            log_lines: Vec::new(),
            tx,
            rx,
            focus: cx.focus_handle(),
            page_seq: 0,
            blur_seq: 0,
            last_tab: active_tab,
            last_blurred: false,
            started_bg: false,
            intro_phase,
        };
        app.reload_saves();
        app
    }

    pub fn select_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.options_state = None;
        self.console_open = false;
        self.search_focus = None;
        if self.active_tab != tab {
            self.active_tab = tab;
            if tab == Tab::Ports {
                self.refresh_runtimes();
            }
            if tab == Tab::Saves {
                self.reload_saves_async(cx);
                if self.saves_section == SavesSection::Editor {
                    self.reload_save_editor_async(cx);
                }
            }
            if tab == Tab::Gallery {
                self.reload_gallery_async(cx);
            }
            if tab == Tab::Settings {
                self.refresh_runtimes();
                self.reload_ini_values();
                if self.deps.is_empty() && !self.deps_loading {
                    self.check_deps_async(false, cx);
                }
            }
        }
        cx.notify();
    }

    pub fn ensure_wallpaper_loaded(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.decoded_wallpapers.contains_key(&idx) || self.wallpaper_loading.contains(&idx) {
            return;
        }
        let Some(paths) = self.wallpapers.get(idx).cloned() else {
            return;
        };
        self.wallpaper_loading.insert(idx);
        cx.spawn(async move |this, cx| {
            let decoded = cx
                .background_executor()
                .spawn(async move {
                    let sharp = assets::decode_render_image(&paths.sharp)?;
                    let menu_blur = assets::decode_render_image(&paths.menu_blur)
                        .unwrap_or_else(|| sharp.clone());
                    let play_blur = paths
                        .play_blur
                        .as_deref()
                        .and_then(assets::decode_render_image);
                    Some((sharp, menu_blur, play_blur))
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.wallpaper_loading.remove(&idx);
                if let Some(set) = decoded {
                    app.decoded_wallpapers.insert(idx, set);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub fn cycle_wallpaper(&mut self, cx: &mut Context<Self>) {
        self.cycle_wallpaper_delta(1, cx);
    }

    pub fn cycle_wallpaper_delta(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.wallpapers.len();
        if len > 1 {
            self.wallpaper_idx =
                (self.wallpaper_idx as isize + delta).rem_euclid(len as isize) as usize;
            self.wallpaper_seq = self.wallpaper_seq.wrapping_add(1);
            self.ensure_wallpaper_loaded(self.wallpaper_idx, cx);
            let next_idx = (self.wallpaper_idx + 1) % len;
            self.ensure_wallpaper_loaded(next_idx, cx);
            cx.notify();
        }
    }

    pub fn active_port_row(&self) -> Option<&ocean_services::ports::PortRow> {
        let target = self.selected_port.as_deref()?;
        self.ports
            .rows
            .iter()
            .find(|r| r.id.eq_ignore_ascii_case(target))
            .or_else(|| self.ports.rows.iter().find(|r| r.installed))
            .or_else(|| self.ports.rows.first())
    }

    fn execute_confirm(&mut self, cx: &mut Context<Self>) {
        let Some(dialog) = self.confirm.take() else {
            return;
        };
        match dialog.action {
            ConfirmAction::UninstallPort(pid) => self.uninstall_port(pid, cx),
            ConfirmAction::DeleteSaveSlot { port_id, name } => {
                self.delete_save_slot(port_id, name, cx)
            }
            ConfirmAction::DeleteSaveAuto { port_id, archive } => {
                self.delete_save_auto(port_id, archive, cx)
            }
        }
    }

    fn handle_key(&mut self, ev: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if self.intro_phase != IntroPhase::Done {
            self.intro_phase = IntroPhase::Done;
            cx.notify();
            return;
        }
        let key = ev.keystroke.key.as_str();
        let mods = &ev.keystroke.modifiers;

        if self.show_setup {
            match key {
                "escape" => {
                    if self.setup_draft.step == setup::SetupStep::Done {
                        self.enter_launcher_after_setup(Tab::Play, cx);
                    } else {
                        self.skip_setup(cx);
                    }
                }
                "q" | "left" => self.step_setup(-1, cx),
                "e" | "right" => self.step_setup(1, cx),
                "enter" => match self.setup_draft.step {
                    setup::SetupStep::Welcome => {
                        self.set_setup_step(setup::SetupStep::GameFolder, cx)
                    }
                    setup::SetupStep::GameFolder => {
                        self.set_setup_step(setup::SetupStep::PortsFolder, cx)
                    }
                    setup::SetupStep::PortsFolder => {
                        self.set_setup_step(setup::SetupStep::Verify, cx)
                    }
                    setup::SetupStep::Verify => self.commit_setup_and_advance(cx),
                    setup::SetupStep::Done => self.enter_launcher_after_setup(Tab::Play, cx),
                },
                _ => {}
            }
            return;
        }

        if key == "escape" {
            if self.confirm.is_some() {
                self.confirm = None;
            } else if self.search_focus.is_some() {
                self.search_focus = None;
            } else if self.options_state.is_some() {
                self.options_state = None;
            } else if self.console_open {
                self.console_open = false;
            } else if self.active_tab != Tab::Play {
                self.active_tab = Tab::Play;
            }
            cx.notify();
            return;
        }

        // Active text entry mode
        if let Some(focus) = self.search_focus.clone() {
            match key {
                "enter" => {
                    if focus == SearchFocus::SaveName {
                        if let Some(pid) = self.saves_port.clone() {
                            let name = self.save_name_input.clone();
                            self.capture_save(pid, name, cx);
                        }
                    } else {
                        self.search_focus = None;
                        cx.notify();
                    }
                    return;
                }
                "backspace" => {
                    self.edit_focused_text(&focus, None, true);
                    cx.notify();
                    return;
                }
                _ => {
                    if !mods.control && !mods.alt && !mods.platform {
                        let ch = ev.keystroke.key_char.as_deref().unwrap_or(key);
                        if ch.len() == 1 || ch == " " {
                            self.edit_focused_text(&focus, Some(ch), false);
                            cx.notify();
                            return;
                        }
                    }
                }
            }
            return;
        }

        if mods.control || mods.alt || mods.platform {
            return;
        }

        // Overlay-specific keys
        if self.options_state.is_some() {
            match key {
                "up" => {
                    self.options_row_idx = self.options_row_idx.saturating_sub(1);
                    self.options_scroll.scroll_to_item(self.options_row_idx);
                    cx.notify();
                }
                "down" => {
                    if let Some(st) = &self.options_state {
                        if !st.flags.is_empty() {
                            self.options_row_idx = (self.options_row_idx + 1).min(st.flags.len() - 1);
                            self.options_scroll.scroll_to_item(self.options_row_idx);
                            cx.notify();
                        }
                    }
                }
                "left" | "right" | "enter" => {
                    options::activate_selected_row(self, key, cx);
                }
                "s" => self.save_options_drawer(cx),
                _ => {}
            }
            return;
        }

        if self.console_open {
            if key == "x" {
                if let Some(snap) = ocean_services::console::snapshot() {
                    if snap.running {
                        self.stop_port(snap.port_id, cx);
                    }
                }
            } else if key == "a" {
                self.analyze_current_log(cx);
            }
            return;
        }

        // Global shortcuts
        match key {
            "q" => {
                self.select_tab(self.active_tab.prev(), cx);
                return;
            }
            "e" => {
                self.select_tab(self.active_tab.next(), cx);
                return;
            }
            "w" => {
                self.cycle_wallpaper(cx);
                return;
            }
            "c" => {
                self.console_open = true;
                cx.notify();
                return;
            }
            "o" => {
                if let Some(row) = self.active_port_row().cloned() {
                    if row.installed {
                        self.open_options_drawer(&row.id, cx);
                    }
                }
                return;
            }
            "r" => {
                match self.active_tab {
                    Tab::Ports => self.refresh_catalogue(cx),
                    Tab::Settings => self.check_deps(cx),
                    Tab::Saves => {
                        self.reload_saves();
                        cx.notify();
                    }
                    Tab::Play => self.cycle_wallpaper(cx),
                    Tab::Sessions => {
                        self.reload_state(ocean_services::progress::RefreshKind::Sessions);
                        cx.notify();
                    }
                    Tab::Gallery => {
                        self.reload_gallery_async(cx);
                    }
                }
                return;
            }
            _ => {}
        }

        if let Ok(n) = key.parse::<u8>()
            && let Some(tab) = Tab::from_number(n)
        {
            self.select_tab(tab, cx);
            return;
        }

        // Per-tab Up/Down/Left/Right/Enter navigation
        match self.active_tab {
            Tab::Play => {
                if key == "enter" {
                    if let Some(row) = self.active_port_row().cloned() {
                        if self.running_ports.contains(&row.id) {
                            self.stop_port(row.id, cx);
                        } else if row.installed {
                            self.launch_port(row.id, cx);
                        } else {
                            self.install_port(row.id, cx);
                        }
                    }
                } else if key == "s" {
                    if let Some(row) = self.active_port_row().cloned() {
                        if row.installed {
                            self.create_port_shortcut(row.id, row.name, cx);
                        }
                    }
                }
            }
            Tab::Ports => pages::ports::handle_key(self, key, cx),
            Tab::Sessions => pages::sessions::handle_key(self, key, cx),
            Tab::Saves => pages::saves::handle_key(self, key, cx),
            Tab::Gallery => pages::gallery::handle_key(self, key, cx),
            Tab::Settings => pages::settings::handle_key(self, key, cx),
        }
    }

    fn edit_focused_text(&mut self, focus: &SearchFocus, append: Option<&str>, backspace: bool) {
        let target: Option<&mut String> = match focus {
            SearchFocus::Ports => Some(&mut self.ports_search),
            SearchFocus::SaveName => Some(&mut self.save_name_input),
            SearchFocus::SaveEditorField(field) => {
                if let Some(draft) = &mut self.save_editor_draft {
                    let numeric = *field != SaveEditorField::Title;
                    let slot = match field {
                        SaveEditorField::Title => &mut draft.title,
                        SaveEditorField::Cash => &mut draft.cash,
                        SaveEditorField::Checking => &mut draft.checking,
                        SaveEditorField::Savings => &mut draft.savings,
                        SaveEditorField::Health => &mut draft.health,
                        SaveEditorField::Armor => &mut draft.armor,
                    };
                    if backspace {
                        slot.pop();
                    } else if let Some(ch) = append {
                        if !numeric || ch.chars().all(|c| c.is_ascii_digit()) {
                            slot.push_str(ch);
                        }
                    }
                }
                return;
            }
            SearchFocus::OptionEdit(key) => {
                if let Some(state) = &mut self.options_state {
                    let entry = state
                        .options
                        .entry(format!("{key}:value"))
                        .or_insert_with(|| Value::String(String::new()));
                    if !entry.is_string() {
                        *entry = Value::String(entry.as_str().unwrap_or("").to_owned());
                    }
                    if let Value::String(s) = entry {
                        if backspace {
                            s.pop();
                        } else if let Some(ch) = append {
                            s.push_str(ch);
                        }
                        state
                            .options
                            .insert(key.clone(), Value::String("1".to_owned()));
                        state.dirty = true;
                    }
                }
                return;
            }
        };
        if let Some(s) = target {
            if backspace {
                s.pop();
            } else if let Some(ch) = append {
                s.push_str(ch);
            }
        }
    }

    fn render_top_nav(&self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let is_max = window.is_maximized();
        let title = if self.show_setup {
            "INITIAL SETUP"
        } else if self.options_state.is_some() {
            "OPTIONS"
        } else if self.console_open {
            "CONSOLE"
        } else if self.active_tab == Tab::Play {
            "OCEAN"
        } else {
            self.active_tab.label()
        };

        let tabs = Tab::ALL.into_iter().map(|tab| {
            let active = self.options_state.is_none()
                && !self.console_open
                && self.active_tab == tab;
            widgets::gta_tab(format!("nav-{}", tab.id()), tab.label(), active).on_click(
                cx.listener(move |this, _, _, cx| {
                    this.select_tab(tab, cx);
                }),
            )
        });

        let win_min = div()
            .id("win-min")
            .role(Role::Button)
            .aria_label("Minimize")
            .cursor_pointer()
            .flex_none()
            .w(px(40.0))
            .h(px(32.0))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(rgba(colors::TAB_INACTIVE_BG)))
            .child(
                svg()
                    .path("icons/win-minimize.svg")
                    .size(px(11.0))
                    .text_color(rgb(colors::INK_WHITE)),
            );
        #[cfg(target_os = "windows")]
        let win_min = win_min.window_control_area(gpui::WindowControlArea::Min);
        #[cfg(not(target_os = "windows"))]
        let win_min = win_min.on_click(|_, window, _| window.minimize_window());

        let win_max = div()
            .id("win-max")
            .role(Role::Button)
            .aria_label(if is_max { "Restore" } else { "Maximize" })
            .cursor_pointer()
            .flex_none()
            .w(px(40.0))
            .h(px(32.0))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(rgba(colors::TAB_INACTIVE_BG)))
            .child(
                svg()
                    .path(if is_max {
                        "icons/win-restore.svg"
                    } else {
                        "icons/win-maximize.svg"
                    })
                    .size(px(11.0))
                    .text_color(rgb(colors::INK_WHITE)),
            );
        #[cfg(target_os = "windows")]
        let win_max = win_max.window_control_area(gpui::WindowControlArea::Max);
        #[cfg(not(target_os = "windows"))]
        let win_max = win_max.on_click(|_, window, _| window.zoom_window());

        let win_close = div()
            .id("win-close")
            .role(Role::Button)
            .aria_label("Close")
            .cursor_pointer()
            .flex_none()
            .w(px(40.0))
            .h(px(32.0))
            .flex()
            .items_center()
            .justify_center()
            .hover(|s| s.bg(rgb(colors::DANGER_RED)))
            .child(
                svg()
                    .path("icons/win-close.svg")
                    .size(px(11.0))
                    .text_color(rgb(colors::INK_WHITE)),
            );
        #[cfg(target_os = "windows")]
        let win_close = win_close.window_control_area(gpui::WindowControlArea::Close);
        #[cfg(not(target_os = "windows"))]
        let win_close = win_close.on_click(|_, window, _| window.remove_window());

        let win_btns = div()
            .flex_none()
            .flex()
            .items_center()
            .child(win_min)
            .child(win_max)
            .child(win_close);

        div()
            .w_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("titlebar-top-drag")
                    .w_full()
                    .h(px(22.0))
                    .window_control_area(gpui::WindowControlArea::Drag),
            )
            .child(
                div()
                    .w_full()
                    .pb(px(10.0))
                    .flex()
                    .items_start()
                    .child(
                        div()
                            .id("titlebar-left-drag")
                            .w(px(48.0))
                            .h(px(64.0))
                            .flex_none()
                            .window_control_area(gpui::WindowControlArea::Drag),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .id("titlebar-title-drag")
                                    .pb(px(8.0))
                                    .window_control_area(gpui::WindowControlArea::Drag)
                                    .font_family(theme::display())
                                    .text_size(px(22.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgb(colors::INK_WHITE))
                                    .child(title),
                            )
                            .child(if self.show_setup {
                                let setup_tabs = setup::SetupStep::ALL.into_iter().map(|step| {
                                    let active = self.setup_draft.step == step;
                                    widgets::gta_tab(
                                        format!("setup-tab-{}", step.id()),
                                        step.label(),
                                        active,
                                    )
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.set_setup_step(step, cx);
                                    }))
                                });
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .id("setup-nav-prev")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.step_setup(-1, cx);
                                            }))
                                            .child(widgets::gta_keycap("Q")),
                                    )
                                    .child(div().w(px(4.0)))
                                    .child(div().flex().items_center().gap(px(2.0)).children(setup_tabs))
                                    .child(div().w(px(4.0)))
                                    .child(
                                        div()
                                            .id("setup-nav-next")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.step_setup(1, cx);
                                            }))
                                            .child(widgets::gta_keycap("E")),
                                    )
                            } else {
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .id("nav-prev")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.select_tab(this.active_tab.prev(), cx);
                                            }))
                                            .child(widgets::gta_keycap("Q")),
                                    )
                                    .child(div().w(px(4.0)))
                                    .child(div().flex().items_center().gap(px(2.0)).children(tabs))
                                    .child(div().w(px(4.0)))
                                    .child(
                                        div()
                                            .id("nav-next")
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.select_tab(this.active_tab.next(), cx);
                                            }))
                                            .child(widgets::gta_keycap("E")),
                                    )
                            }),
                    )
                    .child(
                        div()
                            .id("titlebar-drag-spacer")
                            .flex_1()
                            .min_w(px(32.0))
                            .h(px(64.0))
                            .window_control_area(gpui::WindowControlArea::Drag),
                    )
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .items_end()
                            .child(win_btns)
                            .child(
                                div()
                                    .id("titlebar-below-btns-drag")
                                    .w(px(120.0))
                                    .h(px(32.0))
                                    .window_control_area(gpui::WindowControlArea::Drag),
                            ),
                    )
                    .child(
                        div()
                            .id("titlebar-right-drag")
                            .w(px(48.0))
                            .h(px(64.0))
                            .flex_none()
                            .window_control_area(gpui::WindowControlArea::Drag),
                    ),
            )
            .into_any_element()
    }

    fn render_donate_banner(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("donate-banner")
            .h(px(28.0))
            .flex()
            .items_center()
            .bg(rgba(colors::TAB_INACTIVE_BG))
            .border_1()
            .border_color(rgba(colors::HAIRLINE))
            .child(
                div()
                    .id("donate-banner-link")
                    .role(Role::Button)
                    .aria_label("Support OceanLauncher on Buy Me a Coffee")
                    .cursor_pointer()
                    .h_full()
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .hover(|s| s.bg(rgba(colors::TAB_INACTIVE_HOVER)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_donate(cx);
                    }))
                    .child(div().size(px(6.0)).bg(rgb(colors::WARN_AMBER)))
                    .child(
                        div()
                            .font_family(theme::display())
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(colors::INK_SOFT))
                            .child("SUPPORT OCEANLAUNCHER"),
                    )
                    .child(
                        div()
                            .font_family(theme::display())
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(colors::INK_WHITE))
                            .child("DONATE"),
                    )
                    .child(
                        svg()
                            .path("icons/arrow-up-right.svg")
                            .size(px(11.0))
                            .text_color(rgb(colors::INK_WHITE)),
                    ),
            )
            .child(div().w(px(1.0)).h_full().bg(rgba(colors::HAIRLINE)))
            .child(
                div()
                    .id("donate-banner-dismiss")
                    .role(Role::Button)
                    .aria_label("Dismiss")
                    .cursor_pointer()
                    .w(px(26.0))
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(rgba(colors::TAB_INACTIVE_HOVER)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.show_donate_banner = false;
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path("icons/win-close.svg")
                            .size(px(9.0))
                            .text_color(rgb(colors::INK_MUTED)),
                    ),
            )
            .into_any_element()
    }

    fn render_github_button(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("github-star-btn")
            .role(Role::Button)
            .aria_label("Star OceanLauncher on GitHub")
            .cursor_pointer()
            .h(px(28.0))
            .px(px(12.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .bg(rgba(colors::TAB_INACTIVE_BG))
            .border_1()
            .border_color(rgba(colors::HAIRLINE))
            .hover(|s| s.bg(rgba(colors::TAB_INACTIVE_HOVER)))
            .on_click(cx.listener(|this, _, _, cx| {
                this.open_github(cx);
            }))
            .child(
                svg()
                    .path("icons/github.svg")
                    .size(px(12.0))
                    .text_color(rgb(colors::INK_WHITE)),
            )
            .child(
                div()
                    .font_family(theme::display())
                    .text_size(px(11.5))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(colors::INK_WHITE))
                    .child("STAR ON GITHUB"),
            )
            .child(
                svg()
                    .path("icons/arrow-up-right.svg")
                    .size(px(11.0))
                    .text_color(rgb(colors::INK_SOFT)),
            )
            .into_any_element()
    }

    fn render_bottom_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        // Left: session-dismissable donate banner, GitHub link button, update badge, and subtle status / progress / toast
        let mut left = div().flex().items_center().gap(px(8.0));
        if self.show_donate_banner {
            left = left.child(self.render_donate_banner(cx));
        }
        left = left.child(self.render_github_button(cx));
        if let Some(upd) = self.available_update.as_ref().filter(|u| u.has_update) {
            let label = format!("UPDATE v{}", upd.latest_version);
            left = left.child(
                div()
                    .id("update-available-badge")
                    .role(Role::Button)
                    .aria_label(label.clone())
                    .cursor_pointer()
                    .h(px(28.0))
                    .px(px(12.0))
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .bg(rgba(0x00F5FF22))
                    .border_1()
                    .border_color(rgba(0x00F5FFAA))
                    .hover(|s| s.bg(rgba(0x00F5FF38)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.open_update_release(cx);
                    }))
                    .child(
                        svg()
                            .path("icons/download.svg")
                            .size(px(12.0))
                            .text_color(rgb(colors::ACCENT_CYAN)),
                    )
                    .child(
                        div()
                            .font_family(theme::display())
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(colors::INK_WHITE))
                            .child(label),
                    )
                    .child(
                        svg()
                            .path("icons/arrow-up-right.svg")
                            .size(px(11.0))
                            .text_color(rgb(colors::ACCENT_CYAN)),
                    ),
            );
        }
        if let Some((_task, detail, pct)) = &self.active_task {
            let pct_txt = pct.map(|p| format!("{p:.0}%  ")).unwrap_or_default();
            left = left.child(
                div()
                    .font_family(theme::mono())
                    .text_size(px(12.0))
                    .text_color(rgb(colors::INK_WHITE))
                    .child(format!("{pct_txt}{detail}")),
            );
        } else if let Some(toast) = &self.toast {
            left = left.child(
                div()
                    .font_family(theme::body())
                    .text_size(px(12.5))
                    .text_color(rgb(if toast.ok {
                        colors::INK_SOFT
                    } else {
                        colors::DANGER_RED
                    }))
                    .child(toast.text.clone()),
            );
        }

        // Right: contextual GTA VI button prompts
        let mut prompts = div().flex().items_center().gap(px(20.0));

        if self.show_setup {
            prompts = prompts
                .child(widgets::gta_prompt("pr-setup-prev", "PREV", "Q").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.step_setup(-1, cx);
                    },
                )))
                .child(widgets::gta_prompt("pr-setup-next", "NEXT", "E").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.step_setup(1, cx);
                    },
                )));
            if self.setup_draft.step == setup::SetupStep::Done {
                prompts = prompts.child(
                    widgets::gta_prompt("pr-enter-setup", "ENTER", "ENTER").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.enter_launcher_after_setup(Tab::Play, cx);
                        },
                    )),
                );
            } else {
                prompts = prompts.child(
                    widgets::gta_prompt("pr-skip-setup", "SKIP", "ESC").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.skip_setup(cx);
                        },
                    )),
                );
            }
        } else if self.options_state.is_some() {
            prompts = prompts
                .child(widgets::gta_prompt("pr-save", "SAVE", "S").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.save_options_drawer(cx);
                    },
                )))
                .child(widgets::gta_prompt("pr-back", "BACK", "ESC").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.options_state = None;
                        cx.notify();
                    },
                )));
        } else if self.console_open {
            if let Some(snap) = ocean_services::console::snapshot() {
                if snap.running {
                    let pid = snap.port_id;
                    prompts = prompts.child(widgets::gta_prompt("pr-stop", "STOP", "X").on_click(
                        cx.listener(move |this, _, _, cx| {
                            this.stop_port(pid.clone(), cx);
                        }),
                    ));
                }
            }
            prompts = prompts
                .child(
                    widgets::gta_prompt("pr-analyze", "ANALYZE", "A").on_click(cx.listener(
                        |this, _, _, cx| {
                            this.analyze_current_log(cx);
                        },
                    )),
                )
                .child(widgets::gta_prompt("pr-back", "BACK", "ESC").on_click(cx.listener(
                    |this, _, _, cx| {
                        this.console_open = false;
                        cx.notify();
                    },
                )));
        } else {
            match self.active_tab {
                Tab::Play => {
                    if let Some(row) = self.active_port_row().cloned()
                        && row.installed
                    {
                        prompts = prompts.child(
                            widgets::gta_prompt("pr-shortcut", "SHORTCUT", "S").on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.create_port_shortcut(
                                        row.id.clone(),
                                        row.name.clone(),
                                        cx,
                                    );
                                }),
                            ),
                        );
                    }
                    prompts = prompts
                        .child(widgets::gta_prompt("pr-wall", "WALLPAPER", "W").on_click(
                            cx.listener(|this, _, _, cx| this.cycle_wallpaper(cx)),
                        ))
                        .child(widgets::gta_prompt("pr-opt", "OPTIONS", "O").on_click(
                            cx.listener(|this, _, _, cx| {
                                if let Some(row) = this.active_port_row().cloned() {
                                    if row.installed {
                                        this.open_options_drawer(&row.id, cx);
                                    }
                                }
                            }),
                        ))
                        .child(widgets::gta_prompt("pr-con", "CONSOLE", "C").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.console_open = true;
                                cx.notify();
                            }),
                        ));
                }
                Tab::Ports => {
                    prompts = prompts
                        .child(widgets::gta_prompt("pr-ref", "REFRESH", "R").on_click(
                            cx.listener(|this, _, _, cx| this.refresh_catalogue(cx)),
                        ))
                        .child(widgets::gta_prompt("pr-back", "BACK", "ESC").on_click(
                            cx.listener(|this, _, _, cx| this.select_tab(Tab::Play, cx)),
                        ));
                }
                Tab::Settings => {
                    prompts = prompts
                        .child(widgets::gta_prompt("pr-ref", "CHECK TOOLS", "R").on_click(
                            cx.listener(|this, _, _, cx| this.check_deps(cx)),
                        ))
                        .child(widgets::gta_prompt("pr-back", "BACK", "ESC").on_click(
                            cx.listener(|this, _, _, cx| this.select_tab(Tab::Play, cx)),
                        ));
                }
                Tab::Gallery => {
                    prompts = prompts
                        .child(
                            widgets::gta_prompt("pr-exp", "EXPORT", "X").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.export_selected_photo(cx);
                                },
                            )),
                        )
                        .child(widgets::gta_prompt("pr-ref", "REFRESH", "R").on_click(
                            cx.listener(|this, _, _, cx| {
                                this.reload_gallery_async(cx);
                            }),
                        ))
                        .child(widgets::gta_prompt("pr-back", "BACK", "ESC").on_click(
                            cx.listener(|this, _, _, cx| this.select_tab(Tab::Play, cx)),
                        ));
                }
                Tab::Sessions | Tab::Saves => {
                    if self.active_tab == Tab::Sessions && self.sessions.reports.len() >= 2 {
                        prompts = prompts.child(
                            widgets::gta_prompt("pr-base", "BASELINE", "B").on_click(cx.listener(
                                |this, _, _, cx| {
                                    pages::sessions::handle_key(this, "b", cx);
                                },
                            )),
                        );
                    }
                    prompts = prompts
                        .child(widgets::gta_prompt("pr-ref", "REFRESH", "R").on_click(
                            cx.listener(|this, _, _, cx| {
                                if this.active_tab == Tab::Saves {
                                    this.reload_saves();
                                } else {
                                    this.reload_state(
                                        ocean_services::progress::RefreshKind::Sessions,
                                    );
                                }
                                cx.notify();
                            }),
                        ))
                        .child(widgets::gta_prompt("pr-back", "BACK", "ESC").on_click(
                            cx.listener(|this, _, _, cx| this.select_tab(Tab::Play, cx)),
                        ));
                }
            }
        }

        div()
            .w_full()
            .px(px(48.0))
            .py(px(20.0))
            .flex()
            .items_center()
            .justify_between()
            .child(left)
            .child(prompts)
            .into_any_element()
    }

    fn render_confirm(&self, dialog: &ConfirmDialog, cx: &mut Context<Self>) -> AnyElement {
        div()
            .id("confirm-backdrop")
            .role(Role::Dialog)
            .absolute()
            .inset_0()
            .bg(rgba(colors::BACKDROP_DIM))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.confirm = None;
                cx.notify();
            }))
            .child(
                div()
                    .id("confirm-card")
                    .w(px(460.0))
                    .p(px(28.0))
                    .bg(rgba(colors::DIALOG_BG))
                    .border_1()
                    .border_color(rgba(colors::HAIRLINE_STRONG))
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .on_click(|_, _, _| {})
                    .child(widgets::gta_detail_header(dialog.title.to_uppercase()))
                    .child(widgets::gta_detail_body(dialog.body.clone()))
                    .child(
                        div()
                            .pt(px(8.0))
                            .flex()
                            .justify_end()
                            .gap(px(10.0))
                            .child(
                                widgets::gta_action_button("confirm-cancel", "CANCEL", false, false)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm = None;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                widgets::gta_action_button(
                                    "confirm-ok",
                                    dialog.confirm_label.to_uppercase(),
                                    !dialog.danger,
                                    dialog.danger,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.execute_confirm(cx);
                                })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn render_intro(&self, cx: &mut Context<Self>) -> AnyElement {
        let fading_out = self.intro_phase == IntroPhase::FadeOut;
        let lockup = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .font_family(theme::display())
                    .text_size(px(46.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(colors::INK_WHITE))
                    .child("OCEAN")
                    .with_animation(
                        "intro-title",
                        Animation::new(Duration::from_millis(460))
                            .with_easing(ease_out_quint())
                            .with_max_fps(60.0),
                        |el, t| el.mt(px(10.0 * (1.0 - t))).opacity(t),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .font_family(theme::display())
                    .text_size(px(13.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(rgb(colors::INK_SOFT))
                    .child("LAUNCHER")
                    .child(
                        div()
                            .font_family(theme::mono())
                            .text_size(px(11.0))
                            .text_color(rgb(colors::INK_MUTED))
                            .child(concat!("v", env!("CARGO_PKG_VERSION"))),
                    )
                    .with_animation(
                        "intro-sub",
                        Animation::new(Duration::from_millis(520))
                            .with_easing(ease_out_quint())
                            .with_max_fps(60.0),
                        |el, t| el.opacity(t),
                    ),
            );

        let overlay = div()
            .id("startup-intro")
            .absolute()
            .inset_0()
            .cursor_pointer()
            .bg(rgba(0x12061AF0))
            .flex()
            .items_center()
            .justify_center()
            .on_click(cx.listener(|this, _, _, cx| {
                this.intro_phase = IntroPhase::Done;
                cx.notify();
            }))
            .child(lockup);

        if fading_out {
            overlay
                .with_animation(
                    "intro-fadeout",
                    Animation::new(Duration::from_millis(360))
                        .with_easing(ease_out_quint())
                        .with_max_fps(60.0),
                    |el, t| el.opacity(1.0 - t),
                )
                .into_any_element()
        } else {
            overlay.into_any_element()
        }
    }
}

impl Render for OceanApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.started_bg {
            self.started_bg = true;
            self.start_event_pump(cx);
            self.ensure_wallpaper_loaded(self.wallpaper_idx, cx);
            if self.wallpapers.len() > 1 {
                let next_idx = (self.wallpaper_idx + 1) % self.wallpapers.len();
                self.ensure_wallpaper_loaded(next_idx, cx);
            }
            if self.wallpapers.len() < ocean_services::wallpapers::SOURCES.len() {
                self.fetch_wallpapers_async(false, false, cx);
            }
            self.check_deps_async(false, cx);
            if self.snapshot.settings.boolean("checkOnStart", true) {
                self.check_app_update_async(false, cx);
            }
            if self.ports.rows.is_empty() {
                self.refresh_catalogue(cx);
            }
            if self.intro_phase == IntroPhase::Reveal {
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(700))
                        .await;
                    let keep = this
                        .update(cx, |app, cx| {
                            if app.intro_phase == IntroPhase::Reveal {
                                app.intro_phase = IntroPhase::FadeOut;
                                cx.notify();
                                true
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false);
                    if !keep {
                        return;
                    }
                    cx.background_executor()
                        .timer(Duration::from_millis(380))
                        .await;
                    let _ = this.update(cx, |app, cx| {
                        if app.intro_phase != IntroPhase::Done {
                            app.intro_phase = IntroPhase::Done;
                            cx.notify();
                        }
                    });
                })
                .detach();
            }
        }

        let reduce_motion = self.snapshot.settings.reduce_motion();
        let is_blurred = self.show_setup
            || self.active_tab != Tab::Play
            || self.options_state.is_some()
            || self.console_open;
        if self.last_tab != self.active_tab {
            self.last_tab = self.active_tab;
            self.page_seq = self.page_seq.wrapping_add(1);
        }
        if self.last_blurred != is_blurred {
            self.last_blurred = is_blurred;
            self.blur_seq = self.blur_seq.wrapping_add(1);
        }

        // Layer 0: Full-bleed HD GTA VI wallpaper (sharp on PLAY, blurred + Vice-plum on menus)
        let mut root = div()
            .relative()
            .size_full()
            .bg(rgb(colors::VICE_PLUM_DEEP))
            .text_color(rgb(colors::INK_WHITE))
            .font_family(theme::body())
            .text_size(px(14.0))
            .overflow_hidden();

        if let Some((sharp_img, blur_img, play_blur_img)) =
            self.decoded_wallpapers.get(&self.wallpaper_idx).cloned()
        {
            if is_blurred {
                // Render ONLY the pre-decoded 960x540 Vice-plum blur texture (no hidden 1080p layer underneath).
                let blur_layer = div()
                    .absolute()
                    .inset_0()
                    .child(img(blur_img).size_full().object_fit(ObjectFit::Cover))
                    .child(div().absolute().inset_0().bg(rgba(colors::MENU_VEIL)));
                if reduce_motion {
                    root = root.child(blur_layer);
                } else {
                    root = root.child(blur_layer.with_animation(
                        SharedString::from(format!("blur-{}", self.blur_seq)),
                        Animation::new(Duration::from_millis(110)).with_easing(ease_out_quint()),
                        |el, t| el.opacity(0.7 + 0.3 * t),
                    ));
                }
            } else {
                // Crisp pre-decoded 1080p artwork + seamless blurred-black bottom gradient on PLAY.
                let mut sharp_layer = div()
                    .absolute()
                    .inset_0()
                    .child(img(sharp_img).size_full().object_fit(ObjectFit::Cover));
                if let Some(pb) = &play_blur_img {
                    sharp_layer = sharp_layer.child(
                        div()
                            .absolute()
                            .inset_0()
                            .child(img(pb.clone()).size_full().object_fit(ObjectFit::Cover)),
                    );
                }
                if reduce_motion {
                    root = root.child(sharp_layer);
                } else {
                    root = root.child(sharp_layer.with_animation(
                        SharedString::from(format!("wall-{}", self.wallpaper_seq)),
                        Animation::new(Duration::from_millis(110)).with_easing(ease_out_quint()),
                        |el, t| el.opacity(0.75 + 0.25 * t),
                    ));
                }
                // Subtle top scrim behind tabs on PLAY; bottom falls back only if play_blur PNG is absent.
                root = root.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .h(px(120.0))
                        .bg(linear_gradient(
                            180.0,
                            linear_color_stop(rgba(colors::SCRIM_TOP), 0.0),
                            linear_color_stop(rgba(colors::SCRIM_NONE), 1.0),
                        )),
                );
                if play_blur_img.is_none() {
                    root = root.child(
                        div()
                            .absolute()
                            .bottom_0()
                            .left_0()
                            .right_0()
                            .h(px(220.0))
                            .bg(linear_gradient(
                                0.0,
                                linear_color_stop(rgba(colors::SCRIM_BOTTOM), 0.0),
                                linear_color_stop(rgba(colors::SCRIM_NONE), 1.0),
                            )),
                    );
                }
            }
        }

        // Foreground UI stack
        let content: AnyElement = if self.show_setup {
            setup::render(self, cx)
        } else if let Some(opt) = &self.options_state {
            options::render(self, opt, cx)
        } else if self.console_open {
            console::render(self, cx)
        } else {
            match self.active_tab {
                Tab::Play => pages::play::render(self, cx),
                Tab::Ports => pages::ports::render(self, cx),
                Tab::Sessions => pages::sessions::render(self, cx),
                Tab::Saves => pages::saves::render(self, cx),
                Tab::Gallery => pages::gallery::render(self, cx),
                Tab::Settings => pages::settings::render(self, cx),
            }
        };

        let animated_content: AnyElement = if reduce_motion {
            div().size_full().child(content).into_any_element()
        } else {
            div()
                .size_full()
                .child(content)
                .with_animation(
                    SharedString::from(format!(
                        "view-{}-{}-{}-{}-{}-{}",
                        self.active_tab.id(),
                        self.show_setup as u8,
                        self.setup_draft.step as u8,
                        self.options_state.is_some() as u8,
                        self.console_open as u8,
                        self.page_seq
                    )),
                    Animation::new(Duration::from_millis(110))
                        .with_easing(ease_out_quint())
                        .with_max_fps(60.0),
                    |el, t| el.opacity(t),
                )
                .into_any_element()
        };

        root = root.child(
            div()
                .relative()
                .size_full()
                .flex()
                .flex_col()
                .child(self.render_top_nav(window, cx))
                .child(div().flex_1().min_h(px(0.0)).child(animated_content))
                .child(self.render_bottom_bar(cx)),
        );

        if let Some(dialog) = &self.confirm {
            root = root.child(self.render_confirm(dialog, cx));
        }

        if self.intro_phase != IntroPhase::Done {
            root = root.child(self.render_intro(cx));
        }

        root.track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                this.handle_key(ev, window, cx);
            }))
    }
}
