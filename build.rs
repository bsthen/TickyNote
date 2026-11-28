//! Embeds `assets/logo.ico` and Windows version metadata into the Windows executable.
//! No-op on other platforms. A failure here never breaks the build: the app simply
//! keeps the default icon.

fn main() {
    println!("cargo:rerun-if-changed=assets/logo.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/logo.ico");
        res.set("ProductName", "TickyNote");
        res.set(
            "FileDescription",
            "TickyNote - Lightweight Frameless Sticky Note & To-Do List",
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