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
