//! Gives the Windows executable its icon.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        // the game works just as well without an icon, so a missing resource compiler is no reason to stop
        if let Err(e) = winresource::WindowsResource::new().set_icon("assets/logo.ico").compile() {
            println!("cargo:warning=no icon in the executable: {e}");
        }
    }
}
