//! Runtime services for OceanLauncher. No UI types live here.

pub mod assets;
pub mod catalog;
pub mod catalogue_sync;
pub mod console;
pub mod deps;
mod error;
pub mod gallery;
pub mod install;
pub mod ini_editor;
pub mod log_analyzer;
pub mod net;
pub mod option_menu;
pub mod ports;
pub mod presets;
pub mod progress;
pub mod repo_info;
pub mod runtimes;
pub mod save_editor;
pub mod save_manager;
pub mod saves_ops;
pub mod score;
pub mod selftest;
pub mod sessions;
pub mod shortcuts;
pub mod startup;
pub mod store;
pub mod updates;
pub mod wallpapers;

pub use error::ServiceError;
