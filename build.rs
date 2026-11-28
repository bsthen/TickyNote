//! Embeds `assets/logo.ico` into the Windows executable. No-op on other platforms.
//! A failure here never breaks the build: the app simply keeps the default icon.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo.ico");
        if let Err(err) = res.compile() {
            println!("cargo:warning=could not embed assets/logo.ico: {err}");
        }
    }
}
