use periferico_core::hidpp::*;
use periferico_core::transport::MockTransport;

/// Respuesta HID++ larga de 20 bytes para una llamada (feature, función).
fn reply(idx: u8, func: u8, payload: &[u8]) -> Vec<u8> {
    let mut r = vec![0u8; FRAME_LEN];
    r[0] = 0x11;
    r[1] = 0xFF;
    r[2] = idx;
    r[3] = (func << 4) | 0x0A;
    r[4..4 + payload.len()].copy_from_slice(payload);
    r
}

fn headset(responses: Vec<Vec<u8>>) -> G733<MockTransport> {
    let mut t = MockTransport::default();
    t.responses.extend(responses);
    G733::new(t)
}

#[test]
fn la_trama_coincide_con_la_captura_de_la_bateria() {
    // Captura real publicada en HeadsetControl: 11 FF 08 0A 00 ...
    let f = request(0x08, 0, &[]);
    assert_eq!(f.len(), FRAME_LEN);
    assert_eq!(&f[..5], &[0x11, 0xFF, 0x08, 0x0A, 0x00]);
}

#[test]
fn la_funcion_va_en_el_nibble_alto_del_cuarto_byte() {
    let f = request(0x00, 1, &[0x10, 0x01]);
    assert_eq!(&f[..6], &[0x11, 0xFF, 0x00, 0x1A, 0x10, 0x01]);
}

#[test]
fn pregunta_por_el_indice_de_una_funcion_en_la_raiz() {
    let mut g = headset(vec![reply(0x00, 0, &[0x08, 0x00, 0x01])]);
    assert_eq!(g.feature_index(BATTERY_VOLTAGE), Ok(Some(8)));
    assert_eq!(&g.transport().written[0][..6], &[0x11, 0xFF, 0x00, 0x0A, 0x10, 0x01]);
}

#[test]
fn indice_cero_significa_que_no_existe() {
    let mut g = headset(vec![reply(0x00, 0, &[0x00])]);
    assert_eq!(g.feature_index(SIDETONE), Ok(None));
}

#[test]
fn ignora_notificaciones_que_no_son_la_respuesta() {
    let mut notification = reply(0x05, 0, &[1, 2, 3]);
    notification[3] = 0x00; // evento espontáneo, sin nuestro identificador
    let mut g = headset(vec![notification, reply(0x00, 0, &[0x08])]);
    assert_eq!(g.feature_index(BATTERY_VOLTAGE), Ok(Some(8)));
}

#[test]
fn un_informe_de_error_se_devuelve_con_su_codigo() {
    let mut err = vec![0u8; FRAME_LEN];
    err[..6].copy_from_slice(&[0x11, 0xFF, 0xFF, 0x00, 0x0A, 0x02]);
    let mut g = headset(vec![err]);
    assert_eq!(g.feature_index(BATTERY_VOLTAGE), Err(HidppError::Device(2)));
}

#[test]
fn sin_respuesta_valida_tras_varias_lecturas_falla() {
    let junk: Vec<Vec<u8>> = (0..20).map(|_| vec![0u8; FRAME_LEN]).collect();
    let mut g = headset(junk);
    assert_eq!(g.feature_index(BATTERY_VOLTAGE), Err(HidppError::BadResponse));
}

#[test]
fn lee_el_voltaje_por_la_funcion_adc_y_guarda_los_flags() {
    // En los G733 reales la batería está en 0x1F20 (índice 8), como en la captura.
    let mut g = headset(vec![
        reply(0x00, 0, &[0x08]),
        reply(0x08, 0, &[0x0F, 0xA0, 0x00]), // 4000 mV
        reply(0x08, 0, &[0x0F, 0xA0, 0x03]), // 4000 mV con otro estado
    ]);
    assert_eq!(g.battery(), Ok(Battery { millivolts: 4000, flags: 0x00 }));
    // El índice queda en caché: la segunda lectura no vuelve a preguntar a la raíz.
    assert_eq!(g.battery(), Ok(Battery { millivolts: 4000, flags: 0x03 }));
    assert_eq!(g.transport().written.len(), 3);
    assert_eq!(&g.transport().written[0][4..6], &[0x1F, 0x20]);
}

#[test]
fn si_no_hay_adc_prueba_la_funcion_de_voltaje_estandar() {
    let mut g = headset(vec![
        reply(0x00, 0, &[0x00]),               // sin 0x1F20
        reply(0x00, 0, &[0x09]),               // 0x1001 en el índice 9
        reply(0x09, 0, &[0x0E, 0xD8, 0x00]),   // 3800 mV
    ]);
    assert_eq!(g.battery(), Ok(Battery { millivolts: 3800, flags: 0 }));
}

#[test]
fn si_la_bateria_no_existe_lo_dice() {
    let mut g = headset(vec![reply(0x00, 0, &[0x00]), reply(0x00, 0, &[0x00])]);
    assert_eq!(g.battery(), Err(HidppError::NotSupported(ADC_MEASUREMENT)));
}

#[test]
fn el_porcentaje_sube_con_el_voltaje_y_se_limita_a_0_y_100() {
    assert_eq!(voltage_to_percent(3000), 0);
    assert_eq!(voltage_to_percent(4500), 100);
    let mut last = 0;
    for mv in (3600..=4200).step_by(10) {
        let p = voltage_to_percent(mv);
        assert!(p >= last, "no decrece en {mv} mV");
        last = p;
    }
}

#[test]
fn ajusta_el_sidetone_con_la_funcion_1() {
    let mut g = headset(vec![reply(0x00, 0, &[0x05]), reply(0x05, 1, &[])]);
    g.set_sidetone(50).unwrap();
    assert_eq!(&g.transport().written[1][..5], &[0x11, 0xFF, 0x05, 0x1A, 50]);
}

#[test]
fn rechaza_un_sidetone_por_encima_de_100_sin_tocar_el_dispositivo() {
    let mut g = headset(vec![]);
    assert_eq!(g.set_sidetone(101), Err(HidppError::InvalidLevel(101)));
    assert!(g.transport().written.is_empty());
}

#[test]
fn lee_el_sidetone_actual() {
    let mut g = headset(vec![reply(0x00, 0, &[0x05]), reply(0x05, 0, &[35])]);
    assert_eq!(g.sidetone(), Ok(35));
}

#[test]
fn lista_las_funciones_del_dispositivo() {
    let mut g = headset(vec![
        reply(0x00, 0, &[0x01]),               // FEATURE_SET está en el índice 1
        reply(0x01, 0, &[0x02]),               // hay 2 funciones además de la raíz
        reply(0x01, 1, &[0x10, 0x01, 0x00]),   // índice 1: 0x1001
        reply(0x01, 1, &[0x83, 0x00, 0x00]),   // índice 2: 0x8300
    ]);
    assert_eq!(g.list_features(), Ok(vec![(0, 0x0000), (1, 0x1001), (2, 0x8300)]));
}

#[test]
fn llamada_en_bruto_busca_el_indice_y_devuelve_la_respuesta_completa() {
    let mut g = headset(vec![reply(0x00, 0, &[0x04]), reply(0x04, 1, &[1, 2, 3])]);
    let r = g.raw_call(0x8070, 1, &[2]).unwrap();
    assert_eq!(&r[4..7], &[1, 2, 3]);
    assert_eq!(&g.transport().written[1][..5], &[0x11, 0xFF, 0x04, 0x1A, 2]);
}

#[test]
fn llamada_en_bruto_a_una_funcion_inexistente_lo_dice() {
    let mut g = headset(vec![reply(0x00, 0, &[0x00])]);
    assert_eq!(g.raw_call(0x8070, 0, &[]), Err(HidppError::NotSupported(0x8070)));
}

#[test]
fn el_color_fijo_se_envia_a_la_funcion_3_de_las_luces() {
    let mut g = headset(vec![reply(0x00, 0, &[0x04]), reply(0x04, 3, &[])]);
    g.set_light_color(1, 0xFF, 0x00, 0x80).unwrap();
    assert_eq!(
        &g.transport().written[1][..10],
        &[0x11, 0xFF, 0x04, 0x3A, 1, 1, 0xFF, 0x00, 0x80, 0x00]
    );
}

#[test]
fn apagar_las_luces_usa_el_efecto_cero() {
    let mut g = headset(vec![reply(0x00, 0, &[0x04]), reply(0x04, 3, &[])]);
    g.set_light_off(0).unwrap();
    assert_eq!(&g.transport().written[1][..6], &[0x11, 0xFF, 0x04, 0x3A, 0, 0]);
}

#[test]
fn una_zona_de_luz_inexistente_no_toca_los_cascos() {
    let mut g = headset(vec![]);
    assert_eq!(g.set_light_color(2, 1, 2, 3), Err(HidppError::InvalidZone(2)));
    assert!(g.transport().written.is_empty());
}

/// Respuesta de GetZoneEffectInfo: zona, índice, identificador del efecto (2 bytes).
fn effect_info(zone: u8, index: u8, id: u16) -> Vec<u8> {
    let b = id.to_be_bytes();
    reply(0x04, 2, &[zone, index, b[0], b[1]])
}

#[test]
fn la_respiracion_busca_su_indice_y_lo_usa_en_vez_del_identificador() {
    // Como en el volcado real: indice 0 = apagado, 1 = fijo, 2 = respiracion (id 0x0A).
    let mut g = headset(vec![
        reply(0x00, 0, &[0x04]),
        effect_info(0, 0, 0x0000),
        effect_info(0, 1, 0x0001),
        effect_info(0, 2, 0x000A),
        reply(0x04, 3, &[]),
    ]);
    g.set_light_breathing(0, 0x10, 0x20, 0x30, 4000).unwrap();
    let sent = &g.transport().written[4];
    assert_eq!(&sent[..13], &[0x11, 0xFF, 0x04, 0x3A, 0, 2, 0x10, 0x20, 0x30, 0x0F, 0xA0, 0x00, 100]);
}

#[test]
fn el_ciclo_busca_su_indice_y_lleva_periodo_y_brillo() {
    let mut g = headset(vec![
        reply(0x00, 0, &[0x04]),
        effect_info(1, 0, 0x0000),
        effect_info(1, 1, 0x0001),
        effect_info(1, 2, 0x000A),
        effect_info(1, 3, 0x0003),
        reply(0x04, 3, &[]),
    ]);
    g.set_light_cycle(1, 5000).unwrap();
    let sent = &g.transport().written[5];
    assert_eq!(&sent[..13], &[0x11, 0xFF, 0x04, 0x3A, 1, 3, 0, 0, 0, 0, 0, 0x13, 0x88]);
    assert_eq!(sent[13], 100);
}

#[test]
fn un_efecto_que_los_cascos_no_tienen_se_dice_sin_enviar_nada() {
    // Error de dispositivo (Device(2)) al pedir el índice 1: la lista acaba ahí.
    let mut err = vec![0u8; FRAME_LEN];
    err[0] = 0x11;
    err[1] = 0xFF;
    err[2] = 0xFF;
    err[3] = 0x04;
    err[4] = 0x2A;
    err[5] = 0x02;
    let mut g = headset(vec![reply(0x00, 0, &[0x04]), effect_info(0, 0, 0), err]);
    assert_eq!(g.set_light_cycle(0, 1000), Err(HidppError::NotSupportedEffect(3)));
    assert_eq!(g.transport().written.len(), 3); // búsqueda, sin orden de efecto
}

// --- Ecualizador (0x8310) ---

/// Datos del volcado real: 10 bandas, rango de 12 dB.
fn eq_info() -> Vec<u8> {
    reply(0x06, 0, &[0x0A, 0x0C, 0x01])
}

#[test]
fn lee_el_ecualizador_del_volcado_real() {
    let mut g = headset(vec![
        reply(0x00, 0, &[0x06]),
        eq_info(),
        // 7 frecuencias: 32, 64, 125, 250, 500, 1000, 2000 (big-endian tras un byte de inicio)
        reply(0x06, 1, &[0x00, 0x00, 0x20, 0x00, 0x40, 0x00, 0x7D, 0x00, 0xFA, 0x01, 0xF4, 0x03, 0xE8, 0x07, 0xD0]),
        // las 3 restantes: 4000, 8000, 16000, empezando por la banda 7
        reply(0x06, 1, &[0x07, 0x0F, 0xA0, 0x1F, 0x40, 0x3E, 0x80]),
        // ganancias: 10 valores con signo desde el primer byte (comprobado con unos G733 reales:
        // leer un byte más tarde desplazaba todas las bandas una posición)
        reply(0x06, 2, &[0, 3, 0xFD, 0, 12, 0xF4, 0, 0, 1, 0xFF, 0]),
    ]);
    let eq = g.equalizer().unwrap();
    assert_eq!(eq.range_db, 12);
    assert_eq!(eq.frequencies, vec![32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]);
    assert_eq!(eq.gains, vec![0, 3, -3, 0, 12, -12, 0, 0, 1, -1]);
}

#[test]
fn escribe_las_ganancias_con_el_prefijo_dos() {
    let mut g = headset(vec![reply(0x00, 0, &[0x06]), eq_info(), reply(0x06, 3, &[])]);
    g.set_equalizer(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10]).unwrap();
    let sent = &g.transport().written[2];
    assert_eq!(&sent[..15], &[0x11, 0xFF, 0x06, 0x3A, 0x02, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
}

#[test]
fn las_ganancias_negativas_se_envian_como_byte_con_signo() {
    let mut g = headset(vec![reply(0x00, 0, &[0x06]), eq_info(), reply(0x06, 3, &[])]);
    g.set_equalizer(&[-12, -1, 0, 0, 0, 0, 0, 0, 0, 12]).unwrap();
    let sent = &g.transport().written[2];
    assert_eq!(&sent[4..15], &[0x02, 0xF4, 0xFF, 0, 0, 0, 0, 0, 0, 0, 12]);
}

#[test]
fn una_ganancia_fuera_de_rango_no_se_envia() {
    let mut g = headset(vec![reply(0x00, 0, &[0x06]), eq_info()]);
    assert_eq!(g.set_equalizer(&[13, 0, 0, 0, 0, 0, 0, 0, 0, 0]), Err(HidppError::InvalidLevel(13)));
    assert_eq!(g.transport().written.len(), 2); // búsqueda del índice y consulta, sin escritura
}

#[test]
fn un_numero_de_bandas_distinto_no_se_envia() {
    let mut g = headset(vec![reply(0x00, 0, &[0x06]), eq_info()]);
    assert_eq!(g.set_equalizer(&[0, 0, 0]), Err(HidppError::BadResponse));
    assert_eq!(g.transport().written.len(), 2);
}
