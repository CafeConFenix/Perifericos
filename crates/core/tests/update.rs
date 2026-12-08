use periferico_core::update::*;

#[test]
fn extrae_la_etiqueta_de_la_respuesta_de_github() {
    let json = r#"{"url":"https://api.github.com/x","id":1,"tag_name":"v0.1.37","name":"Periféricos v0.1.37","draft":false}"#;
    assert_eq!(latest_tag(json), Some("v0.1.37".to_string()));
}

#[test]
fn tolera_espacios_en_el_json() {
    assert_eq!(latest_tag("{ \"tag_name\" :  \"v0.1.5\" }"), Some("v0.1.5".to_string()));
}

#[test]
fn sin_etiqueta_o_con_error_de_github_no_hay_version() {
    assert_eq!(latest_tag(r#"{"message":"Not Found","status":"404"}"#), None);
    assert_eq!(latest_tag(""), None);
}

#[test]
fn el_numero_de_version_es_el_ultimo_numero() {
    assert_eq!(build_number("v0.1.37"), Some(37));
    assert_eq!(build_number("0.1.9"), Some(9));
    assert_eq!(build_number("v0.1"), Some(1)); // último número, sea cual sea
    assert_eq!(build_number("dev"), None);
    assert_eq!(build_number(""), None);
}

#[test]
fn compara_por_el_numero_de_compilacion() {
    assert!(is_newer("0.1.12", "v0.1.13"));
    assert!(!is_newer("0.1.13", "v0.1.13"));
    assert!(!is_newer("0.1.14", "v0.1.13"));
    assert!(is_newer("0.1.9", "v0.1.10")); // 10 > 9 aunque como texto sea menor
}

#[test]
fn si_la_version_local_no_es_comparable_se_ofrece_la_remota() {
    assert!(is_newer("0.1.0", "v0.1.3")); // versión de desarrollo del paquete
    assert!(is_newer("dev", "v0.1.3"));
}

#[test]
fn si_la_remota_no_es_comparable_no_se_ofrece_nada() {
    assert!(!is_newer("0.1.3", "nightly"));
}

#[test]
fn direcciones_de_github_a_partir_del_repositorio() {
    assert_eq!(latest_release_api("usuario/periferico"), "https://api.github.com/repos/usuario/periferico/releases/latest");
    assert_eq!(
        download_url("usuario/periferico"),
        "https://github.com/usuario/periferico/releases/latest/download/Perifericos.exe"
    );
}

#[test]
fn un_repositorio_mal_formado_no_es_valido() {
    assert!(valid_repo("usuario/periferico"));
    assert!(valid_repo("a-b/c_d.e"));
    assert!(!valid_repo(""));
    assert!(!valid_repo("sin-barra"));
    assert!(!valid_repo("a/b/c"));
    assert!(!valid_repo("a/b c"));
    assert!(!valid_repo("a/../b"));
    assert!(!valid_repo("a/b\"&calc"));
}

#[test]
fn un_ejecutable_descargado_debe_parecer_un_exe_de_windows() {
    let mut exe = vec![0u8; 600_000];
    exe[0] = b'M';
    exe[1] = b'Z';
    assert!(looks_like_exe(&exe));
    assert!(!looks_like_exe(b"<html>404</html>"));
    assert!(!looks_like_exe(&[b'M', b'Z', 0, 0])); // demasiado pequeño
}
