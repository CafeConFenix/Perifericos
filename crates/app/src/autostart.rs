//! Inicio con Windows mediante la clave Run del usuario, usando `reg.exe`:
//! sin crates extra y sin permisos de administrador.

#[cfg(windows)]
pub fn set(enabled: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    const NAME: &str = "Perifericos";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut cmd = Command::new("reg");
    if enabled {
        let exe = std::env::current_exe()?;
        cmd.args(["add", KEY, "/v", NAME, "/t", "REG_SZ", "/d"])
            .arg(format!("\"{}\" --minimized", exe.display()))
            .arg("/f");
    } else {
        cmd.args(["delete", KEY, "/v", NAME, "/f"]);
    }
    let status = cmd.creation_flags(CREATE_NO_WINDOW).status()?;
    // Borrar algo que no existe falla, y está bien.
    if enabled && !status.success() {
        return Err(std::io::Error::other("reg.exe no pudo crear la entrada"));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn set(_enabled: bool) -> std::io::Result<()> {
    Ok(())
}
