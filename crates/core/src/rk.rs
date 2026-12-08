//! Teclado Royal Kludge RK-M75 (258A:0150). El formato sale de una captura real del
//! programa oficial de RK: informes de 20 bytes (ID 0x13) por la interfaz FF02, uso 2.
//!
//! La configuración del teclado son 128 bytes, repartidos en 10 paquetes de 14 bytes
//! (el último lleva 2: la marca 5A A5). Cada paquete es
//! `[0x13, orden, 0x0A, número de paquete, longitud, datos..., suma]`, donde la suma es
//! el total de los bytes anteriores módulo 256. Para leer se envía `13 44 01 ...` y el
//! teclado contesta con los 10 paquetes; para escribir se envían los 10 con la orden 0x04.
//!
//! Al escribir, el teclado devuelve cada paquete idéntico (eco) unos 10 ms después y el
//! programa de RK espera ese eco y unos 25 ms antes de mandar el siguiente.
//!
//! De la configuración solo se conoce el byte 10: modo de luz (0 apagada, 2 respiración).

use crate::transport::{Transport, TransportError};
use std::time::Duration;

pub const REPORT_ID: u8 = 0x13;
pub const CMD_WRITE: u8 = 0x04;
pub const CMD_READ: u8 = 0x44;
pub const FRAME_LEN: usize = 20;
pub const PAGES: usize = 10;
pub const PAGE_LEN: usize = 14;
pub const CONFIG_LEN: usize = 128;
/// Posición del modo de luz dentro de la configuración.
pub const MODE_OFFSET: usize = 10;
const END_MARK: [u8; 2] = [0x5A, 0xA5];
const MAX_READS: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RkError {
    /// La configuración no tiene 128 bytes.
    BadLength,
    /// Falta la marca final: no parece una configuración del teclado.
    BadConfig,
    BadResponse,
    Transport(TransportError),
}

impl From<TransportError> for RkError {
    fn from(e: TransportError) -> Self {
        RkError::Transport(e)
    }
}

pub fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |a, &b| a.wrapping_add(b))
}

/// Orden de leer toda la configuración.
pub fn read_request() -> Vec<u8> {
    let mut f = vec![0u8; FRAME_LEN];
    f[0] = REPORT_ID;
    f[1] = CMD_READ;
    f[2] = 0x01;
    f[19] = checksum(&f[..3]);
    f
}

/// Los 10 paquetes de escritura de una configuración de 128 bytes.
pub fn config_to_pages(config: &[u8]) -> Vec<Vec<u8>> {
    config
        .chunks(PAGE_LEN)
        .enumerate()
        .map(|(i, chunk)| {
            let mut f = vec![0u8; FRAME_LEN];
            f[0] = REPORT_ID;
            f[1] = CMD_WRITE;
            f[2] = PAGES as u8;
            f[3] = i as u8;
            f[4] = chunk.len() as u8;
            f[5..5 + chunk.len()].copy_from_slice(chunk);
            f[19] = checksum(&f[..5 + chunk.len()]);
            f
        })
        .collect()
}

pub struct Keyboard<T: Transport> {
    transport: T,
    /// Pausa entre páginas al escribir (el programa de RK espera unos 25 ms).
    page_delay: Duration,
}

impl<T: Transport> Keyboard<T> {
    pub fn new(transport: T) -> Self {
        Self { transport, page_delay: Duration::from_millis(15) }
    }

    pub fn page_delay(mut self, delay: Duration) -> Self {
        self.page_delay = delay;
        self
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Lee la configuración. Ignora cualquier informe que no sea una página de lectura
    /// (por ejemplo, los ecos de una escritura anterior).
    pub fn read_config(&mut self) -> Result<Vec<u8>, RkError> {
        self.transport.write(&read_request())?;
        let mut pages: Vec<Option<Vec<u8>>> = vec![None; PAGES];
        for _ in 0..MAX_READS {
            let r = self.transport.read()?;
            if r.len() < FRAME_LEN || r[0] != REPORT_ID || r[1] != CMD_READ || r[2] != PAGES as u8 {
                continue;
            }
            let (index, len) = (r[3] as usize, r[4] as usize);
            if index >= PAGES || len > PAGE_LEN {
                continue;
            }
            pages[index] = Some(r[5..5 + len].to_vec());
            if pages.iter().all(Option::is_some) {
                let config: Vec<u8> = pages.into_iter().flatten().flatten().collect();
                if config.len() != CONFIG_LEN || config[CONFIG_LEN - 2..] != END_MARK {
                    return Err(RkError::BadConfig);
                }
                return Ok(config);
            }
        }
        Err(RkError::BadResponse)
    }

    /// Envía una configuración completa (se valida antes de tocar el teclado).
    pub fn write_config(&mut self, config: &[u8]) -> Result<(), RkError> {
        if config.len() != CONFIG_LEN {
            return Err(RkError::BadLength);
        }
        if config[CONFIG_LEN - 2..] != END_MARK {
            return Err(RkError::BadConfig);
        }
        for page in config_to_pages(config) {
            self.transport.write(&page)?;
            self.wait_echo(&page)?;
            if !self.page_delay.is_zero() {
                std::thread::sleep(self.page_delay);
            }
        }
        Ok(())
    }

    /// El teclado devuelve cada página escrita tal cual; hasta que no llega no se
    /// envía la siguiente. Ignora cualquier otro informe.
    fn wait_echo(&mut self, page: &[u8]) -> Result<(), RkError> {
        for _ in 0..MAX_READS {
            if self.transport.read()? == page {
                return Ok(());
            }
        }
        Err(RkError::BadResponse)
    }

    /// Lee la configuración, cambia solo el modo de luz, la escribe y la vuelve a leer.
    /// Devuelve (antes, después) para que quien llama compruebe el resultado.
    pub fn set_light_mode(&mut self, mode: u8) -> Result<(Vec<u8>, Vec<u8>), RkError> {
        let before = self.read_config()?;
        let mut config = before.clone();
        config[MODE_OFFSET] = mode;
        self.write_config(&config)?;
        let after = self.read_config()?;
        Ok((before, after))
    }
}
