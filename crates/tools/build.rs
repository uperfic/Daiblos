//! Gives the worker the identity Windows shows for a program. A program without one looks
//! anonymous, to people and to antivirus heuristics.

fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=../ui/assets/app.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../ui/assets/app.ico");
        res.set("ProductName", "daiblos");
        res.set("CompanyName", "daiblos Contributors");
        res.set("FileDescription", "daiblos wallpaper worker");
        res.set("OriginalFilename", "daiblos-tools.exe");
        res.set("LegalCopyright", "GPL-3.0-only, daiblos Contributors");
        if let Err(err) = res.compile() {
            println!("cargo:warning=winresource skipped: {err}");
        }
    }
}
