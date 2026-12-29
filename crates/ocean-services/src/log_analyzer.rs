//! Plain-English crash and runtime log analyzer for compatibility-layer logs.

use std::fs;
use std::path::{Path, PathBuf};

use ocean_core::settings::Settings;

use crate::store;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FindingSeverity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogFinding {
    pub id: &'static str,
    pub severity: FindingSeverity,
    pub title: &'static str,
    pub detail: String,
    pub fix: &'static str,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogAnalysis {
    pub total_lines: usize,
    pub error_lines: usize,
    pub warn_lines: usize,
    pub findings: Vec<LogFinding>,
}

fn push_unique(findings: &mut Vec<LogFinding>, item: LogFinding) {
    if !findings.iter().any(|f| f.id == item.id) {
        findings.push(item);
    }
}

fn first_snippet(line: &str) -> String {
    let trimmed = line.trim();
    let mut chars = trimmed.chars();
    let out: String = chars.by_ref().take(150).collect();
    if chars.next().is_some() {
        format!("{out}...")
    } else {
        out
    }
}

fn has_nonzero_metric(lower: &str, key: &str) -> bool {
    let Some(pos) = lower.find(key) else {
        return false;
    };
    let rest = &lower[pos + key.len()..];
    let digits: String = rest
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<u64>().is_ok_and(|v| v > 0)
}

/// Scans log lines and an optional process exit code for known failure/warning signatures.
pub fn analyze_log(lines: &[String], exit_code: Option<i64>) -> LogAnalysis {
    let mut error_lines = 0usize;
    let mut warn_lines = 0usize;
    let mut hitch_count = 0usize;
    let mut findings = Vec::new();

    for line in lines {
        let lower = line.to_ascii_lowercase();
        if line.contains("ERROR") || lower.contains("fatal") || lower.contains("panicked at") {
            error_lines += 1;
        }
        if line.contains("WARN") {
            warn_lines += 1;
        }

        if lower.contains("not a value this option takes") || lower.contains("invalid value for") {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "invalid_option_value",
                    severity: FindingSeverity::Warning,
                    title: "INVALID LAUNCH OPTION VALUE",
                    detail: first_snippet(line),
                    fix: "Re-apply a tuning preset in Settings or adjust the option in Port Options.",
                },
            );
        }

        let mentions_upscaler = lower.contains("nvngx_dlss")
            || lower.contains("amd_fidelityfx")
            || lower.contains("libxess")
            || lower.contains("sl.interposer")
            || lower.contains("mfgunlocker");
        let mentions_missing = lower.contains("not found")
            || lower.contains("failed to load")
            || lower.contains("could not open")
            || lower.contains("missing")
            || lower.contains("cannot find");
        if mentions_upscaler && mentions_missing {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "missing_upscaler_dll",
                    severity: FindingSeverity::Error,
                    title: "MISSING UPSCALER OR FG DLL",
                    detail: first_snippet(line),
                    fix: "Open Settings -> RUNTIMES and import the required DLLs for this port.",
                },
            );
        }

        let vram_oom = lower.contains("out of video memory")
            || lower.contains("e_outofmemory")
            || has_nonzero_metric(&lower, "budget_refused_total=")
            || has_nonzero_metric(&lower, "evicted_held=")
            || has_nonzero_metric(&lower, "paging_refused_total=")
            || has_nonzero_metric(&lower, "no_room=");
        if vram_oom {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "vram_exhaustion",
                    severity: FindingSeverity::Warning,
                    title: "VRAM BUDGET PRESSURE",
                    detail: first_snippet(line),
                    fix: "Use the Series S profile, set Texture Detail to 1 Level Down, and lower Draw Scale.",
                },
            );
        }

        if lower.contains("dxgi_error_device_removed")
            || lower.contains("dxgi_error_device_hung")
            || lower.contains("dxgi_error_device_reset")
            || lower.contains("device lost")
            || lower.contains("tdr")
        {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "gpu_device_removed",
                    severity: FindingSeverity::Error,
                    title: "GPU DEVICE LOST / TDR",
                    detail: first_snippet(line),
                    fix: "Update GPU drivers, try 2x FG or FSR FG engine, or disable experimental post-FX.",
                },
            );
        }

        if lower.contains("vcruntime140")
            || lower.contains("msvcp140")
            || lower.contains("d3d12.dll")
            || lower.contains("dxcompiler")
            || lower.contains("0xc0000135")
            || lower.contains("-1073741515")
        {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "missing_runtime_dll",
                    severity: FindingSeverity::Error,
                    title: "MISSING SYSTEM RUNTIME DLL",
                    detail: first_snippet(line),
                    fix: "Check Settings -> LAUNCHER -> Toolchain & Runtimes and install Visual C++ Redistributable.",
                },
            );
        }

        if lower.contains("dlss frame generation")
            && (lower.contains("failed")
                || lower.contains("error")
                || lower.contains("unsupported")
                || lower.contains("disabled"))
        {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "dlss_fg_issue",
                    severity: FindingSeverity::Warning,
                    title: "DLSS FRAME GEN ISSUE",
                    detail: first_snippet(line),
                    fix: "Enable MFG Unlocker in Settings -> RUNTIMES for 3x/4x, or switch Frame Gen Engine to FSR.",
                },
            );
        }

        if lower.contains("nvprofile") || lower.contains("shader heap") {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "nvidia_shader_heap",
                    severity: FindingSeverity::Warning,
                    title: "NVIDIA SHADER HEAP WARNING",
                    detail: first_snippet(line),
                    fix: "Keep NVIDIA drivers current; if hitches persist, drop Texture Detail by 1 level.",
                },
            );
        }

        if lower.contains("hitch: frame interval exceeded") {
            hitch_count += 1;
        }

        if lower.contains("0xc0000005")
            || lower.contains("-1073741819")
            || lower.contains("status_access_violation")
            || lower.contains("panicked at")
        {
            push_unique(
                &mut findings,
                LogFinding {
                    id: "access_violation",
                    severity: FindingSeverity::Error,
                    title: "CRASH / ACCESS VIOLATION",
                    detail: first_snippet(line),
                    fix: "Try the Stock Default preset to isolate tuning flags, or run Repair Links on the port.",
                },
            );
        }
    }

    if hitch_count >= 2 {
        push_unique(
            &mut findings,
            LogFinding {
                id: "streaming_hitches",
                severity: FindingSeverity::Warning,
                title: "FRAME-STREAMING HITCHES",
                detail: format!("Detected {hitch_count} frame-interval hitch spikes in this log."),
                fix: "Keep Texture Detail at 1 Level Down, Draw Scale at 60%, and Smooth Frame Pacing on.",
            },
        );
    }

    let has_error = findings.iter().any(|f| f.severity == FindingSeverity::Error);
    if !has_error && let Some(code) = exit_code.filter(|&c| c != 0) {
        let code_text = if code < 0 || code > 0xFFFF {
            format!("0x{:08X} ({code})", code as u32)
        } else {
            code.to_string()
        };
        push_unique(
            &mut findings,
            LogFinding {
                id: "nonzero_exit",
                severity: FindingSeverity::Error,
                title: "UNEXPECTED EXIT CODE",
                detail: format!("Process exited with code {code_text}."),
                fix: "Open launch.log to review the last lines before exit, or try Stock Default.",
            },
        );
    }

    findings.sort_by_key(|f| f.severity);

    if findings.is_empty() && !lines.is_empty() {
        findings.push(LogFinding {
            id: "no_errors_found",
            severity: FindingSeverity::Info,
            title: "NO ISSUES DETECTED",
            detail: format!("Scanned {} log lines with no known crash signatures.", lines.len()),
            fix: "Everything looks clean so far.",
        });
    }

    LogAnalysis {
        total_lines: lines.len(),
        error_lines,
        warn_lines,
        findings,
    }
}

/// Locates `<logs_dir>/launch.log`, `<port_dir>/launch.log`, or `<port_dir>/app/launch.log`.
pub fn find_latest_launch_log(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
) -> Option<PathBuf> {
    let logs = store::logs_dir(local_root, settings, port_id);
    let port = store::port_dir(local_root, settings, port_id);
    let app = store::app_dir(local_root, settings, port_id);
    let candidates = [
        logs.join("launch.log"),
        port.join("launch.log"),
        app.join("launch.log"),
    ];
    candidates.into_iter().find(|p| p.is_file())
}

/// Reads up to the last `max_lines` lines from a log file.
pub fn read_log_tail(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let all: Vec<&str> = text.lines().collect();
    let start = all.len().saturating_sub(max_lines);
    all[start..].iter().map(|s| (*s).to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(items: &[&str]) -> Vec<String> {
        items.iter().map(|x| (*x).to_owned()).collect()
    }

    #[test]
    fn detects_multiple_signatures_and_sorts_errors_first() {
        let lines = s(&[
            "WARN LARP_REFLEX='1' is not a value this option takes",
            "ERROR nvngx_dlss.dll not found in dlss folder",
            "WARN hitch: frame interval exceeded threshold dt_ms=80.0",
            "WARN hitch: frame interval exceeded threshold dt_ms=92.0",
            "INFO budget_refused_total=3 no_room=12",
        ]);
        let res = analyze_log(&lines, Some(1));
        assert_eq!(res.error_lines, 1);
        assert_eq!(res.warn_lines, 3);
        assert_eq!(res.findings[0].severity, FindingSeverity::Error);
        assert_eq!(res.findings[0].id, "missing_upscaler_dll");
        assert!(res.findings.iter().any(|f| f.id == "invalid_option_value"));
        assert!(res.findings.iter().any(|f| f.id == "streaming_hitches"));
        assert!(res.findings.iter().any(|f| f.id == "vram_exhaustion"));
        // Non-zero fallback should not fire when an Error finding already matched.
        assert!(!res.findings.iter().any(|f| f.id == "nonzero_exit"));
    }

    #[test]
    fn detects_dxgi_device_lost_and_access_violation() {
        let lines = s(&[
            "FATAL DXGI_ERROR_DEVICE_REMOVED while presenting",
            "Crash exception 0xC0000005 in module game.exe",
        ]);
        let res = analyze_log(&lines, Some(-1073741819));
        assert!(res.findings.iter().any(|f| f.id == "gpu_device_removed"));
        assert!(res.findings.iter().any(|f| f.id == "access_violation"));
    }

    #[test]
    fn clean_log_and_nonzero_fallback() {
        let clean = s(&["INFO game started", "INFO 30.0 fps, 33.3 ms/frame"]);
        let ok = analyze_log(&clean, Some(0));
        assert_eq!(ok.findings.len(), 1);
        assert_eq!(ok.findings[0].id, "no_errors_found");

        let crashed = analyze_log(&clean, Some(42));
        assert_eq!(crashed.findings.len(), 1);
        assert_eq!(crashed.findings[0].id, "nonzero_exit");
        assert!(crashed.findings[0].detail.contains("42"));
    }
}
