//! Authentic GTA VI in-game menu tokens — frosted Vice plum-magenta blur, 0px sharp white bars.

use std::sync::OnceLock;

pub mod colors {
    // Typography
    pub const INK_WHITE: u32 = 0xFFFFFF;
    pub const INK_SOFT: u32 = 0xEDE3F2;
    pub const INK_MUTED: u32 = 0xCEB7D8;
    pub const INK_DARK: u32 = 0x160A1D;
    pub const INK_DARK_MUTED: u32 = 0x4A3157;

    // Vice plum / magenta atmosphere (matches real GTA VI pause/settings screen)
    pub const VICE_PLUM_DEEP: u32 = 0x261032;
    pub const VICE_PLUM_MID: u32 = 0x5E2866;
    pub const VICE_MAGENTA: u32 = 0xA44B9A;

    // Semantic accents (used sparingly for live dots / status / FPS graphs)
    pub const ACCENT_CYAN: u32 = 0x3CECE0;
    pub const ACCENT_CORAL: u32 = 0xFF5A92;
    pub const OK_MINT: u32 = 0x4CF2A8;
    pub const WARN_AMBER: u32 = 0xFFBE62;
    pub const DANGER_RED: u32 = 0xFF5470;

    // Translucent 0xRRGGBBAA fills & hairlines
    pub const HAIRLINE: u32 = 0xFFFFFF36;
    pub const HAIRLINE_STRONG: u32 = 0xFFFFFF66;
    pub const TAB_INACTIVE_BG: u32 = 0xFFFFFF24;
    pub const TAB_INACTIVE_HOVER: u32 = 0xFFFFFF3D;
    pub const ROW_HOVER_BG: u32 = 0xFFFFFF16;
    pub const TOGGLE_OFF_BG: u32 = 0xFFFFFF30;
    pub const TOGGLE_ON_BG: u32 = 0xFFFFFFEE;
    pub const SCRIM_TOP: u32 = 0x15081E88;
    pub const SCRIM_BOTTOM: u32 = 0x0E0515B8;
    pub const SCRIM_NONE: u32 = 0x00000000;
    pub const MENU_VEIL: u32 = 0x2B103738;
    pub const DIALOG_BG: u32 = 0x2A1136EC;
    pub const BACKDROP_DIM: u32 = 0x12061BCC;
    pub const KEYCAP_BG: u32 = 0xFFFFFF26;
    pub const WHITE_BAR_EDGE: u32 = 0xFFFFFFD8;
}

static DISPLAY_FONT: OnceLock<String> = OnceLock::new();
static BODY_FONT: OnceLock<String> = OnceLock::new();
static MONO_FONT: OnceLock<String> = OnceLock::new();

pub fn init_fonts(available: &[String]) {
    let has = |needle: &str| available.iter().any(|n| n.eq_ignore_ascii_case(needle));

    let display = if has("Bahnschrift") {
        "Bahnschrift"
    } else if has("Segoe UI Variable Display") {
        "Segoe UI Variable Display"
    } else if has("Segoe UI") {
        "Segoe UI"
    } else {
        ".SystemUIFont"
    };
    let _ = DISPLAY_FONT.set(display.to_owned());

    let body = if has("Segoe UI Variable Text") {
        "Segoe UI Variable Text"
    } else if has("Segoe UI Variable") {
        "Segoe UI Variable"
    } else if has("Segoe UI") {
        "Segoe UI"
    } else {
        ".SystemUIFont"
    };
    let _ = BODY_FONT.set(body.to_owned());

    let mono = if has("Cascadia Mono") {
        "Cascadia Mono"
    } else if has("Consolas") {
        "Consolas"
    } else {
        "monospace"
    };
    let _ = MONO_FONT.set(mono.to_owned());
}

pub fn display() -> &'static str {
    DISPLAY_FONT.get().map(String::as_str).unwrap_or("Bahnschrift")
}

pub fn body() -> &'static str {
    BODY_FONT.get().map(String::as_str).unwrap_or("Segoe UI")
}

pub fn mono() -> &'static str {
    MONO_FONT.get().map(String::as_str).unwrap_or("Cascadia Mono")
}
