//! Identifica dispositivos por sus IDs USB (vendor, product).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    Mouse,
    Headset,
    Keyboard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeviceId {
    pub kind: DeviceKind,
    pub name: &'static str,
}

pub const ASUS_VID: u16 = 0x0B05;
pub const LOGITECH_VID: u16 = 0x046D;

/// 1A72: receptor 2.4 GHz; 1A70: cable. Según fuentes de terceros.
const GLADIUS3_PIDS: [u16; 2] = [0x1A72, 0x1A70];

/// Candidatos para el G733 (según HeadsetControl y la ficha de Logitech);
/// sin confirmar con los cascos reales.
pub const G733_PIDS: [u16; 3] = [0x0AB5, 0x0AB6, 0x0AFE];

// El RK-M75 no tiene IDs conocidos: hay que leerlos del teclado real.

pub fn identify(vid: u16, pid: u16) -> Option<DeviceId> {
    if vid == ASUS_VID && GLADIUS3_PIDS.contains(&pid) {
        return Some(DeviceId {
            kind: DeviceKind::Mouse,
            name: "ROG Gladius III Wireless AimPoint",
        });
    }
    if vid == LOGITECH_VID && G733_PIDS.contains(&pid) {
        return Some(DeviceId { kind: DeviceKind::Headset, name: "Logitech G733" });
    }
    None
}
