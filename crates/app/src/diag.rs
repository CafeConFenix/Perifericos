//! Volcados de diagnóstico, SOLO de lectura. Sirven para descubrir cómo se
//! codifican las funciones que aún no están implementadas (polling, iluminación,
//! luces de los cascos, teclado) sin tener que capturar tráfico USB.

use crate::hid::{HidTransport, RawIface};
use hidapi::HidApi;
use periferico_core::asus::{
    Gladius3, GET_BATTERY, GET_BUTTONS, GET_LED, GET_LIFT_OFF, GET_PROFILE, GET_SETTINGS,
};
use periferico_core::hidpp::G733;
use std::ffi::CStr;

const KEYBOARD: (u16, u16) = (0x258A, 0x0150);

fn hex(bytes: &[u8], max: usize) -> String {
    bytes.iter().take(max).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

pub fn mouse(api: &HidApi, path: &CStr) -> String {
    let dev = match api.open_path(path) {
        Ok(d) => d,
        Err(e) => return format!("No se pudo abrir el ratón: {e}"),
    };
    let mut mouse = Gladius3::new(HidTransport::unnumbered(dev));
    if let Err(e) = mouse.handshake() {
        return format!("El ratón no respondió: {e:?}");
    }
    let queries: [(&str, u16, &[u8]); 11] = [
        ("perfil", GET_PROFILE, &[]),
        ("ajustes 0", GET_SETTINGS, &[0]),
        ("ajustes 1", GET_SETTINGS, &[1]),
        ("ajustes 2", GET_SETTINGS, &[2]),
        ("ajustes 3", GET_SETTINGS, &[3]),
        ("luz 0", GET_LED, &[0]),
        ("luz 1", GET_LED, &[1]),
        ("luz 2", GET_LED, &[2]),
        ("botones", GET_BUTTONS, &[]),
        ("despegue", GET_LIFT_OFF, &[]),
        ("batería", GET_BATTERY, &[]),
    ];
    let mut out = String::from("RATÓN (solo lectura)\n");
    for (name, code, params) in queries {
        match mouse.raw_query(code, params) {
            Ok(r) => out += &format!("{name}: {}\n", hex(&r, 40)),
            Err(e) => out += &format!("{name}: error {e:?}\n"),
        }
    }
    out
}

pub fn headset(api: &HidApi, path: &CStr) -> String {
    let dev = match api.open_path(path) {
        Ok(d) => d,
        Err(e) => return format!("No se pudo abrir los cascos: {e}"),
    };
    let mut g733 = G733::new(HidTransport::numbered(dev));
    let mut out = String::from("CASCOS (solo lectura)\n");
    match g733.list_features() {
        Ok(list) => {
            for (index, id) in list {
                out += &format!("índice {index}: función {id:#06X}\n");
            }
        }
        Err(e) => out += &format!("no se pudo listar las funciones: {e:?}\n"),
    }
    match g733.battery() {
        Ok(b) => out += &format!("batería: {} mV, cargando: {}\n", b.millivolts, b.charging),
        Err(e) => out += &format!("batería: error {e:?}\n"),
    }
    match g733.sidetone() {
        Ok(s) => out += &format!("sidetone: {s}\n"),
        Err(e) => out += &format!("sidetone: error {e:?}\n"),
    }
    out
}

/// Descriptores de informe de cada interfaz del teclado: dicen qué informes
/// (IDs, tamaños, tipos) acepta, que es lo que falta para descifrar su protocolo.
pub fn keyboard(api: &HidApi, interfaces: &[RawIface]) -> String {
    let mut out = String::from("TECLADO (descriptores de informe)\n");
    let mut any = false;
    for iface in interfaces.iter().filter(|i| (i.vid, i.pid) == KEYBOARD) {
        any = true;
        out += &format!(
            "\ninterfaz {} · página {:#06X} · uso {:#06X}\n",
            iface.interface, iface.usage_page, iface.usage
        );
        match api.open_path(&iface.path) {
            Ok(dev) => {
                let mut buf = [0u8; 4096];
                match dev.get_report_descriptor(&mut buf) {
                    Ok(n) => out += &format!("{}\n", hex(&buf[..n], 4096)),
                    Err(e) => out += &format!("no se pudo leer el descriptor: {e}\n"),
                }
            }
            Err(e) => out += &format!("no se pudo abrir: {e}\n"),
        }
    }
    if !any {
        out += "No se detecta el teclado.\n";
    }
    out
}
