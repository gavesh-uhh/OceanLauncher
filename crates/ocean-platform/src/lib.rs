//! Operating-system boundary for OceanLauncher.

use std::env;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Capabilities {
    pub os: Os,
    pub proton_launch: bool,
    pub steam_shortcuts: bool,
    pub xinput: bool,
    pub appimage_update: bool,
}

#[cfg(target_os = "windows")]
pub const CAPABILITIES: Capabilities = Capabilities {
    os: Os::Windows,
    proton_launch: false,
    steam_shortcuts: false,
    xinput: true,
    appimage_update: false,
};

#[cfg(target_os = "linux")]
pub const CAPABILITIES: Capabilities = Capabilities {
    os: Os::Linux,
    proton_launch: true,
    steam_shortcuts: true,
    xinput: false,
    appimage_update: true,
};

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
compile_error!("OceanLauncher targets Windows and Linux");

pub fn current_os() -> Os {
    CAPABILITIES.os
}

pub fn capabilities() -> Capabilities {
    CAPABILITIES
}

/// First portable candidate with `portable.txt` owns data in `data/`; otherwise XDG/AppData.
pub fn resolve_local_root(portable_candidates: &[PathBuf], default_data_home: &Path) -> PathBuf {
    for candidate in portable_candidates {
        if candidate.join("portable.txt").is_file() {
            return candidate.join("data");
        }
    }
    default_data_home.join("OceanLauncher")
}

#[cfg(target_os = "windows")]
pub fn data_home() -> PathBuf {
    if let Some(local) = env::var_os("LOCALAPPDATA").filter(|value| !value.is_empty()) {
        return PathBuf::from(local);
    }
    if let Some(profile) = env::var_os("USERPROFILE").filter(|value| !value.is_empty()) {
        return PathBuf::from(profile).join("AppData").join("Local");
    }
    env::temp_dir()
}

#[cfg(target_os = "linux")]
pub fn data_home() -> PathBuf {
    if let Some(xdg) = env::var_os("XDG_DATA_HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(xdg);
    }
    if let Some(home) = env::var_os("HOME").filter(|value| !value.is_empty()) {
        return PathBuf::from(home).join(".local").join("share");
    }
    env::temp_dir()
}

/// Opens a file, folder or URL with the desktop's default handler. Never waits for it.
pub fn open_path(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("{} does not exist", path.display()));
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("could not open {}: {error}", path.display()))
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("could not open {}: {error}", path.display()))
    }
}

/// Opens an http(s) URL in the default browser.
pub fn open_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(format!("not a web link: {url}"));
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("could not open {url}: {error}"))
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("could not open {url}: {error}"))
    }
}

/// Creates a desktop shortcut for an executable, replacing an existing one with the same name.
pub fn create_desktop_shortcut(
    name: &str,
    target: &Path,
    args: &str,
    working_dir: &Path,
) -> Result<PathBuf, String> {
    create_desktop_shortcut_with_icon(name, target, args, working_dir, None)
}

/// Creates a desktop shortcut with an optional custom icon file (`.ico` on Windows)
/// and hidden/background launch style.
pub fn create_desktop_shortcut_with_icon(
    name: &str,
    target: &Path,
    args: &str,
    working_dir: &Path,
    icon: Option<&Path>,
) -> Result<PathBuf, String> {
    let desktop = desktop_dir().ok_or_else(|| "could not find the Desktop folder".to_owned())?;
    let safe: String = name
        .chars()
        .map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    let safe = if safe.trim().is_empty() {
        "OceanLauncher port".to_owned()
    } else {
        safe
    };
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        let link = desktop.join(format!("{safe}.lnk"));
        let script = "$s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:OCEAN_LINK);\
$s.TargetPath=$env:OCEAN_TARGET;$s.Arguments=$env:OCEAN_ARGS;$s.WorkingDirectory=$env:OCEAN_WORK;\
$s.WindowStyle=7;if($env:OCEAN_ICON){$s.IconLocation=\"$env:OCEAN_ICON,0\"};$s.Save()";
        let mut cmd = std::process::Command::new("powershell");
        cmd.args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", script])
            .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
            .env("OCEAN_LINK", &link)
            .env("OCEAN_TARGET", target)
            .env("OCEAN_ARGS", args)
            .env("OCEAN_WORK", working_dir);
        if let Some(icon_path) = icon {
            cmd.env("OCEAN_ICON", icon_path);
        }
        let status = cmd
            .status()
            .map_err(|error| format!("could not run powershell: {error}"))?;
        if status.success() {
            Ok(link)
        } else {
            Err("could not create the shortcut".to_owned())
        }
    }
    #[cfg(target_os = "linux")]
    {
        let file = desktop.join(format!("{safe}.desktop"));
        let icon_line = icon
            .map(|p| format!("Icon={}\n", p.display()))
            .unwrap_or_default();
        let body = format!(
            "[Desktop Entry]\nType=Application\nName={safe}\nExec=\"{}\" {args}\nPath={}\n{icon_line}Terminal=false\n",
            target.display(),
            working_dir.display()
        );
        std::fs::write(&file, body)
            .map_err(|error| format!("could not write {}: {error}", file.display()))?;
        Ok(file)
    }
}

/// Stops a process and its children.
pub fn stop_process_tree(pid: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let status = std::process::Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .status()
            .map_err(|error| format!("could not stop process {pid}: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("process {pid} could not be stopped"))
        }
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("kill")
            .args(["-TERM", "--", &format!("-{pid}")])
            .status()
            .map_err(|error| format!("could not stop process {pid}: {error}"))
            .and_then(|status| {
                if status.success() {
                    Ok(())
                } else {
                    Err(format!("process {pid} could not be stopped"))
                }
            })
    }
}

/// Freezes a process and its threads without killing it.
pub fn suspend_process(pid: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_suspend::call(pid, true)
    }
    #[cfg(target_os = "linux")]
    {
        signal_process(pid, "STOP")
    }
}

/// Resumes a process frozen with [`suspend_process`].
pub fn resume_process(pid: u32) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        win_suspend::call(pid, false)
    }
    #[cfg(target_os = "linux")]
    {
        signal_process(pid, "CONT")
    }
}

/// Recognized game controller family for displaying the matching silhouette icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControllerKind {
    DualShock,
    DualSense,
    Xbox,
    Nintendo,
    Generic,
}

impl ControllerKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::DualShock => "DualShock",
            Self::DualSense => "DualSense",
            Self::Xbox => "Xbox",
            Self::Nintendo => "Nintendo",
            Self::Generic => "Controller",
        }
    }
}

/// Classifies a USB/Bluetooth HID gamepad by `(vendor_id, product_id)`.
pub fn classify_controller(vid: u32, pid: u32) -> ControllerKind {
    match vid {
        0x054C => match pid {
            0x0CE6 | 0x0DF2 => ControllerKind::DualSense,
            _ => ControllerKind::DualShock,
        },
        0x045E | 0x0E6F | 0x20D6 | 0x0738 | 0x24C6 => ControllerKind::Xbox,
        0x057E => ControllerKind::Nintendo,
        _ => ControllerKind::Generic,
    }
}

/// Returns the connected controller family (preferring specific brands over generic HID).
pub fn detected_controller() -> Option<ControllerKind> {
    #[cfg(target_os = "windows")]
    {
        win_gamepad::detect()
    }
    #[cfg(target_os = "linux")]
    {
        let Ok(entries) = std::fs::read_dir("/sys/class/input") else {
            return None;
        };
        let mut best: Option<ControllerKind> = None;
        for entry in entries.flatten() {
            let name = entry.file_name();
            if !name.to_str().is_some_and(|n| n.starts_with("js")) {
                continue;
            }
            let id_dir = entry.path().join("device").join("id");
            let vid = std::fs::read_to_string(id_dir.join("vendor"))
                .ok()
                .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
                .unwrap_or(0);
            let pid = std::fs::read_to_string(id_dir.join("product"))
                .ok()
                .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
                .unwrap_or(0);
            let kind = classify_controller(vid, pid);
            if kind != ControllerKind::Generic {
                return Some(kind);
            }
            best = Some(kind);
        }
        best
    }
}

/// Attaches stdout/stderr to the caller's terminal on Windows when running a GUI-subsystem binary
/// with CLI flags. No-op on non-Windows or when no parent console exists.
pub fn attach_parent_console() {
    #[cfg(target_os = "windows")]
    #[allow(unsafe_code)]
    {
        const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn AttachConsole(dw_process_id: u32) -> i32;
        }
        unsafe {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Returns `true` when at least one game controller (HID gamepad/joystick or XInput) is connected.
pub fn controller_connected() -> bool {
    detected_controller().is_some()
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod win_gamepad {
    use core::ffi::{c_char, c_void};

    const RIM_TYPEHID: u32 = 2;
    const RIDI_DEVICEINFO: u32 = 0x2000_000B;
    const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
    const HID_USAGE_GENERIC_JOYSTICK: u16 = 0x04;
    const HID_USAGE_GENERIC_GAMEPAD: u16 = 0x05;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RawInputDeviceList {
        h_device: *mut c_void,
        dw_type: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RidDeviceInfoHid {
        dw_vendor_id: u32,
        dw_product_id: u32,
        dw_version_number: u32,
        us_usage_page: u16,
        us_usage: u16,
    }

    // Exact Win64 ABI size: 4 (cbSize) + 4 (dwType) + 16 (hid) + 8 (pad to max union member 24) = 32 bytes.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct RidDeviceInfo {
        cb_size: u32,
        dw_type: u32,
        hid: RidDeviceInfoHid,
        _pad: [u8; 8],
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetRawInputDeviceList(
            p_raw_input_device_list: *mut RawInputDeviceList,
            pui_num_devices: *mut u32,
            cb_size: u32,
        ) -> u32;
        fn GetRawInputDeviceInfoW(
            h_device: *mut c_void,
            ui_command: u32,
            p_data: *mut c_void,
            pcb_size: *mut u32,
        ) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(lp_lib_file_name: *const c_char) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
        fn FreeLibrary(h_lib_module: *mut c_void) -> i32;
    }

    type XInputGetStateFn = unsafe extern "system" fn(u32, *mut u8) -> u32;

    fn detect_raw_hid_gamepad() -> Option<super::ControllerKind> {
        let mut count: u32 = 0;
        let elem_size = core::mem::size_of::<RawInputDeviceList>() as u32;
        let rc = unsafe { GetRawInputDeviceList(core::ptr::null_mut(), &mut count, elem_size) };
        if rc == u32::MAX || count == 0 {
            return None;
        }
        let mut list = vec![
            RawInputDeviceList {
                h_device: core::ptr::null_mut(),
                dw_type: 0,
            };
            count as usize
        ];
        let got = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut count, elem_size) };
        if got == u32::MAX {
            return None;
        }
        let n = (got as usize).min(list.len());
        let info_size = core::mem::size_of::<RidDeviceInfo>() as u32;
        let mut fallback: Option<super::ControllerKind> = None;
        for dev in &list[..n] {
            if dev.dw_type != RIM_TYPEHID || dev.h_device.is_null() {
                continue;
            }
            let mut info = RidDeviceInfo {
                cb_size: info_size,
                dw_type: 0,
                hid: RidDeviceInfoHid {
                    dw_vendor_id: 0,
                    dw_product_id: 0,
                    dw_version_number: 0,
                    us_usage_page: 0,
                    us_usage: 0,
                },
                _pad: [0; 8],
            };
            let mut sz = info_size;
            let res = unsafe {
                GetRawInputDeviceInfoW(
                    dev.h_device,
                    RIDI_DEVICEINFO,
                    (&mut info as *mut RidDeviceInfo).cast::<c_void>(),
                    &mut sz,
                )
            };
            if res != u32::MAX
                && res > 0
                && info.hid.us_usage_page == HID_USAGE_PAGE_GENERIC
                && matches!(
                    info.hid.us_usage,
                    HID_USAGE_GENERIC_JOYSTICK | HID_USAGE_GENERIC_GAMEPAD
                )
            {
                let kind = super::classify_controller(info.hid.dw_vendor_id, info.hid.dw_product_id);
                if kind != super::ControllerKind::Generic {
                    return Some(kind);
                }
                fallback = Some(kind);
            }
        }
        fallback
    }

    fn any_xinput_gamepad() -> bool {
        let dll = unsafe { LoadLibraryA(c"xinput1_4.dll".as_ptr()) };
        if dll.is_null() {
            return false;
        }
        let mut found = false;
        let sym = unsafe { GetProcAddress(dll, c"XInputGetState".as_ptr()) };
        if !sym.is_null() {
            // SAFETY: XInputGetState signature is `DWORD WINAPI XInputGetState(DWORD, XINPUT_STATE*)`.
            let get_state: XInputGetStateFn = unsafe { core::mem::transmute(sym) };
            let mut state = [0u8; 16];
            for user_index in 0..4u32 {
                if unsafe { get_state(user_index, state.as_mut_ptr()) } == 0 {
                    found = true;
                    break;
                }
            }
        }
        unsafe { FreeLibrary(dll) };
        found
    }

    pub fn detect() -> Option<super::ControllerKind> {
        if let Some(kind) = detect_raw_hid_gamepad() {
            return Some(kind);
        }
        any_xinput_gamepad().then_some(super::ControllerKind::Xbox)
    }
}

#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
mod win_suspend {
    use core::ffi::c_void;

    const PROCESS_SUSPEND_RESUME: u32 = 0x0800;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtSuspendProcess(process_handle: *mut c_void) -> i32;
        fn NtResumeProcess(process_handle: *mut c_void) -> i32;
    }

    // SAFETY: OpenProcess gives a handle owned by this call and closed before returning; the
    // ntdll calls only use that live handle.
    #[allow(unsafe_code)]
    pub fn call(pid: u32, suspend: bool) -> Result<(), String> {
        let handle = unsafe { OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid) };
        if handle.is_null() {
            return Err(format!("could not open process {pid}"));
        }
        let status = unsafe {
            if suspend {
                NtSuspendProcess(handle)
            } else {
                NtResumeProcess(handle)
            }
        };
        unsafe { CloseHandle(handle) };
        if status >= 0 {
            Ok(())
        } else {
            Err(format!(
                "could not {} process {pid} (status 0x{:08X})",
                if suspend { "suspend" } else { "resume" },
                status as u32
            ))
        }
    }
}

#[cfg(target_os = "linux")]
fn signal_process(pid: u32, signal: &str) -> Result<(), String> {
    let status = std::process::Command::new("kill")
        .args(["-s", signal, &pid.to_string()])
        .status()
        .map_err(|error| format!("could not signal process {pid}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("process {pid} could not be signalled"))
    }
}

fn desktop_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let profile = env::var_os("USERPROFILE")?;
        let candidates = [
            PathBuf::from(&profile).join("Desktop"),
            PathBuf::from(&profile).join("OneDrive").join("Desktop"),
        ];
        candidates.into_iter().find(|path| path.is_dir())
    }
    #[cfg(target_os = "linux")]
    {
        let home = env::var_os("HOME")?;
        let path = PathBuf::from(home).join("Desktop");
        path.is_dir().then_some(path)
    }
}

pub fn app_local_root() -> PathBuf {
    let mut candidates = Vec::new();
    #[cfg(target_os = "linux")]
    if let Some(appdir) = env::var_os("APPDIR").filter(|value| !value.is_empty()) {
        candidates.push(PathBuf::from(appdir));
    }
    if let Ok(exe) = env::current_exe()
        && let Some(dir) = exe.parent()
    {
        candidates.push(dir.to_path_buf());
    }
    resolve_local_root(&candidates, &data_home())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn suspend_and_resume_a_child_process() {
        #[cfg(target_os = "windows")]
        let mut child = std::process::Command::new("cmd")
            .args(["/C", "ping -n 6 127.0.0.1 > nul"])
            .spawn()
            .expect("spawn child");
        #[cfg(target_os = "linux")]
        let mut child = std::process::Command::new("sleep")
            .arg("5")
            .spawn()
            .expect("spawn child");

        std::thread::sleep(Duration::from_millis(150));
        let pid = child.id();
        assert_eq!(suspend_process(pid), Ok(()));
        assert_eq!(resume_process(pid), Ok(()));
        assert!(suspend_process(u32::MAX).is_err());

        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn controller_probe_runs_without_panicking() {
        let _ = detected_controller();
        let _ = controller_connected();
    }

    #[test]
    fn classifies_controller_families_by_vid_pid() {
        assert_eq!(classify_controller(0x054C, 0x09CC), ControllerKind::DualShock);
        assert_eq!(classify_controller(0x054C, 0x05C4), ControllerKind::DualShock);
        assert_eq!(classify_controller(0x054C, 0x0CE6), ControllerKind::DualSense);
        assert_eq!(classify_controller(0x054C, 0x0DF2), ControllerKind::DualSense);
        assert_eq!(classify_controller(0x045E, 0x0B12), ControllerKind::Xbox);
        assert_eq!(classify_controller(0x057E, 0x2009), ControllerKind::Nintendo);
        assert_eq!(classify_controller(0x2DC8, 0x3106), ControllerKind::Generic);
    }
}
