use periferico_core::config::Config;

#[test]
fn ida_y_vuelta_conserva_los_valores() {
    let c = Config {
        dpi_stages: [400, 800, 1600, 3200],
        active_stage: 2,
        autostart: true,
        start_minimized: true,
    };
    assert_eq!(Config::from_text(&c.to_text()), c);
}

#[test]
fn un_texto_vacio_da_los_valores_por_defecto() {
    assert_eq!(Config::from_text(""), Config::default());
}

#[test]
fn ignora_claves_desconocidas_y_valores_rotos() {
    let c = Config::from_text("basura\nautostart=quizas\nfoo=1\nactive_stage=3\n");
    assert_eq!(c.active_stage, 3);
    assert_eq!(c.autostart, Config::default().autostart);
}

#[test]
fn una_etapa_activa_fuera_de_rango_vuelve_al_defecto() {
    let c = Config::from_text("active_stage=9\n");
    assert_eq!(c.active_stage, Config::default().active_stage);
}

#[test]
fn los_dpi_fuera_de_rango_se_descartan() {
    let c = Config::from_text("dpi_stages=400,50,1600,99999\n");
    assert_eq!(c.dpi_stages, Config::default().dpi_stages);
}
