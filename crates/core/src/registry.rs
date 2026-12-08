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
    /// Página de uso de la interfaz HID por la que se le habla, si se conoce.
    pub control_usage_page: Option<u16>,
    /// Uso concreto dentro de esa página, si hay varias colecciones con la misma página.
    pub control_usage: Option<u16>,
}

pub const ASUS_VID: u16 = 0x0B05;
pub const LOGITECH_VID: u16 = 0x046D;

/// 1A72: receptor 2.4 GHz; 1A70: cable. Según fuentes de terceros.
const GLADIUS3_PIDS: [u16; 2] = [0x1A72, 0x1A70];

/// Candidatos para el G733 (según HeadsetControl y la ficha de Logitech);
/// sin confirmar con los cascos reales.
pub const G733_PIDS: [u16; 3] = [0x0AB5, 0x0AB6, 0x0AFE];

/// RK-M75: visto en la pestaña de prueba; desaparece al desconectar el teclado.
pub const SINOWEALTH_VID: u16 = 0x258A;
pub const RK_M75_PID: u16 = 0x0150;

pub fn identify(vid: u16, pid: u16) -> Option<DeviceId> {
    if vid == ASUS_VID && GLADIUS3_PIDS.contains(&pid) {
        return Some(DeviceId {
            kind: DeviceKind::Mouse,
            name: "ROG Gladius III Wireless AimPoint",
            control_usage_page: Some(0xFF01),
            control_usage: None,
        });
    }
    if vid == LOGITECH_VID && G733_PIDS.contains(&pid) {
        return Some(DeviceId {
            kind: DeviceKind::Headset,
            name: "Logitech G733",
            control_usage_page: Some(0xFF43),
            control_usage: None,
        });
    }
    if vid == SINOWEALTH_VID && pid == RK_M75_PID {
        return Some(DeviceId {
            kind: DeviceKind::Keyboard,
            name: "Royal Kludge RK-M75",
            control_usage_page: Some(0xFF02),
            control_usage: Some(0x0002),
        });
    }
    None
}
