fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Rustydex — Rusty Downloader");
        res.set("FileDescription", "Fast Rust video & audio downloader");
        let _ = res.compile();
    }
}
