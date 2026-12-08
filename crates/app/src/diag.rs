//! Volcados de diagnóstico, SOLO de lectura. Sirven para descubrir cómo se
//! codifican las funciones que aún no están implementadas (luces, botones,
//! teclado) sin tener que capturar tráfico USB. Si se repite un volcado tras
//! cambiar un ajuste en el programa oficial, se muestran los bytes que cambian.

use crate::hid::{HidTransport, RawIface};
use hidapi::HidApi;
use periferico_core::asus::{
    Gladius3, GET_BATTERY, GET_BUTTONS, GET_LED, GET_LIFT_OFF, GET_PROFILE, GET_SETTINGS,
};
use periferico_core::diag::bytes_diff;
use periferico_core::hidpp::G733;
use periferico_core::rk::Keyboard;
use std::ffi::CStr;

const KEYBOARDS: [(u16, u16); 1] = [(0x258A, 0x0150)];

/// Informes de características que declara el descriptor del teclado: (ID, bytes de datos).
const KEYBOARD_FEATURE_REPORTS: [(u8, usize); 3] = [(0x05, 5), (0x0A, 7), (0x06, 1031)];

const MAX_CHANGES_SHOWN: usize = 40;

pub struct Dump {
    pub text: String,
    /// Respuestas completas, con un nombre estable para poder compararlas.
    pub sections: Vec<(String, Vec<u8>)>,
}

impl Dump {
    pub fn text(s: &str) -> Self {
        Self { text: s.to_string(), sections: Vec::new() }
    }

    /// El texto del volcado seguido de los bytes que han cambiado respecto al anterior.
    pub fn with_changes(&self, previous: Option<&Dump>) -> String {
        let Some(previous) = previous else { return self.text.clone() };
        let mut out = self.text.clone();
        out += "\nCAMBIOS respecto al volcado anterior:\n";
        let mut any = false;
        for (name, bytes) in &self.sections {
            let Some((_, before)) = previous.sections.iter().find(|(n, _)| n == name) else {
                continue;
            };
            let diffs = bytes_diff(before, bytes);
            for (i, a, b) in diffs.iter().take(MAX_CHANGES_SHOWN) {
                any = true;
                out += &format!("{name}: byte {i}: {a:02X} -> {b:02X}\n");
            }
            if diffs.len() > MAX_CHANGES_SHOWN {
                out += &format!("{name}: ... y {} cambios más\n", diffs.len() - MAX_CHANGES_SHOWN);
            }
        }
        if !any {
            out += "ninguno\n";
        }
        out
    }
}

fn hex(bytes: &[u8], max: usize) -> String {
    bytes.iter().take(max).map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

pub fn mouse(api: &HidApi, path: &CStr) -> Dump {
    let dev = match api.open_path(path) {
        Ok(d) => d,
        Err(e) => return Dump::text(&format!("No se pudo abrir el ratón: {e}")),
    };
    let mut mouse = Gladius3::new(HidTransport::unnumbered(dev));
    if let Err(e) = mouse.handshake() {
        return Dump::text(&format!("El ratón no respondió: {e:?}"));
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
    let mut dump = Dump::text("RATÓN (solo lectura)\n");
    for (name, code, params) in queries {
        match mouse.raw_query(code, params) {
            Ok(r) => {
                dump.text += &format!("{name}: {}\n", hex(&r, 40));
                dump.sections.push((name.to_string(), r));
            }
            Err(e) => dump.text += &format!("{name}: error {e:?}\n"),
        }
    }
    dump
}

pub fn headset(api: &HidApi, path: &CStr) -> Dump {
    let dev = match api.open_path(path) {
        Ok(d) => d,
        Err(e) => return Dump::text(&format!("No se pudo abrir los cascos: {e}")),
    };
    let mut g733 = G733::new(HidTransport::numbered(dev));
    let mut out = String::from("CASCOS (solo lectura; enciéndelos antes de volcar)\n");
    match g733.list_features() {
        Ok(list) => {
            for (index, id) in list {
                out += &format!("índice {index}: función {id:#06X}\n");
            }
        }
        Err(e) => out += &format!("no se pudo listar las funciones: {e:?}\n"),
    }
    match g733.battery() {
        Ok(b) => out += &format!("batería: {} mV, estado: {:#04X}\n", b.millivolts, b.flags),
        Err(e) => out += &format!("batería: error {e:?}\n"),
    }
    match g733.sidetone() {
        Ok(s) => out += &format!("sidetone: {s}\n"),
        Err(e) => out += &format!("sidetone: error {e:?}\n"),
    }
    // Funciones sin interpretar, solo lectura (la función 0 de cada una es siempre una consulta).
    out += "\nFUNCIONES EN BRUTO (solo lectura)\n";
    let mut probes: Vec<(String, u16, u8, Vec<u8>)> = vec![
        ("0x0003 fn0".into(), 0x0003, 0, vec![]),
        ("0x0005 fn0".into(), 0x0005, 0, vec![]),
        ("0x8300 fn0".into(), 0x8300, 0, vec![]),
        ("0x8010 fn0".into(), 0x8010, 0, vec![]),
        ("0x8310 fn0".into(), 0x8310, 0, vec![]),
        ("0x8070 fn0".into(), 0x8070, 0, vec![]),
        // 0x8310 parece el ecualizador (10 bandas): frecuencias y ganancias actuales.
        ("0x8310 fn1 frecuencias".into(), 0x8310, 1, vec![0]),
        ("0x8310 fn2 ganancias".into(), 0x8310, 2, vec![0]),
    ];
    // Zonas 0 y 1 (las únicas que existen) y los primeros efectos de cada una.
    for zone in 0..2u8 {
        probes.push((format!("0x8070 fn1 zona {zone}"), 0x8070, 1, vec![zone]));
        probes.push((format!("0x8070 fn4 zona {zone} (estado actual)"), 0x8070, 4, vec![zone]));
        for effect in 0..6u8 {
            probes.push((format!("0x8070 fn2 zona {zone} efecto {effect}"), 0x8070, 2, vec![zone, effect]));
        }
    }
    let mut sections = Vec::new();
    for (name, feature, function, params) in probes {
        match g733.raw_call(feature, function, &params) {
            Ok(r) => {
                out += &format!("{name}: {}\n", hex(&r, 20));
                sections.push((name.to_string(), r));
            }
            Err(e) => out += &format!("{name}: error {e:?}\n"),
        }
    }
    Dump { text: out, sections }
}

/// Descriptores de informe de cada interfaz del teclado y lectura de sus informes
/// de características. Leer un informe de características no cambia nada en el
/// teclado; se intentan los tres IDs que declaran sus descriptores y los que no
/// pertenecen a esa interfaz simplemente fallan y se ignoran.
pub fn keyboard(api: &HidApi, interfaces: &[RawIface]) -> Dump {
    let mut dump = Dump::text("TECLADO (descriptores e informes de características)\n");
    let mut any = false;
    for iface in interfaces.iter().filter(|i| KEYBOARDS.contains(&(i.vid, i.pid))) {
        any = true;
        let label = format!("interfaz {} · página {:#06X} · uso {:#06X}", iface.interface, iface.usage_page, iface.usage);
        dump.text += &format!("\n{label}\n");
        let dev = match api.open_path(&iface.path) {
            Ok(d) => d,
            Err(e) => {
                dump.text += &format!("no se pudo abrir: {e}\n");
                continue;
            }
        };
        let mut descriptor = [0u8; 4096];
        match dev.get_report_descriptor(&mut descriptor) {
            Ok(n) => dump.text += &format!("descriptor: {}\n", hex(&descriptor[..n], 4096)),
            Err(e) => dump.text += &format!("no se pudo leer el descriptor: {e}\n"),
        }
        for (id, len) in KEYBOARD_FEATURE_REPORTS {
            let mut buf = vec![0u8; len + 1];
            buf[0] = id;
            if let Ok(n) = dev.get_feature_report(&mut buf) {
                let data = buf[..n].to_vec();
                let nonzero = data.iter().filter(|&&b| b != 0).count();
                dump.text += &format!(
                    "informe {id:#04X} ({n} bytes, {nonzero} distintos de cero): {}\n",
                    hex(&data, 48)
                );
                dump.sections.push((
                    format!("interfaz {} página {:#06X} informe {id:#04X}", iface.interface, iface.usage_page),
                    data,
                ));
            }
        }
    }
    // Interfaz de control (FF02, uso 2): configuración de 128 bytes, solo lectura.
    for iface in interfaces
        .iter()
        .filter(|i| KEYBOARDS.contains(&(i.vid, i.pid)) && i.usage_page == 0xFF02 && i.usage == 0x0002)
    {
        let Ok(dev) = api.open_path(&iface.path) else { continue };
        let mut kb = Keyboard::new(HidTransport::numbered(dev));
        match kb.read_config() {
            Ok(config) => {
                dump.text += "\nCONFIGURACIÓN DEL TECLADO (128 bytes; el byte 10 es el modo de luz)\n";
                for (i, row) in config.chunks(16).enumerate() {
                    dump.text += &format!("{:3}: {}\n", i * 16, hex(row, 16));
                }
                dump.sections.push(("configuración".to_string(), config));
            }
            Err(e) => dump.text += &format!("\nNo se pudo leer la configuración: {e:?}\n"),
        }
        break;
    }
    if !any {
        dump.text += "No se detecta el teclado.\n";
    }
    dump
}
