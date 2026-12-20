fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");

    // Embed the icon and version metadata only when building on Windows
    // (the release workflow runs on windows-latest).
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("icons/icon.ico");
        res.set("FileDescription", "BS: Sunburst Launcher");
        res.set("ProductName", "BS: Sunburst Launcher");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("LegalCopyright", "MIT License");
        res.compile().expect("failed to embed Windows resources");
    }
}
