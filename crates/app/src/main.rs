#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod autostart;
mod hid;
mod theme;

use eframe::egui::{self, RichText};
use hidapi::HidApi;
use periferico_core::asus::{Gladius3, DPI_MAX, DPI_MIN, DPI_STEP};
use periferico_core::config::Config;
use periferico_core::model::{features, Feature, Status};
use periferico_core::registry::DeviceKind;
use std::ffi::CString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SCAN_EVERY: Duration = Duration::from_secs(3);

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Devices,
    HardwareTest,
    Settings,
}

struct App {
    cfg: Config,
    cfg_path: PathBuf,
    page: Page,
    api: Option<HidApi>,
    scan: hid::Scan,
    last_scan: Instant,
    message: Option<(bool, String)>,
    minimize_on_start: bool,
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Perifericos").join("config.txt")
}

fn main() -> eframe::Result {
    let cfg_path = config_path();
    let cfg = std::fs::read_to_string(&cfg_path).map(|t| Config::from_text(&t)).unwrap_or_default();
    let minimized = cfg.start_minimized || std::env::args().any(|a| a == "--minimized");

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Periféricos")
            .with_inner_size([980.0, 640.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Periféricos",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let mut api = None;
            let scan = hid::scan(&mut api);
            Ok(Box::new(App {
                cfg,
                cfg_path,
                page: Page::Devices,
                api,
                scan,
                last_scan: Instant::now(),
                message: None,
                minimize_on_start: minimized,
            }))
        }),
    )
}

impl App {
    fn save(&self) {
        if let Some(dir) = self.cfg_path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&self.cfg_path, self.cfg.to_text());
    }

    fn apply_mouse(&mut self, path: &CString) {
        let result = (|| -> Result<(), String> {
            let api = self.api.as_ref().ok_or("No se puede acceder a los dispositivos HID")?;
            let dev = api.open_path(path).map_err(|e| e.to_string())?;
            let mut mouse = Gladius3::new(hid::HidTransport(dev));
            mouse.handshake().map_err(|e| format!("El ratón no respondió como se esperaba ({e:?})"))?;
            for (i, dpi) in self.cfg.dpi_stages.iter().enumerate() {
                mouse.set_dpi_stage(i as u8, *dpi).map_err(|e| format!("{e:?}"))?;
            }
            mouse.set_active_stage(self.cfg.active_stage).map_err(|e| format!("{e:?}"))
        })();
        self.message = Some(match result {
            Ok(()) => (true, "DPI aplicados al ratón".to_string()),
            Err(e) => (false, e),
        });
        self.save();
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.label(RichText::new("Periféricos").size(18.0).strong());
        ui.label(RichText::new("BETA · v0.1.0").size(11.0).color(theme::MUTED));
        ui.add_space(14.0);
        for (page, label) in [
            (Page::Devices, "Dispositivos"),
            (Page::HardwareTest, "Prueba de hardware"),
            (Page::Settings, "Configuración"),
        ] {
            let active = self.page == page;
            let text = RichText::new(label).size(14.0).strong().color(if active { theme::TEXT } else { theme::MUTED });
            let button = egui::Button::new(text)
                .fill(if active { theme::ITEM_ACTIVE } else { egui::Color32::TRANSPARENT })
                .stroke(egui::Stroke::NONE)
                .min_size(egui::vec2(ui.available_width(), 34.0));
            if ui.add(button).clicked() {
                self.page = page;
            }
        }
    }

    fn page_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
        ui.add_space(6.0);
        ui.label(RichText::new(title).size(24.0).strong());
        ui.label(RichText::new(subtitle).color(theme::MUTED));
        ui.add_space(12.0);
    }

    fn devices_page(&mut self, ui: &mut egui::Ui) {
        let n = self.scan.found.len();
        let subtitle = if n == 0 { "Conecta tu dispositivo.".to_string() } else { format!("{n} conectado(s).") };
        Self::page_title(ui, "Dispositivos", &subtitle);

        if let Some((ok, text)) = &self.message {
            let color = if *ok { theme::ACCENT } else { theme::WARN };
            ui.label(RichText::new(text).color(color));
        }

        let mut to_apply: Option<CString> = None;
        for kind in [DeviceKind::Mouse, DeviceKind::Keyboard, DeviceKind::Headset] {
            let found = self.scan.found.iter().find(|f| f.id.kind == kind).map(|f| (f.id.name, f.path.clone()));
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                match (&found, kind) {
                    (Some((name, path)), DeviceKind::Mouse) => {
                        ui.label(RichText::new(*name).size(18.0).strong());
                        self.mouse_controls(ui, path, &mut to_apply);
                    }
                    (Some((name, _)), _) => {
                        ui.label(RichText::new(*name).size(18.0).strong());
                    }
                    (None, _) => {
                        let (title, hint) = match kind {
                            DeviceKind::Mouse => ("Ratón no detectado", "Conecta el receptor o el cable del ROG Gladius III."),
                            DeviceKind::Keyboard => ("Teclado no soportado todavía", "Del RK-M75 aún faltan sus IDs USB y su protocolo."),
                            DeviceKind::Headset => ("Cascos no detectados", "Conecta el receptor de los Logitech G733."),
                        };
                        ui.label(RichText::new(title).size(18.0).strong());
                        ui.label(RichText::new(hint).color(theme::MUTED));
                    }
                }
                ui.add_space(4.0);
                for (feature, status) in features(kind) {
                    if kind == DeviceKind::Mouse && feature == Feature::Dpi && found.is_some() {
                        continue;
                    }
                    let (tag, color) = match status {
                        Status::Ready => ("listo", theme::ACCENT),
                        Status::Pending => ("pendiente", theme::MUTED),
                    };
                    ui.horizontal(|ui| {
                        ui.label(feature_name(feature));
                        ui.label(RichText::new(tag).color(color).size(12.0));
                    });
                }
            });
            ui.add_space(8.0);
        }
        if let Some(path) = to_apply {
            self.apply_mouse(&path);
        }
    }

    fn mouse_controls(&mut self, ui: &mut egui::Ui, path: &CString, to_apply: &mut Option<CString>) {
        ui.label(RichText::new("Etapas de DPI").color(theme::MUTED));
        let mut changed = false;
        for i in 0..self.cfg.dpi_stages.len() {
            ui.horizontal(|ui| {
                changed |= ui.radio_value(&mut self.cfg.active_stage, i as u8, format!("Etapa {}", i + 1)).changed();
                let dpi = &mut self.cfg.dpi_stages[i];
                let r = ui.add(egui::DragValue::new(dpi).range(DPI_MIN..=DPI_MAX).speed(DPI_STEP as f64).suffix(" DPI"));
                if r.changed() {
                    *dpi = (*dpi / DPI_STEP) * DPI_STEP;
                    changed = true;
                }
            });
        }
        if changed {
            self.save();
        }
        let apply = egui::Button::new(RichText::new("Aplicar al ratón").strong().color(theme::ON_ACCENT))
            .fill(theme::ACCENT)
            .min_size(egui::vec2(200.0, 36.0));
        if ui.add(apply).clicked() {
            *to_apply = Some(path.clone());
        }
    }

    fn hardware_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Prueba de hardware", "Interfaces HID que ve Windows. Si algo no se detecta, aquí se ve por qué.");
        if ui.button("Volver a buscar").clicked() {
            self.scan = hid::scan(&mut self.api);
            self.last_scan = Instant::now();
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("raw").striped(true).num_columns(5).show(ui, |ui| {
                for h in ["VID:PID", "Página de uso", "Uso", "Interfaz", "Nombre"] {
                    ui.label(RichText::new(h).color(theme::MUTED));
                }
                ui.end_row();
                for r in &self.scan.raw {
                    let color = if r.recognized { theme::ACCENT } else { theme::TEXT };
                    ui.label(RichText::new(format!("{:04X}:{:04X}", r.vid, r.pid)).color(color));
                    ui.label(format!("{:#06X}", r.usage_page));
                    ui.label(format!("{:#06X}", r.usage));
                    ui.label(r.interface.to_string());
                    ui.label(&r.name);
                    ui.end_row();
                }
            });
        });
    }

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Configuración", "Ajustes de la aplicación.");
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if ui.checkbox(&mut self.cfg.autostart, "Iniciar con Windows").changed() {
                let enabled = self.cfg.autostart;
                self.message = autostart::set(enabled).err().map(|e| (false, format!("No se pudo cambiar el inicio con Windows: {e}")));
                self.save();
            }
            if ui.checkbox(&mut self.cfg.start_minimized, "Arrancar minimizada").changed() {
                self.save();
            }
            ui.label(RichText::new(self.cfg_path.display().to_string()).size(12.0).color(theme::MUTED));
        });
    }
}

fn feature_name(f: Feature) -> &'static str {
    match f {
        Feature::Dpi => "DPI",
        Feature::PollingRate => "Frecuencia de sondeo",
        Feature::Lighting => "Iluminación",
        Feature::Battery => "Batería",
        Feature::Buttons => "Botones",
        Feature::Sidetone => "Sidetone (oírte en los cascos)",
        Feature::Remap => "Reasignar teclas",
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.minimize_on_start {
            self.minimize_on_start = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
        }

        // Reposo: sin eventos no se repinta; solo se busca cambios de conexión cada pocos segundos.
        if self.last_scan.elapsed() >= SCAN_EVERY {
            self.scan = hid::scan(&mut self.api);
            self.last_scan = Instant::now();
        }
        ctx.request_repaint_after(SCAN_EVERY);

        egui::SidePanel::left("nav")
            .exact_width(220.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::SIDEBAR).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| self.sidebar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::same(24)))
            .show(ctx, |ui| match self.page {
                Page::Devices => egui::ScrollArea::vertical().show(ui, |ui| self.devices_page(ui)).inner,
                Page::HardwareTest => self.hardware_page(ui),
                Page::Settings => self.settings_page(ui),
            });
    }
}
