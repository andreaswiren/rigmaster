fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set("ProductName", "Rigmaster");
        res.set("FileDescription", "Rigmaster v2 — Sim-Racing Rig Cockpit");
        let _ = res.compile();
    }
}
