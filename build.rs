fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "MonoDrop");
        res.set("FileDescription", "MonoDrop — Descargador Universal");
        res.set("LegalCopyright", "MonoDrop");
        res.compile().expect("No se pudo incrustar el icono en el ejecutable");
    }
}
