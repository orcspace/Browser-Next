fn main() {
    println!("cargo:rerun-if-changed=assets/qbrowser.ico");
    println!("cargo:rerun-if-changed=assets/qbrowser.manifest");

    // Resources are embedded only for MSVC builds (icon, version info, manifest).
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return;
    }

    let mut res = winresource::WindowsResource::new();
    res.set_icon_with_id("assets/qbrowser.ico", "1")
        .set_manifest_file("assets/qbrowser.manifest")
        .set("ProductName", "QBrowser")
        .set("FileDescription", "QBrowser")
        .set("CompanyName", "QBrowser")
        .set("LegalCopyright", "QBrowser");
    res.compile().expect("failed to compile Windows resources");
}
