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
/// "Gaming KB": aparece al conectar el cable y desaparece al quitarlo; puede ser el
/// M75 por cable (sin confirmar).
pub const GAMING_KB_PID: u16 = 0x01AC;

pub fn identify(vid: u16, pid: u16) -> Option<DeviceId> {
    if vid == ASUS_VID && GLADIUS3_PIDS.contains(&pid) {
        return Some(DeviceId {
            kind: DeviceKind::Mouse,
            name: "ROG Gladius III Wireless AimPoint",
            control_usage_page: Some(0xFF01),
        });
    }
    if vid == LOGITECH_VID && G733_PIDS.contains(&pid) {
        return Some(DeviceId {
            kind: DeviceKind::Headset,
            name: "Logitech G733",
            control_usage_page: Some(0xFF43),
        });
    }
    if vid == SINOWEALTH_VID && pid == RK_M75_PID {
        return Some(DeviceId {
            kind: DeviceKind::Keyboard,
            name: "Royal Kludge RK-M75",
            control_usage_page: None,
        });
    }
    if vid == SINOWEALTH_VID && pid == GAMING_KB_PID {
        return Some(DeviceId {
            kind: DeviceKind::Keyboard,
            name: "Teclado Gaming KB (¿RK-M75 por cable?)",
            control_usage_page: None,
        });
    }
    None
}
