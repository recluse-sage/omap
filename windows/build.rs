// Embed the application icon and version metadata into the Windows executable.
// This only runs when building on a Windows host (such as the GitHub Actions
// windows-latest runner), where the Windows resource compiler is available.
// Cross-checking or building with cargo-xwin on macOS skips resource embedding;
// the app still loads its window icon from the embedded ICO bytes at runtime.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/omap.ico");

    let target_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let host_windows = std::env::var("HOST")
        .map(|host| host.contains("windows"))
        .unwrap_or(false);
    if !target_windows || !host_windows {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/omap.ico");
    res.set("ProductName", "Omap");
    res.set("FileDescription", "Omap - native Windows disk space analyzer");
    res.set("CompanyName", "Selim Abdulsalam");
    res.set("LegalCopyright", "Copyright (c) 2026 Selim Abdulsalam. MIT License.");
    res.set("OriginalFilename", "Omap.exe");
    res.set("ProductVersion", "1.0.0");
    res.set("FileVersion", "1.0.0");
    if let Err(err) = res.compile() {
        panic!("failed to compile Windows resources: {err}");
    }
}
