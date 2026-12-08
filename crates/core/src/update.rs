//! Actualización desde GitHub: solo lógica pura (direcciones, versiones y validaciones).
//! La descarga y el reemplazo del ejecutable los hace la app.
//!
//! Cada subida a GitHub crea un release `v0.1.N` con `Perifericos.exe`; N es el número
//! de compilación del workflow y es lo que se compara.

/// Etiqueta (`tag_name`) de la respuesta de `releases/latest`.
pub fn latest_tag(json: &str) -> Option<String> {
    let after_key = &json[json.find("\"tag_name\"")? + "\"tag_name\"".len()..];
    let after_colon = after_key.trim_start().strip_prefix(':')?.trim_start();
    let value = after_colon.strip_prefix('"')?;
    let end = value.find('"')?;
    let tag = &value[..end];
    (!tag.is_empty()).then(|| tag.to_string())
}

/// Último número de una versión: `v0.1.37` → 37.
pub fn build_number(version: &str) -> Option<u32> {
    version.rsplit('.').next()?.trim_start_matches('v').parse().ok()
}

/// ¿La versión remota es más nueva? Si la local no se puede comparar (por ejemplo la
/// versión de desarrollo `0.1.0`) se ofrece la remota; si la remota no se puede
/// comparar, no se ofrece nada.
pub fn is_newer(current: &str, remote_tag: &str) -> bool {
    let Some(remote) = build_number(remote_tag) else { return false };
    match build_number(current) {
        Some(local) if current != "0.1.0" => remote > local,
        _ => true,
    }
}

pub fn latest_release_api(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}/releases/latest")
}

pub fn download_url(repo: &str) -> String {
    format!("https://github.com/{repo}/releases/latest/download/Perifericos.exe")
}

/// `usuario/repositorio` con solo caracteres seguros (se pasa a un comando).
pub fn valid_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else { return false };
    let ok = |s: &str| {
        !s.is_empty() && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    ok(owner) && ok(name)
}

/// Comprobación mínima de lo descargado: cabecera `MZ` y un tamaño razonable.
/// Evita instalar una página de error de GitHub en lugar del programa.
pub fn looks_like_exe(bytes: &[u8]) -> bool {
    bytes.len() >= 500_000 && bytes.starts_with(b"MZ")
}
