//! Qué se puede hacer con cada tipo de dispositivo y cuánto está implementado.

use crate::registry::DeviceKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    Dpi,
    PollingRate,
    Lighting,
    Battery,
    Buttons,
    Sidetone,
    Remap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Implementado (aún sin verificar con el dispositivo real).
    Ready,
    /// Implementado según el estándar o documentación de terceros, sin verificar
    /// con el dispositivo real.
    Experimental,
    /// Declarado, falta implementarlo.
    Pending,
}

pub fn features(kind: DeviceKind) -> Vec<(Feature, Status)> {
    use Feature::*;
    use Status::*;
    match kind {
        DeviceKind::Mouse => vec![
            (Dpi, Ready),
            (PollingRate, Experimental),
            (Lighting, Experimental),
            (Battery, Ready),
            (Buttons, Pending),
        ],
        DeviceKind::Headset => vec![(Battery, Experimental), (Sidetone, Experimental), (Lighting, Experimental)],
        DeviceKind::Keyboard => vec![(Lighting, Pending), (Remap, Pending)],
    }
}
