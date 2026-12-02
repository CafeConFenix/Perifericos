// Incrusta el icono en el .exe. Si falla (por ejemplo sin rc.exe), la app
// compila igual, solo que con el icono por defecto.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "Periféricos");
        res.set("FileDescription", "Control de teclado, ratón y cascos");
        let _ = res.compile();
    }
}
