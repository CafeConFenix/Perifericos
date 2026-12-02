//! Transporte real sobre hidapi y enumeración de interfaces HID.

use hidapi::{HidApi, HidDevice};
use periferico_core::registry::{identify, DeviceId};
use periferico_core::transport::{Transport, TransportError};
use std::ffi::CString;

pub struct HidTransport(pub HidDevice);

impl Transport for HidTransport {
    fn write(&mut self, data: &[u8]) -> Result<(), TransportError> {
        // En Windows, hidapi exige el ID de informe delante (0 = sin numerar).
        let mut buf = Vec::with_capacity(data.len() + 1);
        buf.push(0u8);
        buf.extend_from_slice(data);
        self.0.write(&buf).map(|_| ()).map_err(|e| TransportError::Io(e.to_string()))
    }

    fn read(&mut self) -> Result<Vec<u8>, TransportError> {
        let mut buf = [0u8; 64];
        match self.0.read_timeout(&mut buf, 500) {
            Ok(0) => Err(TransportError::NoResponse),
            Ok(n) => Ok(buf[..n].to_vec()),
            Err(e) => Err(TransportError::Io(e.to_string())),
        }
    }
}

/// Una interfaz HID tal como la ve Windows (para la pestaña de prueba).
pub struct RawIface {
    pub vid: u16,
    pub pid: u16,
    pub usage_page: u16,
    pub usage: u16,
    pub interface: i32,
    pub name: String,
    pub recognized: bool,
}

/// Un dispositivo reconocido y la ruta de la interfaz con la que hablarle.
pub struct Found {
    pub id: DeviceId,
    pub path: CString,
}

pub struct Scan {
    pub found: Vec<Found>,
    pub raw: Vec<RawIface>,
}

pub fn scan(api: &mut Option<HidApi>) -> Scan {
    if let Some(a) = api.as_mut() {
        let _ = a.refresh_devices();
    } else {
        *api = HidApi::new().ok();
    }
    let mut out = Scan { found: Vec::new(), raw: Vec::new() };
    let Some(api) = api.as_ref() else { return out };

    for info in api.device_list() {
        let id = identify(info.vendor_id(), info.product_id());
        out.raw.push(RawIface {
            vid: info.vendor_id(),
            pid: info.product_id(),
            usage_page: info.usage_page(),
            usage: info.usage(),
            interface: info.interface_number(),
            name: info.product_string().unwrap_or("").to_string(),
            recognized: id.is_some(),
        });

        let Some(id) = id else { continue };
        // Un dispositivo por tipo; se prefiere la interfaz de control del driver.
        let preferred = id.control_usage_page == Some(info.usage_page());
        match out.found.iter().position(|f| f.id == id) {
            None => out.found.push(Found { id, path: info.path().to_owned() }),
            Some(i) if preferred => out.found[i].path = info.path().to_owned(),
            _ => {}
        }
    }
    out
}
