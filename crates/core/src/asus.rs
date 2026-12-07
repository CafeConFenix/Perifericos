//! ROG Gladius III Wireless AimPoint (protocolo HID privado de ASUS).
//!
//! Los códigos salen de proyectos de terceros (libratbag, rogdrv-web) y NO
//! están verificados con el ratón real. Por eso no se escribe nada hasta que
//! el ratón responde al saludo (`handshake`).

use crate::transport::{Transport, TransportError};

pub const FRAME_LEN: usize = 64;

pub const GET_PROFILE: u16 = 0x0012;
pub const GET_SETTINGS: u16 = 0x0412;
pub const GET_LED: u16 = 0x0312;
pub const GET_BUTTONS: u16 = 0x0512;
pub const GET_LIFT_OFF: u16 = 0x0612;
pub const GET_BATTERY: u16 = 0x0712;
pub const SET_SETTING: u16 = 0x3151;
/// Escritura de luz (libratbag: 0x2851). Sin verificar con el ratón real.
pub const SET_LED: u16 = 0x2851;
/// Guarda los ajustes en la memoria del ratón.
pub const SAVE: u16 = 0x0350;

const FIELD_ACTIVE_STAGE: u8 = 9;

pub const DPI_MIN: u32 = 100;
pub const DPI_MAX: u32 = 36_000;
pub const DPI_STEP: u32 = 50;
pub const MAX_STAGES: u8 = 4;
/// Zonas de luz del ratón (logo, rueda y base, según los volcados).
pub const LED_ZONES: u8 = 3;

/// Frecuencias de sondeo según el byte 12 de GET_SETTINGS(0). Verificado solo el
/// extremo: con el sondeo al máximo el ratón devuelve 3.
pub const POLLING_HZ: [u16; 4] = [125, 250, 500, 1000];

/// Lectura de una zona de luz. El color (bytes 6-8) coincide con lo visto en el
/// ratón (morado = FF 00 FF); `mode` y `level` se interpretan sin confirmar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Lighting {
    pub mode: u8,
    pub level: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// Un botón del ratón según GET_BUTTONS: código de la función asignada y tipo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ButtonBinding {
    pub code: u8,
    pub kind: u8,
}

/// Nombre de una función de botón. Los tres clics principales son seguros; el resto son
/// los nombres más probables según el orden de la guía del ratón y proyectos de terceros,
/// sin confirmar en el ratón real.
pub fn button_name(code: u8) -> String {
    match code {
        0xF0 => "Clic izquierdo".to_string(),
        0xF1 => "Clic derecho".to_string(),
        0xF2 => "Clic de la rueda".to_string(),
        0xE4 => "Atrás (probable)".to_string(),
        0xE5 => "Adelante (probable)".to_string(),
        0xE6 => "Botón DPI (probable)".to_string(),
        0xE8 => "Rueda arriba (probable)".to_string(),
        0xE9 => "Rueda abajo (probable)".to_string(),
        other => format!("Función {other:#04X}"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsusError {
    InvalidDpi(u32),
    InvalidStage(u8),
    InvalidZone(u8),
    InvalidPolling(u16),
    /// Se intentó escribir antes de que el ratón respondiera al saludo.
    NotVerified,
    /// El ratón respondió, pero no con lo esperado.
    BadResponse,
    Transport(TransportError),
}

impl From<TransportError> for AsusError {
    fn from(e: TransportError) -> Self {
        AsusError::Transport(e)
    }
}

pub fn dpi_to_register(dpi: u32) -> Result<u16, AsusError> {
    if !(DPI_MIN..=DPI_MAX).contains(&dpi) || dpi % DPI_STEP != 0 {
        return Err(AsusError::InvalidDpi(dpi));
    }
    Ok(((dpi - DPI_STEP) / DPI_STEP) as u16)
}

pub fn register_to_dpi(register: u16) -> u32 {
    register as u32 * DPI_STEP + DPI_STEP
}

/// Trama de 64 bytes: código en little-endian, parámetros y relleno de ceros.
pub fn build_frame(code: u16, params: &[u8]) -> Vec<u8> {
    let mut frame = vec![0u8; FRAME_LEN];
    frame[..2].copy_from_slice(&code.to_le_bytes());
    let n = params.len().min(FRAME_LEN - 2);
    frame[2..2 + n].copy_from_slice(&params[..n]);
    frame
}

/// Cómo se coloca el valor en SET_SETTING: justo tras el campo (compacto, el
/// documentado) o tras un byte a cero (rellenado, variante por si el compacto no se aplica).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SetLayout {
    #[default]
    Compact,
    Padded,
}

pub struct Gladius3<T: Transport> {
    transport: T,
    verified: bool,
    layout: SetLayout,
}

impl<T: Transport> Gladius3<T> {
    pub fn new(transport: T) -> Self {
        Self { transport, verified: false, layout: SetLayout::Compact }
    }

    pub fn set_layout(&mut self, layout: SetLayout) {
        self.layout = layout;
    }

    /// Frecuencia de sondeo (campo 4, índice en `POLLING_HZ`).
    pub fn set_polling_hz(&mut self, hz: u16) -> Result<(), AsusError> {
        self.ensure_verified()?;
        let index = POLLING_HZ.iter().position(|&h| h == hz).ok_or(AsusError::InvalidPolling(hz))?;
        self.set_setting(4, index as u16)
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Pide los ajustes y comprueba que la respuesta repite el código.
    pub fn handshake(&mut self) -> Result<(), AsusError> {
        self.verified = false;
        self.transport.write(&build_frame(GET_SETTINGS, &[2]))?;
        let reply = self.transport.read()?;
        if reply.len() >= 2 && reply[..2] == GET_SETTINGS.to_le_bytes() {
            self.verified = true;
            Ok(())
        } else {
            Err(AsusError::BadResponse)
        }
    }

    pub fn set_dpi_stage(&mut self, stage: u8, dpi: u32) -> Result<(), AsusError> {
        self.ensure_verified()?;
        if stage >= MAX_STAGES {
            return Err(AsusError::InvalidStage(stage));
        }
        let value = dpi_to_register(dpi)?;
        self.set_setting(stage, value)
    }

    pub fn set_active_stage(&mut self, stage: u8) -> Result<(), AsusError> {
        self.ensure_verified()?;
        if stage >= MAX_STAGES {
            return Err(AsusError::InvalidStage(stage));
        }
        self.set_setting(FIELD_ACTIVE_STAGE, stage as u16)
    }

    /// Porcentaje de batería: byte 4 de la respuesta a GET_BATTERY.
    pub fn read_battery(&mut self) -> Result<u8, AsusError> {
        let reply = self.query(GET_BATTERY, &[])?;
        match reply.get(4) {
            Some(&p) if p <= 100 => Ok(p),
            _ => Err(AsusError::BadResponse),
        }
    }

    /// Etapa de DPI activa (0-3): byte 11 de la respuesta a GET_PROFILE, con base 1.
    pub fn read_active_stage(&mut self) -> Result<u8, AsusError> {
        let reply = self.query(GET_PROFILE, &[])?;
        match reply.get(11) {
            Some(&b) if (1..=MAX_STAGES).contains(&b) => Ok(b - 1),
            _ => Err(AsusError::BadResponse),
        }
    }

    /// DPI de las 4 etapas: GET_SETTINGS(2) devuelve pares X/Y (u16 LE) desde el byte 4.
    pub fn read_dpi_stages(&mut self) -> Result<[u32; 4], AsusError> {
        let reply = self.query(GET_SETTINGS, &[2])?;
        let mut stages = [0u32; 4];
        for (i, stage) in stages.iter_mut().enumerate() {
            let at = 4 + i * 4;
            let bytes = reply.get(at..at + 2).ok_or(AsusError::BadResponse)?;
            let dpi = register_to_dpi(u16::from_le_bytes([bytes[0], bytes[1]]));
            if !(DPI_MIN..=DPI_MAX).contains(&dpi) {
                return Err(AsusError::BadResponse);
            }
            *stage = dpi;
        }
        Ok(stages)
    }

    /// Frecuencia de sondeo en Hz: byte 12 de GET_SETTINGS(0).
    pub fn read_polling_hz(&mut self) -> Result<u16, AsusError> {
        let reply = self.query(GET_SETTINGS, &[0])?;
        reply
            .get(12)
            .and_then(|&v| POLLING_HZ.get(v as usize))
            .copied()
            .ok_or(AsusError::BadResponse)
    }

    pub fn read_lighting(&mut self, zone: u8) -> Result<Lighting, AsusError> {
        if zone >= LED_ZONES {
            return Err(AsusError::InvalidZone(zone));
        }
        let reply = self.query(GET_LED, &[zone])?;
        match reply.get(4..9) {
            Some(&[mode, level, r, g, b]) => Ok(Lighting { mode, level, r, g, b }),
            _ => Err(AsusError::BadResponse),
        }
    }

    /// Escribe una zona de luz (modo, nivel y color). Después hay que leerla para comprobar
    /// que el ratón hizo caso y guardar.
    pub fn set_lighting(&mut self, zone: u8, l: Lighting) -> Result<(), AsusError> {
        self.ensure_verified()?;
        if zone >= LED_ZONES {
            return Err(AsusError::InvalidZone(zone));
        }
        self.transport.write(&build_frame(SET_LED, &[zone, 0, l.mode, l.level, l.r, l.g, l.b]))?;
        Ok(())
    }

    /// Botones y la función asignada a cada uno (pares código/tipo desde el byte 4).
    pub fn read_buttons(&mut self) -> Result<Vec<ButtonBinding>, AsusError> {
        let reply = self.query(GET_BUTTONS, &[])?;
        let data = reply.get(4..).ok_or(AsusError::BadResponse)?;
        Ok(data
            .chunks_exact(2)
            .take_while(|p| p[0] != 0 || p[1] != 0)
            .map(|p| ButtonBinding { code: p[0], kind: p[1] })
            .collect())
    }

    pub fn save(&mut self) -> Result<(), AsusError> {
        self.ensure_verified()?;
        self.transport.write(&build_frame(SAVE, &[]))?;
        Ok(())
    }

    /// Consulta de diagnóstico: devuelve la respuesta tal cual, sin comprobar nada.
    /// Solo debe usarse con códigos de lectura (`GET_*`).
    pub fn raw_query(&mut self, code: u16, params: &[u8]) -> Result<Vec<u8>, AsusError> {
        self.ensure_verified()?;
        self.transport.write(&build_frame(code, params))?;
        Ok(self.transport.read()?)
    }

    /// Envía una consulta y devuelve la respuesta si repite el código.
    fn query(&mut self, code: u16, params: &[u8]) -> Result<Vec<u8>, AsusError> {
        self.ensure_verified()?;
        self.transport.write(&build_frame(code, params))?;
        // Una escritura previa puede haber dejado confirmaciones sueltas: se descartan.
        for attempt in 0..4 {
            let reply = match self.transport.read() {
                Ok(r) => r,
                Err(e) if attempt == 0 => return Err(e.into()),
                Err(_) => return Err(AsusError::BadResponse),
            };
            if reply.len() >= 2 && reply[..2] == code.to_le_bytes() {
                return Ok(reply);
            }
        }
        Err(AsusError::BadResponse)
    }

    fn ensure_verified(&self) -> Result<(), AsusError> {
        if self.verified { Ok(()) } else { Err(AsusError::NotVerified) }
    }

    fn set_setting(&mut self, field: u8, value: u16) -> Result<(), AsusError> {
        let v = value.to_le_bytes();
        let params: Vec<u8> = match self.layout {
            SetLayout::Compact => vec![field, v[0], v[1]],
            SetLayout::Padded => vec![field, 0, v[0], v[1]],
        };
        self.transport.write(&build_frame(SET_SETTING, &params))?;
        Ok(())
    }
}
