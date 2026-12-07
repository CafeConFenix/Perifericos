use periferico_core::asus::*;
use periferico_core::transport::MockTransport;

#[test]
fn dpi_to_register_usa_la_formula_del_protocolo() {
    assert_eq!(dpi_to_register(100), Ok(1));
    assert_eq!(dpi_to_register(800), Ok(15));
    assert_eq!(dpi_to_register(36000), Ok(719));
}

#[test]
fn register_to_dpi_es_la_inversa() {
    for dpi in [100u32, 400, 800, 1600, 36000] {
        assert_eq!(register_to_dpi(dpi_to_register(dpi).unwrap()), dpi);
    }
}

#[test]
fn dpi_fuera_de_rango_o_paso_se_rechaza() {
    for dpi in [50u32, 75, 36050, 99999] {
        assert_eq!(dpi_to_register(dpi), Err(AsusError::InvalidDpi(dpi)));
    }
}

#[test]
fn la_trama_mide_64_bytes_y_lleva_el_codigo_en_little_endian() {
    let frame = build_frame(GET_SETTINGS, &[2]);
    assert_eq!(frame.len(), FRAME_LEN);
    assert_eq!(&frame[..3], &[0x12, 0x04, 0x02]);
    assert!(frame[3..].iter().all(|&b| b == 0));
}

fn echo(code: u16) -> Vec<u8> {
    let mut r = vec![0u8; FRAME_LEN];
    r[..2].copy_from_slice(&code.to_le_bytes());
    r
}

#[test]
fn no_escribe_hasta_verificar_que_el_raton_responde() {
    let mut mouse = Gladius3::new(MockTransport::default());
    assert_eq!(mouse.set_dpi_stage(1, 1600), Err(AsusError::NotVerified));
    assert!(mouse.transport().written.is_empty());
}

#[test]
fn una_respuesta_que_no_repite_el_codigo_no_verifica() {
    let mut t = MockTransport::default();
    t.responses.push_back(vec![0xFF, 0xAA]);
    let mut mouse = Gladius3::new(t);
    assert_eq!(mouse.handshake(), Err(AsusError::BadResponse));
    assert_eq!(mouse.set_active_stage(0), Err(AsusError::NotVerified));
}

#[test]
fn tras_el_saludo_envia_el_cambio_de_dpi() {
    let mut t = MockTransport::default();
    t.responses.push_back(echo(GET_SETTINGS));
    let mut mouse = Gladius3::new(t);
    mouse.handshake().unwrap();

    mouse.set_dpi_stage(1, 1600).unwrap();

    let written = &mouse.transport().written;
    assert_eq!(written.len(), 2);
    assert_eq!(&written[1][..5], &[0x51, 0x31, 1, 31, 0]);
}

#[test]
fn rechaza_etapas_inexistentes() {
    let mut t = MockTransport::default();
    t.responses.push_back(echo(GET_SETTINGS));
    let mut mouse = Gladius3::new(t);
    mouse.handshake().unwrap();
    assert_eq!(mouse.set_dpi_stage(4, 800), Err(AsusError::InvalidStage(4)));
}

#[test]
fn la_etapa_activa_usa_el_campo_9() {
    let mut t = MockTransport::default();
    t.responses.push_back(echo(GET_SETTINGS));
    let mut mouse = Gladius3::new(t);
    mouse.handshake().unwrap();
    mouse.set_active_stage(2).unwrap();
    assert_eq!(&mouse.transport().written[1][..5], &[0x51, 0x31, 9, 2, 0]);
}

fn verified_mouse(extra: Vec<Vec<u8>>) -> Gladius3<MockTransport> {
    let mut t = MockTransport::default();
    t.responses.push_back(echo(GET_SETTINGS));
    t.responses.extend(extra);
    let mut mouse = Gladius3::new(t);
    mouse.handshake().unwrap();
    mouse
}

/// Trama real de ejemplo documentada por rog-mouse-control-center.
fn battery_reply(percent: u8) -> Vec<u8> {
    let mut r = vec![0u8; FRAME_LEN];
    r[..9].copy_from_slice(&[0x12, 0x07, 0x00, 0x00, percent, 0x01, 0x0A, 0x28, 0x10]);
    r
}

#[test]
fn lee_la_bateria_del_byte_4() {
    let mut mouse = verified_mouse(vec![battery_reply(0x62)]);
    assert_eq!(mouse.read_battery(), Ok(98));
    assert_eq!(&mouse.transport().written[1][..2], &[0x12, 0x07]);
}

#[test]
fn una_bateria_por_encima_de_100_es_una_respuesta_invalida() {
    let mut mouse = verified_mouse(vec![battery_reply(0xFF)]);
    assert_eq!(mouse.read_battery(), Err(AsusError::BadResponse));
}

#[test]
fn la_bateria_exige_que_la_respuesta_repita_el_codigo() {
    let mut mouse = verified_mouse(vec![echo(GET_PROFILE)]);
    assert_eq!(mouse.read_battery(), Err(AsusError::BadResponse));
}

#[test]
fn leer_la_bateria_sin_saludo_no_toca_el_ratón() {
    let mut mouse = Gladius3::new(MockTransport::default());
    assert_eq!(mouse.read_battery(), Err(AsusError::NotVerified));
    assert!(mouse.transport().written.is_empty());
}

fn profile_reply(stage_byte: u8) -> Vec<u8> {
    let mut r = echo(GET_PROFILE);
    r[11] = stage_byte;
    r
}

#[test]
fn la_etapa_activa_del_perfil_va_en_el_byte_11_con_base_1() {
    let mut mouse = verified_mouse(vec![profile_reply(3)]);
    assert_eq!(mouse.read_active_stage(), Ok(2));
    assert_eq!(&mouse.transport().written[1][..2], &[0x12, 0x00]);
}

#[test]
fn una_etapa_activa_fuera_de_rango_es_invalida() {
    for byte in [0u8, 5, 6] {
        let mut mouse = verified_mouse(vec![profile_reply(byte)]);
        assert_eq!(mouse.read_active_stage(), Err(AsusError::BadResponse));
    }
}

#[test]
fn guardar_envia_el_comando_save() {
    let mut mouse = verified_mouse(vec![]);
    mouse.save().unwrap();
    assert_eq!(&mouse.transport().written[1][..2], &[0x50, 0x03]);
}

#[test]
fn la_consulta_en_bruto_devuelve_la_respuesta_tal_cual() {
    let mut mouse = verified_mouse(vec![vec![0xFF, 0xAA, 1, 2, 3]]);
    assert_eq!(mouse.raw_query(GET_LED, &[1]), Ok(vec![0xFF, 0xAA, 1, 2, 3]));
    assert_eq!(&mouse.transport().written[1][..3], &[0x12, 0x03, 1]);
}

#[test]
fn la_consulta_en_bruto_tambien_exige_el_saludo() {
    let mut mouse = Gladius3::new(MockTransport::default());
    assert_eq!(mouse.raw_query(GET_LED, &[]), Err(AsusError::NotVerified));
}

// --- Bytes reales de un volcado del Gladius III (capturados por el usuario) ---

fn padded(bytes: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; FRAME_LEN];
    r[..bytes.len()].copy_from_slice(bytes);
    r
}

fn real_settings_dpi() -> Vec<u8> {
    padded(&[
        0x12, 0x04, 0x02, 0x00, 0x07, 0x00, 0x07, 0x00, 0x0F, 0x00, 0x0F, 0x00, 0x1F, 0x00, 0x1F,
        0x00, 0x3F, 0x00, 0x3F, 0x00,
    ])
}

fn real_settings_misc() -> Vec<u8> {
    padded(&[
        0x12, 0x04, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x03, 0x00, 0x02,
        0x00,
    ])
}

fn real_led() -> Vec<u8> {
    padded(&[0x12, 0x03, 0x00, 0x00, 0x01, 0x32, 0xFF, 0x00, 0xFF, 0x00])
}

#[test]
fn lee_las_cuatro_etapas_de_dpi_del_volcado_real() {
    let mut mouse = verified_mouse(vec![real_settings_dpi()]);
    assert_eq!(mouse.read_dpi_stages(), Ok([400, 800, 1600, 3200]));
    assert_eq!(&mouse.transport().written[1][..3], &[0x12, 0x04, 0x02]);
}

#[test]
fn las_etapas_de_dpi_con_respuesta_de_otro_comando_son_invalidas() {
    let mut mouse = verified_mouse(vec![real_led()]);
    assert_eq!(mouse.read_dpi_stages(), Err(AsusError::BadResponse));
}

#[test]
fn las_etapas_de_dpi_fuera_de_rango_son_invalidas() {
    let mut bad = real_settings_dpi();
    bad[4] = 0xFF;
    bad[5] = 0xFF;
    let mut mouse = verified_mouse(vec![bad]);
    assert_eq!(mouse.read_dpi_stages(), Err(AsusError::BadResponse));
}

#[test]
fn el_sondeo_maximo_del_volcado_real_es_1000_hz() {
    let mut mouse = verified_mouse(vec![real_settings_misc()]);
    assert_eq!(mouse.read_polling_hz(), Ok(1000));
    assert_eq!(&mouse.transport().written[1][..3], &[0x12, 0x04, 0x00]);
}

#[test]
fn la_tabla_de_sondeo_sube_de_125_a_1000() {
    for (value, hz) in [(0u8, 125u16), (1, 250), (2, 500), (3, 1000)] {
        let mut reply = real_settings_misc();
        reply[12] = value;
        let mut mouse = verified_mouse(vec![reply]);
        assert_eq!(mouse.read_polling_hz(), Ok(hz));
    }
}

#[test]
fn un_valor_de_sondeo_desconocido_es_invalido() {
    let mut reply = real_settings_misc();
    reply[12] = 9;
    let mut mouse = verified_mouse(vec![reply]);
    assert_eq!(mouse.read_polling_hz(), Err(AsusError::BadResponse));
}

#[test]
fn la_luz_del_volcado_real_es_morada_en_modo_1() {
    let mut mouse = verified_mouse(vec![real_led()]);
    let led = mouse.read_lighting(1).unwrap();
    assert_eq!((led.mode, led.level), (1, 0x32));
    assert_eq!((led.r, led.g, led.b), (255, 0, 255));
    assert_eq!(&mouse.transport().written[1][..3], &[0x12, 0x03, 1]);
}

#[test]
fn solo_hay_tres_zonas_de_luz() {
    let mut mouse = verified_mouse(vec![]);
    assert_eq!(mouse.read_lighting(3), Err(AsusError::InvalidZone(3)));
    assert_eq!(mouse.transport().written.len(), 1); // solo el saludo
}

// --- Formato de escritura alternativo y sondeo ---

#[test]
fn con_formato_rellenado_el_valor_va_despues_de_un_byte_a_cero() {
    let mut mouse = verified_mouse(vec![]);
    mouse.set_layout(SetLayout::Padded);
    mouse.set_dpi_stage(1, 1600).unwrap();
    assert_eq!(&mouse.transport().written[1][..6], &[0x51, 0x31, 1, 0, 31, 0]);
}

#[test]
fn el_formato_por_defecto_sigue_siendo_el_compacto() {
    let mut mouse = verified_mouse(vec![]);
    mouse.set_active_stage(1).unwrap();
    assert_eq!(&mouse.transport().written[1][..5], &[0x51, 0x31, 9, 1, 0]);
}

#[test]
fn el_sondeo_se_escribe_en_el_campo_4_con_el_indice_de_la_tabla() {
    let mut mouse = verified_mouse(vec![]);
    mouse.set_polling_hz(500).unwrap();
    assert_eq!(&mouse.transport().written[1][..5], &[0x51, 0x31, 4, 2, 0]);
}

#[test]
fn el_sondeo_tambien_respeta_el_formato_rellenado() {
    let mut mouse = verified_mouse(vec![]);
    mouse.set_layout(SetLayout::Padded);
    mouse.set_polling_hz(1000).unwrap();
    assert_eq!(&mouse.transport().written[1][..6], &[0x51, 0x31, 4, 0, 3, 0]);
}

#[test]
fn una_frecuencia_de_sondeo_inexistente_no_toca_el_raton() {
    let mut mouse = verified_mouse(vec![]);
    assert_eq!(mouse.set_polling_hz(300), Err(AsusError::InvalidPolling(300)));
    assert_eq!(mouse.transport().written.len(), 1); // solo el saludo
}

#[test]
fn escribir_el_sondeo_sin_saludo_no_toca_el_raton() {
    let mut mouse = Gladius3::new(MockTransport::default());
    assert_eq!(mouse.set_polling_hz(500), Err(AsusError::NotVerified));
    assert!(mouse.transport().written.is_empty());
}

#[test]
fn una_confirmacion_pendiente_de_una_escritura_no_estropea_la_lectura_siguiente() {
    // Tras escribir, el ratón puede dejar una respuesta suelta (con el código de la escritura).
    let mut mouse = verified_mouse(vec![echo(SET_SETTING), real_settings_misc()]);
    assert_eq!(mouse.read_polling_hz(), Ok(1000));
}

// --- Luces y botones del ratón ---

fn real_buttons() -> Vec<u8> {
    padded(&[
        0x12, 0x05, 0x00, 0x00, 0xF0, 0x01, 0xF1, 0x01, 0xF2, 0x01, 0xE4, 0x01, 0xE5, 0x01, 0xE6, 0x01,
        0xE8, 0x01, 0xE9, 0x01,
    ])
}

#[test]
fn lee_los_ocho_botones_del_volcado_real() {
    let mut mouse = verified_mouse(vec![real_buttons()]);
    let b = mouse.read_buttons().unwrap();
    assert_eq!(b.len(), 8);
    assert_eq!(b[0], ButtonBinding { code: 0xF0, kind: 0x01 });
    assert_eq!(b[7], ButtonBinding { code: 0xE9, kind: 0x01 });
    assert_eq!(&mouse.transport().written[1][..2], &[0x12, 0x05]);
}

#[test]
fn los_tres_clics_principales_tienen_nombre_y_el_resto_se_muestra_con_su_codigo() {
    assert_eq!(button_name(0xF0), "Clic izquierdo");
    assert_eq!(button_name(0xF1), "Clic derecho");
    assert_eq!(button_name(0xF2), "Clic de la rueda");
    assert_eq!(button_name(0xE4), "Atrás (probable)");
    assert_eq!(button_name(0xE6), "Botón DPI (probable)");
    assert_eq!(button_name(0x99), "Función 0x99");
}

#[test]
fn la_luz_se_escribe_con_zona_modo_nivel_y_color() {
    let mut mouse = verified_mouse(vec![]);
    let l = Lighting { mode: 0, level: 0x32, r: 1, g: 2, b: 3 };
    mouse.set_lighting(2, l).unwrap();
    assert_eq!(&mouse.transport().written[1][..9], &[0x51, 0x28, 2, 0, 0, 0x32, 1, 2, 3]);
}

#[test]
fn una_zona_de_luz_inexistente_no_se_escribe() {
    let mut mouse = verified_mouse(vec![]);
    let l = Lighting { mode: 0, level: 0x32, r: 0, g: 0, b: 0 };
    assert_eq!(mouse.set_lighting(3, l), Err(AsusError::InvalidZone(3)));
    assert_eq!(mouse.transport().written.len(), 1);
}

#[test]
fn escribir_la_luz_sin_saludo_no_toca_el_raton() {
    let mut mouse = Gladius3::new(MockTransport::default());
    let l = Lighting { mode: 0, level: 0x32, r: 0, g: 0, b: 0 };
    assert_eq!(mouse.set_lighting(0, l), Err(AsusError::NotVerified));
    assert!(mouse.transport().written.is_empty());
}
