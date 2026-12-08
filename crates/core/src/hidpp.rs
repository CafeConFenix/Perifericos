//! Logitech G733 sobre HID++ 2.0 (informes largos de 20 bytes, página de uso 0xFF43).
//!
//! La trama de batería coincide con la captura publicada en HeadsetControl
//! (`11 FF 08 0A`). Todo lo demás (identificadores de función, formato de la
//! respuesta de voltaje y del sidetone) sale del estándar HID++ y NO está
//! verificado con unos G733 reales: por eso se marca como experimental.

use crate::transport::{Transport, TransportError};
use std::collections::HashMap;

pub const REPORT_LONG: u8 = 0x11;
pub const FRAME_LEN: usize = 20;
const DEVICE_INDEX: u8 = 0xFF;
/// Identificador de software: el dispositivo lo repite en su respuesta.
const SW_ID: u8 = 0x0A;
const MAX_READS: usize = 8;

pub const FEATURE_ROOT: u16 = 0x0000;
pub const FEATURE_SET: u16 = 0x0001;
pub const BATTERY_VOLTAGE: u16 = 0x1001;
/// Medición del ADC: es donde los G733 reales dan el voltaje (volcado: índice 8,
/// el mismo de la captura `11 FF 08 0A`).
pub const ADC_MEASUREMENT: u16 = 0x1F20;
pub const SIDETONE: u16 = 0x8300;
/// Efectos de color LED. Los G733 tienen 2 zonas y 4 efectos por zona (según el volcado
/// real: apagado 0, fijo 1, respiración 0x0A, ciclo 3).
pub const LED_EFFECTS: u16 = 0x8070;
/// Ecualizador (10 bandas en los G733 según el volcado real).
pub const EQUALIZER: u16 = 0x8310;
pub const LED_ZONES: u8 = 2;
const LED_FN_SET_EFFECT: u8 = 3;
const LED_EFFECT_OFF: u8 = 0;
const LED_EFFECT_FIXED: u8 = 1;
const LED_EFFECT_CYCLE: u8 = 3;
const LED_EFFECT_BREATHING: u8 = 0x0A;
const LED_BRIGHTNESS: u8 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HidppError {
    Transport(TransportError),
    /// El dispositivo respondió con un informe de error (código incluido).
    Device(u8),
    /// El dispositivo no ofrece esa función.
    NotSupported(u16),
    InvalidLevel(u8),
    InvalidZone(u8),
    /// Los cascos no listan ese efecto (identificador).
    NotSupportedEffect(u16),
    BadResponse,
}

impl From<TransportError> for HidppError {
    fn from(e: TransportError) -> Self {
        HidppError::Transport(e)
    }
}

/// Ecualizador: frecuencias (Hz) y ganancias (dB) de cada banda y el rango máximo en dB.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Equalizer {
    pub range_db: u8,
    pub frequencies: Vec<u16>,
    pub gains: Vec<i8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub millivolts: u16,
    /// Byte de estado tal cual; su significado (carga, etc.) aún no está confirmado.
    pub flags: u8,
}

pub fn request(feature_index: u8, function: u8, params: &[u8]) -> Vec<u8> {
    let mut f = vec![0u8; FRAME_LEN];
    f[0] = REPORT_LONG;
    f[1] = DEVICE_INDEX;
    f[2] = feature_index;
    f[3] = (function << 4) | SW_ID;
    let n = params.len().min(FRAME_LEN - 4);
    f[4..4 + n].copy_from_slice(&params[..n]);
    f
}

/// Porcentaje aproximado a partir del voltaje de la batería de iones de litio.
/// Los extremos (3647 mV vacía, 4120 mV llena) salen de lo medido por usuarios
/// contra G HUB; los puntos intermedios son una curva típica, no una medida.
pub fn voltage_to_percent(millivolts: u16) -> u8 {
    const CURVE: [(u16, u8); 6] = [(3647, 0), (3750, 15), (3850, 35), (3950, 55), (4050, 80), (4120, 100)];
    if millivolts <= CURVE[0].0 {
        return 0;
    }
    for pair in CURVE.windows(2) {
        let ((v0, p0), (v1, p1)) = (pair[0], pair[1]);
        if millivolts <= v1 {
            let span = (v1 - v0) as u32;
            let done = (millivolts - v0) as u32;
            return (p0 as u32 + (p1 - p0) as u32 * done / span) as u8;
        }
    }
    100
}

pub struct G733<T: Transport> {
    transport: T,
    /// Índice de cada función en ESTE dispositivo (cambia de un modelo a otro).
    indices: HashMap<u16, u8>,
    battery_index: Option<u8>,
}

impl<T: Transport> G733<T> {
    pub fn new(transport: T) -> Self {
        Self { transport, indices: HashMap::new(), battery_index: None }
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    fn call(&mut self, index: u8, function: u8, params: &[u8]) -> Result<Vec<u8>, HidppError> {
        let tag = (function << 4) | SW_ID;
        self.transport.write(&request(index, function, params))?;
        for _ in 0..MAX_READS {
            let r = self.transport.read()?;
            if r.len() < 5 || r[0] != REPORT_LONG {
                continue;
            }
            if r[2] == index && r[3] == tag {
                return Ok(r);
            }
            if r[2] == 0xFF && r[3] == index && r[4] == tag {
                return Err(HidppError::Device(r.get(5).copied().unwrap_or(0)));
            }
        }
        Err(HidppError::BadResponse)
    }

    /// Pregunta a la función raíz en qué índice está `feature_id` (None si no existe).
    pub fn feature_index(&mut self, feature_id: u16) -> Result<Option<u8>, HidppError> {
        let r = self.call(0x00, 0, &feature_id.to_be_bytes())?;
        Ok(match r[4] {
            0 => None,
            i => Some(i),
        })
    }

    fn require(&mut self, feature_id: u16) -> Result<u8, HidppError> {
        if let Some(&i) = self.indices.get(&feature_id) {
            return Ok(i);
        }
        let i = self.feature_index(feature_id)?.ok_or(HidppError::NotSupported(feature_id))?;
        self.indices.insert(feature_id, i);
        Ok(i)
    }

    /// Voltaje de la batería: primero por la medición ADC (la de los G733) y, si no
    /// existe, por la función estándar de voltaje.
    pub fn battery(&mut self) -> Result<Battery, HidppError> {
        let index = match self.battery_index {
            Some(i) => i,
            None => {
                let i = match self.require(ADC_MEASUREMENT) {
                    Ok(i) => i,
                    Err(HidppError::NotSupported(_)) => self
                        .require(BATTERY_VOLTAGE)
                        .map_err(|e| match e {
                            HidppError::NotSupported(_) => HidppError::NotSupported(ADC_MEASUREMENT),
                            other => other,
                        })?,
                    Err(e) => return Err(e),
                };
                self.battery_index = Some(i);
                i
            }
        };
        let r = self.call(index, 0, &[])?;
        if r.len() < 7 {
            return Err(HidppError::BadResponse);
        }
        Ok(Battery { millivolts: u16::from_be_bytes([r[4], r[5]]), flags: r[6] })
    }

    /// Llamada sin interpretar a una función cualquiera (para diagnóstico).
    pub fn raw_call(&mut self, feature_id: u16, function: u8, params: &[u8]) -> Result<Vec<u8>, HidppError> {
        let i = self.require(feature_id)?;
        self.call(i, function, params)
    }

    /// Color fijo en una zona (sin persistir: se pierde al apagar los cascos).
    pub fn set_light_color(&mut self, zone: u8, r: u8, g: u8, b: u8) -> Result<(), HidppError> {
        if zone >= LED_ZONES {
            return Err(HidppError::InvalidZone(zone));
        }
        self.raw_call(LED_EFFECTS, LED_FN_SET_EFFECT, &[zone, LED_EFFECT_FIXED, r, g, b, 0x00])?;
        Ok(())
    }

    /// Índice con el que los cascos listan un efecto (el identificador no tiene por qué
    /// coincidir: en los G733 la respiración es el índice 2 y su identificador 0x0A).
    fn light_effect_index(&mut self, zone: u8, effect_id: u16) -> Result<u8, HidppError> {
        for index in 0..8u8 {
            match self.raw_call(LED_EFFECTS, 2, &[zone, index]) {
                Ok(r) if r.len() >= 8 && u16::from_be_bytes([r[6], r[7]]) == effect_id => return Ok(index),
                Ok(_) => {}
                Err(HidppError::Device(_)) => break,
                Err(e) => return Err(e),
            }
        }
        Err(HidppError::NotSupportedEffect(effect_id))
    }

    /// Respiración (efecto 0x0A). El orden de los parámetros sigue el estándar; sin verificar.
    pub fn set_light_breathing(&mut self, zone: u8, r: u8, g: u8, b: u8, period_ms: u16) -> Result<(), HidppError> {
        if zone >= LED_ZONES {
            return Err(HidppError::InvalidZone(zone));
        }
        let index = self.light_effect_index(zone, LED_EFFECT_BREATHING as u16)?;
        let p = period_ms.to_be_bytes();
        self.raw_call(LED_EFFECTS, LED_FN_SET_EFFECT, &[zone, index, r, g, b, p[0], p[1], 0x00, LED_BRIGHTNESS])?;
        Ok(())
    }

    /// Ciclo de colores (efecto 3). Sin verificar.
    pub fn set_light_cycle(&mut self, zone: u8, period_ms: u16) -> Result<(), HidppError> {
        if zone >= LED_ZONES {
            return Err(HidppError::InvalidZone(zone));
        }
        let index = self.light_effect_index(zone, LED_EFFECT_CYCLE as u16)?;
        let p = period_ms.to_be_bytes();
        self.raw_call(LED_EFFECTS, LED_FN_SET_EFFECT, &[zone, index, 0, 0, 0, 0, 0, p[0], p[1], LED_BRIGHTNESS])?;
        Ok(())
    }

    pub fn set_light_off(&mut self, zone: u8) -> Result<(), HidppError> {
        if zone >= LED_ZONES {
            return Err(HidppError::InvalidZone(zone));
        }
        self.raw_call(LED_EFFECTS, LED_FN_SET_EFFECT, &[zone, LED_EFFECT_OFF])?;
        Ok(())
    }

    /// Número de bandas y rango (función 0), frecuencias (función 1, por tramos) y
    /// ganancias actuales (función 2).
    pub fn equalizer(&mut self) -> Result<Equalizer, HidppError> {
        let (bands, range_db) = self.equalizer_info()?;
        let mut frequencies: Vec<u16> = Vec::new();
        while frequencies.len() < bands {
            let start = frequencies.len() as u8;
            let r = self.raw_call(EQUALIZER, 1, &[start])?;
            let before = frequencies.len();
            for pair in r.get(5..).unwrap_or(&[]).chunks_exact(2) {
                if frequencies.len() >= bands {
                    break;
                }
                frequencies.push(u16::from_be_bytes([pair[0], pair[1]]));
            }
            if frequencies.len() == before {
                return Err(HidppError::BadResponse);
            }
        }
        let r = self.raw_call(EQUALIZER, 2, &[0])?;
        let gains: Vec<i8> = r
            .get(4..4 + bands)
            .ok_or(HidppError::BadResponse)?
            .iter()
            .map(|&b| b as i8)
            .collect();
        Ok(Equalizer { range_db, frequencies, gains })
    }

    fn equalizer_info(&mut self) -> Result<(usize, u8), HidppError> {
        let r = self.raw_call(EQUALIZER, 0, &[])?;
        if r.len() < 6 || r[4] == 0 {
            return Err(HidppError::BadResponse);
        }
        Ok((r[4] as usize, r[5]))
    }

    /// Escribe las ganancias de todas las bandas (en dB, con signo). El formato (prefijo 2
    /// y un byte por banda) sigue el estándar; hay que leerlo de vuelta para comprobarlo.
    pub fn set_equalizer(&mut self, gains: &[i8]) -> Result<(), HidppError> {
        let (bands, range_db) = self.equalizer_info()?;
        if gains.len() != bands {
            return Err(HidppError::BadResponse);
        }
        if let Some(&bad) = gains.iter().find(|g| g.unsigned_abs() > range_db) {
            return Err(HidppError::InvalidLevel(bad.unsigned_abs()));
        }
        let mut params = vec![0x02];
        params.extend(gains.iter().map(|&g| g as u8));
        self.raw_call(EQUALIZER, 3, &params)?;
        Ok(())
    }

    pub fn sidetone(&mut self) -> Result<u8, HidppError> {
        let i = self.require(SIDETONE)?;
        Ok(self.call(i, 0, &[])?[4])
    }

    pub fn set_sidetone(&mut self, level: u8) -> Result<(), HidppError> {
        if level > 100 {
            return Err(HidppError::InvalidLevel(level));
        }
        let i = self.require(SIDETONE)?;
        self.call(i, 1, &[level])?;
        Ok(())
    }

    /// Todas las funciones que ofrece el dispositivo, como (índice, identificador).
    pub fn list_features(&mut self) -> Result<Vec<(u8, u16)>, HidppError> {
        let set = self.require(FEATURE_SET)?;
        let count = self.call(set, 0, &[])?[4];
        let mut out = vec![(0, FEATURE_ROOT)];
        for i in 1..=count {
            let r = self.call(set, 1, &[i])?;
            out.push((i, u16::from_be_bytes([r[4], r[5]])));
        }
        Ok(out)
    }
}
