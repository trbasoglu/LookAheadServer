// Embeds the app icon and version info into lookahead-server.exe (Windows builds only).
fn main() {
    println!("cargo:rerun-if-changed=../../assets/lookahead.ico");
    // cfg!(windows) is the build host: resource compiling needs rc.exe from the Windows SDK, so a
    // cross-check from macOS/Linux skips it.
    if cfg!(windows) && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/lookahead.ico")
            .set("ProductName", "LookAhead")
            .set("FileDescription", "LookAhead Head Tracker sunucusu");
        if let Err(error) = res.compile() {
            panic!("Windows kaynakları gömülemedi (rc.exe / Windows SDK gerekli): {error}");
        }
    }
}
