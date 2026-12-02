//! Configuración en un archivo de texto `clave=valor`: sin serde ni TOML,
//! para no añadir dependencias ni peso al ejecutable.

use crate::asus::{dpi_to_register, MAX_STAGES};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub dpi_stages: [u32; 4],
    pub active_stage: u8,
    pub autostart: bool,
    pub start_minimized: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dpi_stages: [400, 800, 1600, 3200],
            active_stage: 1,
            autostart: false,
            start_minimized: false,
        }
    }
}

impl Config {
    pub fn to_text(&self) -> String {
        let d = self.dpi_stages;
        format!(
            "dpi_stages={},{},{},{}\nactive_stage={}\nautostart={}\nstart_minimized={}\n",
            d[0], d[1], d[2], d[3], self.active_stage, self.autostart, self.start_minimized
        )
    }

    /// Tolerante: lo desconocido o roto se ignora y se queda el valor por defecto.
    pub fn from_text(text: &str) -> Self {
        let mut c = Self::default();
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            match key.trim() {
                "dpi_stages" => {
                    if let Some(s) = parse_stages(value) {
                        c.dpi_stages = s;
                    }
                }
                "active_stage" => {
                    if let Ok(n) = value.parse::<u8>() {
                        if n < MAX_STAGES {
                            c.active_stage = n;
                        }
                    }
                }
                "autostart" => {
                    if let Ok(b) = value.parse() {
                        c.autostart = b;
                    }
                }
                "start_minimized" => {
                    if let Ok(b) = value.parse() {
                        c.start_minimized = b;
                    }
                }
                _ => {}
            }
        }
        c
    }
}

fn parse_stages(value: &str) -> Option<[u32; 4]> {
    let parsed: Vec<u32> = value
        .split(',')
        .map(|s| s.trim().parse().ok())
        .collect::<Option<_>>()?;
    let stages: [u32; 4] = parsed.try_into().ok()?;
    stages.iter().all(|&d| dpi_to_register(d).is_ok()).then_some(stages)
}
