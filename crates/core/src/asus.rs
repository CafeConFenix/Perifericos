//! ROG Gladius III Wireless AimPoint (protocolo HID privado de ASUS).
//!
//! Los códigos salen de proyectos de terceros (libratbag, rogdrv-web) y NO
//! están verificados con el ratón real. Por eso no se escribe nada hasta que
//! el ratón responde al saludo (`handshake`).

use crate::transport::{Transport, TransportError};

pub const FRAME_LEN: usize = 64;

pub const GET_PROFILE: u16 = 0x0012;
pub const GET_SETTINGS: u16 = 0x0412;
pub const SET_SETTING: u16 = 0x3151;

const FIELD_ACTIVE_STAGE: u8 = 9;

pub const DPI_MIN: u32 = 100;
pub const DPI_MAX: u32 = 36_000;
pub const DPI_STEP: u32 = 50;
pub const MAX_STAGES: u8 = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AsusError {
    InvalidDpi(u32),
    InvalidStage(u8),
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

pub struct Gladius3<T: Transport> {
    transport: T,
    verified: bool,
}

impl<T: Transport> Gladius3<T> {
    pub fn new(transport: T) -> Self {
        Self { transport, verified: false }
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

    fn ensure_verified(&self) -> Result<(), AsusError> {
        if self.verified { Ok(()) } else { Err(AsusError::NotVerified) }
    }

    fn set_setting(&mut self, field: u8, value: u16) -> Result<(), AsusError> {
        let v = value.to_le_bytes();
        self.transport.write(&build_frame(SET_SETTING, &[field, v[0], v[1]]))?;
        Ok(())
    }
}
