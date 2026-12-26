fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/app.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "daiblos");
        res.set("CompanyName", "daiblos Contributors");
        res.set("OriginalFilename", "daiblos.exe");
        res.set("LegalCopyright", "GPL-3.0-only, daiblos Contributors");
        res.set("FileDescription", "daiblos — Windows Live Wallpaper Engine");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource skipped: {err}");
        }
    }
}
