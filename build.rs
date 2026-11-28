//! Compiles `ui/app.slint` with the OS-native style and embeds `assets/logo.ico`
//! plus Windows version metadata into the Windows executable.
//! Resource embedding is a no-op on other platforms and never breaks the build.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=build.rs");

    let config = slint_build::CompilerConfiguration::new().with_style("native".into());
    slint_build::compile_with_config("ui/app.slint", config)
        .expect("Failed to compile Slint UI (ui/app.slint)");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo.ico");
        res.set("ProductName", "TickyNote");
        res.set(
            "FileDescription",
            "TickyNote - Lightweight Native Sticky Note & To-Do List",
        );
        res.set("OriginalFilename", "TickyNote.exe");
        res.set("InternalName", "tickynote");
        res.set("CompanyName", "BAN Sothen (bsthen)");
        res.set("LegalCopyright", "Copyright (c) 2026 BAN Sothen (bsthen)");
        if let Err(err) = res.compile() {
            println!("cargo:warning=could not embed Windows resources: {err}");
        }
    }
}