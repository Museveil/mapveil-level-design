fn main() {
    #[cfg(windows)]
    {
        let ico = "../../assets/branding/app_icon.ico";
        println!("cargo:rerun-if-changed={ico}");
        if std::path::Path::new(ico).exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(ico);
            res.compile().expect("failed to embed Windows app icon");
        }
    }
}
