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
fn lee_el_voltaje_y_si_esta_cargando() {
    let mut g = headset(vec![
        reply(0x00, 0, &[0x08]),
        reply(0x08, 0, &[0x0F, 0xA0, 0x00]), // 4000 mV
        reply(0x08, 0, &[0x0F, 0xA0, 0x80]), // 4000 mV cargando
    ]);
    assert_eq!(g.battery(), Ok(Battery { millivolts: 4000, charging: false }));
    // El índice queda en caché: la segunda lectura no vuelve a preguntar a la raíz.
    assert_eq!(g.battery(), Ok(Battery { millivolts: 4000, charging: true }));
    assert_eq!(g.transport().written.len(), 3);
}

#[test]
fn si_la_bateria_no_existe_lo_dice() {
    let mut g = headset(vec![reply(0x00, 0, &[0x00])]);
    assert_eq!(g.battery(), Err(HidppError::NotSupported(BATTERY_VOLTAGE)));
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
