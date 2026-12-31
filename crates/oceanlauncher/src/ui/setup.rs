//! First-Run Setup wizard — tabbed GTA VI frosted Vice-plum layout:
//! WELCOME -> GAME FOLDER -> PORTS FOLDER -> VERIFY -> READY
//! Strictly 0px sharp geometry, 1px hairlines, and zero boxed cards.

use std::path::Path;

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, FontWeight, Stateful, div, px, rgb, rgba};

use super::app::OceanApp;
use super::state::Tab;
use super::theme::{self, colors};
use super::widgets;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SetupStep {
    #[default]
    Welcome,
    GameFolder,
    PortsFolder,
    Verify,
    Done,
}

impl SetupStep {
    pub const ALL: [SetupStep; 5] = [
        SetupStep::Welcome,
        SetupStep::GameFolder,
        SetupStep::PortsFolder,
        SetupStep::Verify,
        SetupStep::Done,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SetupStep::Welcome => "welcome",
            SetupStep::GameFolder => "game",
            SetupStep::PortsFolder => "ports",
            SetupStep::Verify => "verify",
            SetupStep::Done => "ready",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SetupStep::Welcome => "WELCOME",
            SetupStep::GameFolder => "GAME FOLDER",
            SetupStep::PortsFolder => "PORTS FOLDER",
            SetupStep::Verify => "VERIFY",
            SetupStep::Done => "READY",
        }
    }

    pub fn index(self) -> usize {
        match self {
            SetupStep::Welcome => 0,
            SetupStep::GameFolder => 1,
            SetupStep::PortsFolder => 2,
            SetupStep::Verify => 3,
            SetupStep::Done => 4,
        }
    }

    pub fn prev(self) -> Self {
        Self::ALL[self.index().saturating_sub(1)]
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1).min(Self::ALL.len() - 1)]
    }
}

fn step_eyebrow(step: SetupStep, subtitle: &'static str) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().size(px(6.0)).bg(rgb(colors::ACCENT_CYAN)))
        .child(
            div()
                .font_family(theme::display())
                .text_size(px(12.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::ACCENT_CYAN))
                .child(format!("0{} / 05  ·  {subtitle}", step.index() + 1)),
        )
        .into_any_element()
}

fn step_title(text: &'static str) -> AnyElement {
    div()
        .font_family(theme::display())
        .text_size(px(32.0))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(colors::INK_WHITE))
        .child(text)
        .into_any_element()
}

fn overview_row(index: &'static str, title: &'static str, desc: &'static str) -> AnyElement {
    div()
        .w_full()
        .py(px(14.0))
        .border_t_1()
        .border_color(rgba(colors::HAIRLINE))
        .flex()
        .items_start()
        .gap(px(18.0))
        .child(
            div()
                .w(px(28.0))
                .flex_none()
                .font_family(theme::mono())
                .text_size(px(13.0))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(colors::ACCENT_CYAN))
                .child(index),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(3.0))
                .child(
                    div()
                        .font_family(theme::display())
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(colors::INK_WHITE))
                        .child(title),
                )
                .child(
                    div()
                        .font_family(theme::body())
                        .text_size(px(13.0))
                        .text_color(rgb(colors::INK_SOFT))
                        .child(desc),
                ),
        )
        .into_any_element()
}

struct SetupDerived {
    has_game: bool,
    game_valid: bool,
    game_exe_found: bool,
    custom_ports: bool,
    resolved_ports: String,
    existing_ports: Vec<String>,
    game_badge: (&'static str, u32),
    ports_badge: (&'static str, u32),
}

fn derive(app: &OceanApp) -> SetupDerived {
    let draft = &app.setup_draft;
    let has_game = !draft.game_folder.trim().is_empty();
    let game_valid = has_game && Path::new(draft.game_folder.trim()).is_dir();
    let game_exe_found = game_valid
        && ocean_services::ports::folder_has_game_exe(Path::new(draft.game_folder.trim()));

    let custom_ports = !draft.ports_folder.trim().is_empty();
    let resolved_ports = if custom_ports {
        draft.ports_folder.trim().to_owned()
    } else {
        let mut temp_settings = app.snapshot.settings.clone();
        if has_game {
            temp_settings.set(
                "gameFolder",
                serde_json::Value::String(draft.game_folder.trim().to_owned()),
            );
        }
        temp_settings.set("workspaceRoot", serde_json::Value::Null);
        ocean_services::ports::workspace_path(&app.snapshot.local_root, &temp_settings)
            .display()
            .to_string()
    };

    let existing_ports = if draft.error.is_none() {
        ocean_services::ports::installed_port_ids(Path::new(&resolved_ports))
    } else {
        Vec::new()
    };

    let game_badge = if game_exe_found {
        ("READY", colors::OK_MINT)
    } else if game_valid {
        ("SELECTED", colors::ACCENT_CYAN)
    } else {
        ("NOT SET", colors::WARN_AMBER)
    };

    let ports_badge = if draft.error.is_some() {
        ("INVALID", colors::DANGER_RED)
    } else if custom_ports {
        ("CUSTOM", colors::ACCENT_CYAN)
    } else {
        ("DEFAULT", colors::OK_MINT)
    };

    SetupDerived {
        has_game,
        game_valid,
        game_exe_found,
        custom_ports,
        resolved_ports,
        existing_ports,
        game_badge,
        ports_badge,
    }
}

fn format_ports_summary(ports: &[String]) -> String {
    if ports.is_empty() {
        return "No existing ports found here yet.".to_owned();
    }
    let preview = if ports.len() <= 4 {
        ports.join(", ")
    } else {
        format!("{}, +{} more", ports[..4].join(", "), ports.len() - 4)
    };
    format!("{} existing port(s) detected: {preview}", ports.len())
}

fn render_welcome(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let draft = &app.setup_draft;
    div()
        .w_full()
        .max_w(px(760.0))
        .flex()
        .flex_col()
        .gap(px(22.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(step_eyebrow(SetupStep::Welcome, "OCEANLAUNCHER"))
                .child(step_title("WELCOME TO OCEANLAUNCHER"))
                .child(widgets::gta_detail_body(
                    "Set up your folders in a quick guided pass. You can change everything later in Settings.",
                )),
        )
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .child(overview_row(
                    "01",
                    "GAME FOLDER",
                    "Point OceanLauncher at your extracted GTA VI directory. Your game files stay untouched.",
                ))
                .child(overview_row(
                    "02",
                    "PORTS FOLDER",
                    "Pick where compatibility ports, runtime DLLs, shader caches, and logs live.",
                ))
                .child(
                    div()
                        .w_full()
                        .border_b_1()
                        .border_color(rgba(colors::HAIRLINE))
                        .child(overview_row(
                            "03",
                            "VERIFY & LAUNCH",
                            "Review your selections, detect any existing ports, and enter the launcher.",
                        )),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(widgets::gta_detail_header("DETECTED HARDWARE"))
                .child(
                    div()
                        .font_family(theme::mono())
                        .text_size(px(12.0))
                        .text_color(rgb(colors::INK_SOFT))
                        .child(draft.rig_summary.clone()),
                ),
        )
        .child(
            div()
                .pt(px(8.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    widgets::gta_action_button("setup-start", "GET STARTED", true, false)
                        .h(px(40.0))
                        .px(px(28.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_setup_step(SetupStep::GameFolder, cx);
                        })),
                )
                .child(
                    widgets::gta_action_button("setup-skip", "SKIP FOR NOW", false, false)
                        .h(px(40.0))
                        .px(px(20.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.skip_setup(cx);
                        })),
                ),
        )
        .into_any_element()
}

fn render_game_folder(
    app: &OceanApp,
    d: &SetupDerived,
    cx: &mut Context<OceanApp>,
) -> AnyElement {
    let draft = &app.setup_draft;
    let left_col = div()
        .w(px(540.0))
        .min_w(px(380.0))
        .max_w(px(580.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(step_eyebrow(SetupStep::GameFolder, "GAME LOCATION"))
                .child(step_title("SELECT GAME FOLDER")),
        )
        .child(
            div()
                .pt(px(16.0))
                .border_t_1()
                .border_color(rgba(colors::HAIRLINE))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(theme::display())
                                .text_size(px(12.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(colors::INK_WHITE))
                                .child("CURRENT PATH"),
                        )
                        .child(
                            div()
                                .font_family(theme::display())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(d.game_badge.1))
                                .child(d.game_badge.0),
                        ),
                )
                .child(
                    div()
                        .font_family(theme::mono())
                        .text_size(px(12.5))
                        .text_color(rgb(if d.has_game {
                            colors::INK_WHITE
                        } else {
                            colors::INK_MUTED
                        }))
                        .child(if d.has_game {
                            draft.game_folder.clone()
                        } else {
                            "No folder selected yet".to_owned()
                        }),
                )
                .when(d.game_exe_found, |el| {
                    el.child(
                        div()
                            .font_family(theme::body())
                            .text_size(px(12.5))
                            .text_color(rgb(colors::OK_MINT))
                            .child("Game executable detected inside this folder."),
                    )
                })
                .when(d.has_game && !d.game_valid, |el| {
                    el.child(
                        div()
                            .font_family(theme::body())
                            .text_size(px(12.5))
                            .text_color(rgb(colors::WARN_AMBER))
                            .child("Selected path does not currently exist on disk."),
                    )
                })
                .child(
                    div()
                        .pt(px(6.0))
                        .flex()
                        .flex_wrap()
                        .gap(px(10.0))
                        .child(
                            widgets::gta_action_button(
                                "setup-pick-game",
                                if d.has_game {
                                    "CHANGE GAME FOLDER"
                                } else {
                                    "CHOOSE GAME FOLDER"
                                },
                                true,
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_setup_game_folder(cx);
                            })),
                        )
                        .when(d.has_game, |el| {
                            el.child(
                                widgets::gta_action_button("setup-clear-game", "CLEAR", false, false)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.clear_setup_game_folder(cx);
                                    })),
                            )
                        }),
                ),
        )
        .child(
            div()
                .pt(px(16.0))
                .border_t_1()
                .border_color(rgba(colors::HAIRLINE))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    widgets::gta_action_button("setup-game-back", "BACK", false, false)
                        .h(px(40.0))
                        .px(px(22.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_setup_step(SetupStep::Welcome, cx);
                        })),
                )
                .child(
                    widgets::gta_action_button(
                        "setup-game-next",
                        "NEXT: PORTS FOLDER",
                        true,
                        false,
                    )
                    .h(px(40.0))
                    .px(px(24.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_setup_step(SetupStep::PortsFolder, cx);
                    })),
                ),
        );

    let right_col = div()
        .flex_1()
        .min_w(px(280.0))
        .max_w(px(460.0))
        .pt(px(46.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(widgets::gta_detail_header("ABOUT YOUR GAME FOLDER"))
        .child(widgets::gta_detail_body(
            "Choose the root folder that contains your extracted GTA VI files and game executable. OceanLauncher never modifies or overwrites files inside it.",
        ))
        .child(widgets::gta_detail_body(
            "You can skip selecting this now and point to it later from Settings.",
        ));

    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(64.0))
        .child(left_col)
        .child(right_col)
        .into_any_element()
}

fn render_ports_folder(
    app: &OceanApp,
    d: &SetupDerived,
    cx: &mut Context<OceanApp>,
) -> AnyElement {
    let draft = &app.setup_draft;
    let ports_summary = format_ports_summary(&d.existing_ports);

    let left_col = div()
        .w(px(540.0))
        .min_w(px(380.0))
        .max_w(px(580.0))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(18.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(step_eyebrow(SetupStep::PortsFolder, "WORKSPACE"))
                .child(step_title("SELECT PORTS FOLDER")),
        )
        .child(
            div()
                .pt(px(16.0))
                .border_t_1()
                .border_color(rgba(colors::HAIRLINE))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .font_family(theme::display())
                                .text_size(px(12.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(colors::INK_WHITE))
                                .child("INSTALL WORKSPACE"),
                        )
                        .child(
                            div()
                                .font_family(theme::display())
                                .text_size(px(11.5))
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(d.ports_badge.1))
                                .child(d.ports_badge.0),
                        ),
                )
                .child(
                    div()
                        .font_family(theme::mono())
                        .text_size(px(12.5))
                        .text_color(rgb(colors::INK_WHITE))
                        .child(d.resolved_ports.clone()),
                )
                .when_some(draft.error.clone(), |el, err| {
                    el.child(
                        div()
                            .font_family(theme::body())
                            .text_size(px(12.5))
                            .text_color(rgb(colors::DANGER_RED))
                            .child(err),
                    )
                })
                .when(draft.error.is_none(), |el| {
                    el.child(
                        div()
                            .font_family(theme::body())
                            .text_size(px(12.5))
                            .text_color(rgb(if d.existing_ports.is_empty() {
                                colors::INK_SOFT
                            } else {
                                colors::OK_MINT
                            }))
                            .child(ports_summary),
                    )
                })
                .child(
                    div()
                        .pt(px(6.0))
                        .flex()
                        .flex_wrap()
                        .gap(px(10.0))
                        .child(
                            widgets::gta_action_button(
                                "setup-pick-ports",
                                "CHOOSE PORTS FOLDER",
                                true,
                                false,
                            )
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.pick_setup_ports_folder(cx);
                            })),
                        )
                        .when(d.custom_ports, |el| {
                            el.child(
                                widgets::gta_action_button(
                                    "setup-reset-ports",
                                    "USE DEFAULT",
                                    false,
                                    false,
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.reset_setup_ports_folder(cx);
                                })),
                            )
                        }),
                ),
        )
        .child(
            div()
                .pt(px(16.0))
                .border_t_1()
                .border_color(rgba(colors::HAIRLINE))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    widgets::gta_action_button("setup-ports-back", "BACK", false, false)
                        .h(px(40.0))
                        .px(px(22.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_setup_step(SetupStep::GameFolder, cx);
                        })),
                )
                .child(
                    widgets::gta_action_button("setup-ports-next", "NEXT: VERIFY", true, false)
                        .h(px(40.0))
                        .px(px(24.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_setup_step(SetupStep::Verify, cx);
                        })),
                ),
        );

    let right_col = div()
        .flex_1()
        .min_w(px(280.0))
        .max_w(px(460.0))
        .pt(px(46.0))
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(widgets::gta_detail_header("WHERE PORTS LIVE"))
        .child(widgets::gta_detail_body(
            "Every compatibility port, runtime DLL, shader cache, and launch log stays isolated inside this workspace folder.",
        ))
        .child(widgets::gta_detail_body(
            "If you already have installed ports in a folder, pick it here and OceanLauncher will recognize them automatically.",
        ));

    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(64.0))
        .child(left_col)
        .child(right_col)
        .into_any_element()
}

fn verify_row(
    id: &'static str,
    label: &'static str,
    badge: &'static str,
    badge_color: u32,
    value: String,
    note: Option<String>,
    editable: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .py(px(16.0))
        .border_t_1()
        .border_color(rgba(colors::HAIRLINE))
        .when(editable, |el| {
            el.cursor_pointer()
                .hover(|s| s.bg(rgba(colors::TAB_INACTIVE_BG)))
        })
        .px(px(8.0))
        .flex()
        .items_start()
        .justify_between()
        .gap(px(20.0))
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .flex()
                .flex_col()
                .gap(px(5.0))
                .child(
                    div()
                        .font_family(theme::display())
                        .text_size(px(12.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(colors::INK_WHITE))
                        .child(label),
                )
                .child(
                    div()
                        .font_family(theme::mono())
                        .text_size(px(12.5))
                        .text_color(rgb(colors::INK_SOFT))
                        .child(value),
                )
                .when_some(note, |el, n| {
                    el.child(
                        div()
                            .font_family(theme::body())
                            .text_size(px(12.0))
                            .text_color(rgb(colors::INK_MUTED))
                            .child(n),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .font_family(theme::display())
                        .text_size(px(11.5))
                        .font_weight(FontWeight::BOLD)
                        .text_color(rgb(badge_color))
                        .child(badge),
                )
                .when(editable, |el| {
                    el.child(
                        div()
                            .font_family(theme::display())
                            .text_size(px(11.5))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(colors::INK_WHITE))
                            .child("EDIT"),
                    )
                }),
        )
}

fn render_verify(app: &OceanApp, d: &SetupDerived, cx: &mut Context<OceanApp>) -> AnyElement {
    let draft = &app.setup_draft;
    let game_value = if d.has_game {
        draft.game_folder.clone()
    } else {
        "Not set (you can add this later in Settings)".to_owned()
    };
    let game_note = if d.game_exe_found {
        Some("Game executable detected.".to_owned())
    } else if d.has_game && !d.game_valid {
        Some("Path does not currently exist on disk.".to_owned())
    } else {
        None
    };

    div()
        .w_full()
        .max_w(px(780.0))
        .flex()
        .flex_col()
        .gap(px(20.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(step_eyebrow(SetupStep::Verify, "REVIEW"))
                .child(step_title("VERIFY YOUR SETUP"))
                .child(widgets::gta_detail_body(
                    "Click any row below to edit before saving.",
                )),
        )
        .child(
            div()
                .w_full()
                .border_b_1()
                .border_color(rgba(colors::HAIRLINE))
                .flex()
                .flex_col()
                .child(
                    verify_row(
                        "setup-verify-game",
                        "GAME FOLDER",
                        d.game_badge.0,
                        d.game_badge.1,
                        game_value,
                        game_note,
                        true,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_setup_step(SetupStep::GameFolder, cx);
                    })),
                )
                .child(
                    verify_row(
                        "setup-verify-ports",
                        "PORTS FOLDER",
                        d.ports_badge.0,
                        d.ports_badge.1,
                        d.resolved_ports.clone(),
                        Some(format_ports_summary(&d.existing_ports)),
                        true,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.set_setup_step(SetupStep::PortsFolder, cx);
                    })),
                )
                .child(verify_row(
                    "setup-verify-hw",
                    "DETECTED HARDWARE",
                    "OK",
                    colors::OK_MINT,
                    draft.rig_summary.clone(),
                    None,
                    false,
                )),
        )
        .when_some(draft.error.clone(), |el, err| {
            el.child(
                div()
                    .font_family(theme::body())
                    .text_size(px(13.0))
                    .text_color(rgb(colors::DANGER_RED))
                    .child(err),
            )
        })
        .child(
            div()
                .pt(px(6.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    widgets::gta_action_button("setup-verify-back", "BACK", false, false)
                        .h(px(40.0))
                        .px(px(22.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.set_setup_step(SetupStep::PortsFolder, cx);
                        })),
                )
                .child(
                    widgets::gta_action_button(
                        "setup-confirm-save",
                        "CONFIRM & SAVE",
                        true,
                        false,
                    )
                    .h(px(40.0))
                    .px(px(28.0))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.commit_setup_and_advance(cx);
                    })),
                ),
        )
        .into_any_element()
}

fn render_done(app: &OceanApp, d: &SetupDerived, cx: &mut Context<OceanApp>) -> AnyElement {
    let draft = &app.setup_draft;
    let game_value = if d.has_game {
        draft.game_folder.clone()
    } else {
        "Not set yet".to_owned()
    };
    let installed_count = app.ports.rows.iter().filter(|r| r.installed).count();

    div()
        .w_full()
        .max_w(px(760.0))
        .flex()
        .flex_col()
        .gap(px(22.0))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(step_eyebrow(SetupStep::Done, "COMPLETE"))
                .child(step_title("YOU'RE ALL SET"))
                .child(widgets::gta_detail_body(
                    "Welcome to OceanLauncher. Your folders are saved and ready to go.",
                )),
        )
        .child(
            div()
                .w_full()
                .border_b_1()
                .border_color(rgba(colors::HAIRLINE))
                .flex()
                .flex_col()
                .child(verify_row(
                    "setup-done-game",
                    "GAME FOLDER",
                    d.game_badge.0,
                    d.game_badge.1,
                    game_value,
                    None,
                    false,
                ))
                .child(verify_row(
                    "setup-done-ports",
                    "PORTS FOLDER",
                    d.ports_badge.0,
                    d.ports_badge.1,
                    d.resolved_ports.clone(),
                    Some(format!("{installed_count} installed port(s) ready")),
                    false,
                )),
        )
        .child(
            div()
                .pt(px(8.0))
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(
                    widgets::gta_action_button("setup-enter-play", "ENTER LAUNCHER", true, false)
                        .h(px(40.0))
                        .px(px(28.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.enter_launcher_after_setup(Tab::Play, cx);
                        })),
                )
                .child(
                    widgets::gta_action_button("setup-enter-ports", "OPEN PORTS", false, false)
                        .h(px(40.0))
                        .px(px(22.0))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.enter_launcher_after_setup(Tab::Ports, cx);
                        })),
                ),
        )
        .into_any_element()
}

pub fn render(app: &OceanApp, cx: &mut Context<OceanApp>) -> AnyElement {
    let derived = derive(app);
    let body = match app.setup_draft.step {
        SetupStep::Welcome => render_welcome(app, cx),
        SetupStep::GameFolder => render_game_folder(app, &derived, cx),
        SetupStep::PortsFolder => render_ports_folder(app, &derived, cx),
        SetupStep::Verify => render_verify(app, &derived, cx),
        SetupStep::Done => render_done(app, &derived, cx),
    };

    div()
        .w_full()
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w_full()
                .max_w(px(1140.0))
                .px(px(56.0))
                .flex()
                .items_start()
                .child(body),
        )
        .into_any_element()
}
