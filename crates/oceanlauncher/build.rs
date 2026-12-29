fn main() {
    #[cfg(target_os = "windows")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = "assets/icons/oceanlauncher.ico";
        println!("cargo:rerun-if-changed={icon}");
        if std::path::Path::new(icon).is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon)
                .set("ProductName", "OceanLauncher")
                .set(
                    "FileDescription",
                    "OceanLauncher - GTA VI Compatibility Layer Launcher",
                );
            if let Err(err) = res.compile() {
                panic!("failed to embed Windows icon resource: {err}");
            }
        }
    }
}
