//! Actualización desde GitHub sin dependencias nuevas: usa `curl.exe`, que viene con
//! Windows 10/11. La lógica de versiones está en `periferico_core::update` (con tests).
//!
//! El repositorio lo fija el workflow al compilar (`GITHUB_REPOSITORY`). Si el repositorio
//! es privado, GitHub no deja descargar sin credenciales y se avisa del error.

use periferico_core::update::{download_url, is_newer, latest_release_api, latest_tag, looks_like_exe, valid_repo};
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;

/// `usuario/repositorio`, o vacío en compilaciones locales.
pub const REPO: &str = match option_env!("GITHUB_REPOSITORY") {
    Some(r) => r,
    None => "",
};

pub enum UpdateState {
    Idle,
    Checking,
    UpToDate,
    Available(String),
    Installing,
    Error(String),
}

pub enum UpdateMsg {
    /// `Some(etiqueta)` si hay una versión más nueva.
    Checked(Result<Option<String>, String>),
    /// Si sale bien, la app nueva ya está lanzada y esta debe cerrarse.
    Installed(Result<(), String>),
}

pub fn configured() -> bool {
    valid_repo(REPO)
}

fn curl() -> Command {
    let mut c = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" });
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c.args(["-sS", "-L", "--fail", "-H", "User-Agent: Perifericos"]);
    c
}

fn check(current: &str) -> Result<Option<String>, String> {
    if !configured() {
        return Err("Esta compilación no sabe de qué repositorio de GitHub actualizarse".to_string());
    }
    let out = curl()
        .args(["--max-time", "20", &latest_release_api(REPO)])
        .output()
        .map_err(|e| format!("no se pudo ejecutar curl: {e}"))?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr);
        let detail = detail.lines().next().unwrap_or("").trim();
        let reason = if detail.contains("404") {
            "GitHub no encuentra la versión: el repositorio es privado o aún no tiene ninguna release"
        } else if detail.contains("403") || detail.contains("429") {
            "GitHub limita las consultas; prueba en unos minutos"
        } else {
            "sin conexión con GitHub"
        };
        return Err(format!("{reason}. Repo: {REPO}"));
    }
    let json = String::from_utf8_lossy(&out.stdout);
    let tag = latest_tag(&json).ok_or("GitHub no devolvió ninguna versión publicada")?;
    Ok(is_newer(current, &tag).then_some(tag))
}

fn exe_path() -> Result<PathBuf, String> {
    std::env::current_exe().map_err(|e| e.to_string())
}

/// Borra los restos de una actualización anterior (el exe viejo no se puede borrar mientras corría).
pub fn cleanup() {
    if let Ok(exe) = exe_path() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
        let _ = std::fs::remove_file(exe.with_file_name("Perifericos.update.exe"));
    }
}

/// Descarga la última versión, la comprueba, sustituye el ejecutable y lanza el nuevo.
/// Windows deja renombrar un .exe en marcha, así que no hace falta un instalador aparte.
fn install() -> Result<(), String> {
    let exe = exe_path()?;
    let new = exe.with_file_name("Perifericos.update.exe");
    let old = exe.with_extension("old");

    let status = curl()
        .args(["--max-time", "180", "-o"])
        .arg(&new)
        .arg(download_url(REPO))
        .status()
        .map_err(|e| format!("no se pudo ejecutar curl: {e}"))?;
    if !status.success() {
        let _ = std::fs::remove_file(&new);
        return Err("no se pudo descargar la nueva versión".to_string());
    }
    let bytes = std::fs::read(&new).map_err(|e| e.to_string())?;
    if !looks_like_exe(&bytes) {
        let _ = std::fs::remove_file(&new);
        return Err("lo descargado no es un programa válido; no se ha cambiado nada".to_string());
    }
    drop(bytes);

    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old)
        .map_err(|e| format!("no se pudo reemplazar el programa ({e}); ¿está en una carpeta protegida?"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe); // dejarlo como estaba
        return Err(format!("no se pudo instalar la nueva versión ({e})"));
    }
    Command::new(&exe).spawn().map_err(|e| format!("instalada, pero no se pudo abrir: {e}"))?;
    Ok(())
}

pub fn spawn_check(ctx: eframe::egui::Context, current: &'static str) -> mpsc::Receiver<UpdateMsg> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(UpdateMsg::Checked(check(current)));
        ctx.request_repaint();
    });
    rx
}

pub fn spawn_install(ctx: eframe::egui::Context) -> mpsc::Receiver<UpdateMsg> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(UpdateMsg::Installed(install()));
        ctx.request_repaint();
    });
    rx
}
