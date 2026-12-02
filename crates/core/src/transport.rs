//! Lo único que habla con el hardware. Los drivers dependen de este trait,
//! así se prueban sin dispositivos conectados.

use std::collections::VecDeque;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    /// No hay respuesta (dispositivo desconectado, dormido o sin datos).
    NoResponse,
    Io(String),
}

pub trait Transport {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError>;
    fn read(&mut self) -> Result<Vec<u8>, TransportError>;
}

/// Transporte de pruebas: guarda lo escrito y devuelve respuestas preparadas.
#[derive(Default)]
pub struct MockTransport {
    pub written: Vec<Vec<u8>>,
    pub responses: VecDeque<Vec<u8>>,
}

impl Transport for MockTransport {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError> {
        self.written.push(data.to_vec());
        Ok(())
    }

    fn read(&mut self) -> Result<Vec<u8>, TransportError> {
        self.responses.pop_front().ok_or(TransportError::NoResponse)
    }
}
