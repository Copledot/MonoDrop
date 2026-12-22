fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "MonoDrop");
        res.set("FileDescription", "MonoDrop - Universal Video & Audio Downloader");
        res.set("CompanyName", "Copledot");
        res.set("OriginalFilename", "monodrop.exe");
        res.set("InternalName", "monodrop");
        res.set("LegalCopyright", "Copyright (c) 2026 Copledot");
        res.compile().expect("No se pudo incrustar el icono en el ejecutable");
    }
}
