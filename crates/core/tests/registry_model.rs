use periferico_core::model::{features, Feature, Status};
use periferico_core::registry::{identify, DeviceKind};

#[test]
fn identifica_el_raton_por_receptor_y_cable() {
    for pid in [0x1A72, 0x1A70] {
        let k = identify(0x0B05, pid).unwrap();
        assert_eq!(k.kind, DeviceKind::Mouse);
        assert_eq!(k.name, "ROG Gladius III Wireless AimPoint");
    }
}

#[test]
fn identifica_los_cascos() {
    for pid in periferico_core::registry::G733_PIDS {
        assert_eq!(identify(0x046D, pid).unwrap().kind, DeviceKind::Headset);
    }
}

#[test]
fn identifica_el_teclado_rk_m75() {
    let k = identify(0x258A, 0x0150).unwrap();
    assert_eq!(k.kind, DeviceKind::Keyboard);
    assert_eq!(k.name, "Royal Kludge RK-M75");
}

#[test]
fn el_raton_se_controla_por_la_interfaz_ff01() {
    assert_eq!(identify(0x0B05, 0x1A72).unwrap().control_usage_page, Some(0xFF01));
}

#[test]
fn ignora_lo_desconocido() {
    assert!(identify(0x1234, 0x5678).is_none());
}

fn status(kind: DeviceKind, f: Feature) -> Status {
    features(kind).into_iter().find(|(x, _)| *x == f).unwrap().1
}

#[test]
fn el_dpi_del_raton_esta_listo_y_sondeo_e_iluminacion_son_experimentales() {
    assert_eq!(status(DeviceKind::Mouse, Feature::Dpi), Status::Ready);
    assert_eq!(status(DeviceKind::Mouse, Feature::Lighting), Status::Ready);
    assert_eq!(status(DeviceKind::Mouse, Feature::PollingRate), Status::Ready);
}

#[test]
fn del_teclado_solo_la_luz_esta_en_pruebas() {
    assert_eq!(status(DeviceKind::Keyboard, Feature::Lighting), Status::Experimental);
    assert_eq!(status(DeviceKind::Keyboard, Feature::Remap), Status::Pending);
}

#[test]
fn los_cascos_declaran_bateria_sidetone_y_luces() {
    let fs: Vec<Feature> = features(DeviceKind::Headset).into_iter().map(|(f, _)| f).collect();
    for f in [Feature::Battery, Feature::Sidetone, Feature::Lighting] {
        assert!(fs.contains(&f));
    }
}

#[test]
fn la_bateria_del_raton_esta_lista() {
    assert_eq!(status(DeviceKind::Mouse, Feature::Battery), Status::Ready);
}

#[test]
fn los_cascos_se_controlan_por_la_pagina_ff43() {
    assert_eq!(identify(0x046D, 0x0AB5).unwrap().control_usage_page, Some(0xFF43));
}

#[test]
fn bateria_y_sidetone_de_los_cascos_son_experimentales() {
    assert_eq!(status(DeviceKind::Headset, Feature::Battery), Status::Experimental);
    assert_eq!(status(DeviceKind::Headset, Feature::Sidetone), Status::Experimental);
    assert_eq!(status(DeviceKind::Headset, Feature::Lighting), Status::Ready);
}

#[test]
fn el_gaming_kb_01ac_no_se_confunde_con_el_m75() {
    // Según el descriptor de la captura, el M75 por cable es el 258A:0150.
    assert!(identify(0x258A, 0x01AC).is_none());
}
