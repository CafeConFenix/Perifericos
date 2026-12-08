#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod autostart;
mod diag;
mod hid;
mod theme;
mod updater;
mod tray;

use eframe::egui::{self, RichText};
use hidapi::HidApi;
use periferico_core::asus::{button_name, ButtonBinding, Gladius3, Lighting, SetLayout, DPI_MAX, DPI_MIN, DPI_STEP};
use periferico_core::config::Config;
use periferico_core::hidpp::{voltage_to_percent, Equalizer, G733};
use periferico_core::model::{features, Feature, Status};
use periferico_core::registry::DeviceKind;
use periferico_core::rk::{Keyboard as RkKeyboard, CONFIG_LEN, MODE_OFFSET};
use std::ffi::CString;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const SCAN_EVERY: Duration = Duration::from_secs(3);

/// Icono de 64x64 en RGBA crudo (generado desde assets/icon.svg).
pub const ICON_RGBA: &[u8] = include_bytes!("../assets/icon64.rgba");
pub const ICON_SIZE: u32 = 64;

/// En el release lo fija el workflow (APP_VERSION); en local, la versión del paquete.
fn version() -> &'static str {
    option_env!("APP_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Home,
    Device(DeviceKind),
    HardwareTest,
    Settings,
}

enum MouseAction {
    Apply(CString),
    Refresh(CString),
    SetPolling(CString, u16),
    SetLight(CString),
}

/// Lo que se lee del ratón de una vez (cada dato puede faltar por separado).
struct MouseInfo {
    battery: Option<u8>,
    stage: Option<u8>,
    dpi: Option<[u32; 4]>,
    polling: Option<u16>,
    light: Option<Lighting>,
    buttons: Option<Vec<ButtonBinding>>,
}

#[derive(Clone, Copy, PartialEq)]
enum LightEffect {
    Fixed,
    Breathing,
    Cycle,
}

enum KeyboardAction {
    Refresh(CString),
    ApplyMode(CString),
    Restore(CString),
}

enum HeadsetAction {
    ApplySidetone(CString),
    LightColor(CString, LightEffect),
    LightOff(CString),
    ApplyEq(CString),
    Refresh(CString),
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
    logo: egui::TextureHandle,
    photos: [(egui::TextureHandle, egui::Vec2); 3], // ratón, teclado, cascos
    mouse_seen: bool,
    mouse_battery: Option<u8>,
    mouse_polling: Option<u16>,
    /// Formato de escritura que ha funcionado (se prueba el compacto y luego el rellenado).
    mouse_layout: SetLayout,
    mouse_light: Option<Lighting>,
    mouse_buttons: Vec<ButtonBinding>,
    light_mode: u8,
    light_color: [u8; 3],
    headset_seen: bool,
    headset_battery_mv: Option<u16>,
    sidetone: u8,
    headset_color: [u8; 3],
    headset_effect: LightEffect,
    headset_eq: Option<Equalizer>,
    kb_config: Option<Vec<u8>>,
    update: updater::UpdateState,
    update_rx: Option<std::sync::mpsc::Receiver<updater::UpdateMsg>>,
    kb_mode: u8,
    eq_gains: Vec<i8>,
    /// Texto del último volcado de diagnóstico.
    dump: String,
    /// Último volcado de cada dispositivo, para señalar qué bytes cambian entre dos.
    last_mouse_dump: Option<diag::Dump>,
    last_keyboard_dump: Option<diag::Dump>,
    /// Debe seguir vivo mientras la app esté abierta o el icono desaparece.
    tray: Option<tray_icon::TrayIcon>,
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    base.join("Perifericos").join("config.txt")
}

fn main() -> eframe::Result {
    let cfg_path = config_path();
    let cfg = std::fs::read_to_string(&cfg_path).map(|t| Config::from_text(&t)).unwrap_or_default();
    let minimized = cfg.start_minimized || std::env::args().any(|a| a == "--minimized");

    let icon = egui::IconData { rgba: ICON_RGBA.to_vec(), width: ICON_SIZE, height: ICON_SIZE };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Periféricos")
            .with_icon(icon)
            .with_inner_size([980.0, 640.0])
            .with_min_inner_size([760.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Periféricos",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let logo = cc.egui_ctx.load_texture(
                "logo",
                egui::ColorImage::from_rgba_unmultiplied([ICON_SIZE as usize; 2], ICON_RGBA),
                egui::TextureOptions::LINEAR,
            );
            let photo = |name: &str, rgba: &[u8], w: usize, h: usize| {
                let tex = cc.egui_ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied([w, h], rgba), egui::TextureOptions::LINEAR);
                (tex, egui::vec2(w as f32, h as f32))
            };
            let photos = [
                photo("mouse", include_bytes!("../assets/mouse.rgba"), 142, 150),
                photo("keyboard", include_bytes!("../assets/keyboard.rgba"), 200, 79),
                photo("headset", include_bytes!("../assets/headset.rgba"), 92, 150),
            ];
            updater::cleanup();
            let (update, update_rx) = if updater::configured() {
                (updater::UpdateState::Checking, Some(updater::spawn_check(cc.egui_ctx.clone(), version())))
            } else {
                (updater::UpdateState::Idle, None)
            };
            let mut api = None;
            let scan = hid::scan(&mut api);
            Ok(Box::new(App {
                cfg,
                cfg_path,
                page: Page::Home,
                api,
                scan,
                last_scan: Instant::now(),
                message: None,
                minimize_on_start: minimized,
                logo,
                photos,
                mouse_seen: false,
                mouse_battery: None,
                mouse_polling: None,
                mouse_layout: SetLayout::Padded,
                mouse_light: None,
                mouse_buttons: Vec::new(),
                light_mode: 1,
                light_color: [0xFF, 0x00, 0xFF],
                headset_seen: false,
                headset_battery_mv: None,
                sidetone: 0,
                headset_color: [0x00, 0xE6, 0x76],
                headset_effect: LightEffect::Fixed,
                headset_eq: None,
                kb_config: None,
                update,
                update_rx,
                kb_mode: 2,
                eq_gains: Vec::new(),
                dump: String::new(),
                last_mouse_dump: None,
                last_keyboard_dump: None,
                tray: tray::build(cc.egui_ctx.clone()),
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

    fn rescan(&mut self) {
        self.scan = hid::scan(&mut self.api);
        self.last_scan = Instant::now();
    }

    fn mouse_path(&self) -> Option<CString> {
        self.scan.found.iter().find(|f| f.id.kind == DeviceKind::Mouse).map(|f| f.path.clone())
    }

    /// Lee el estado del ratón una vez al aparecer, y se olvida de él al desconectarse.
    fn sync_mouse(&mut self) {
        match self.mouse_path() {
            Some(path) if !self.mouse_seen => {
                self.mouse_seen = true;
                self.read_mouse(&path);
            }
            None => {
                self.mouse_seen = false;
                self.mouse_battery = None;
                self.mouse_polling = None;
                self.mouse_light = None;
            }
            _ => {}
        }
    }

    fn headset_path(&self) -> Option<CString> {
        self.scan.found.iter().find(|f| f.id.kind == DeviceKind::Headset).map(|f| f.path.clone())
    }

    /// Igual que con el ratón: se lee una vez al aparecer y se olvida al desconectarse.
    fn sync_headset(&mut self) {
        match self.headset_path() {
            Some(path) if !self.headset_seen => {
                self.headset_seen = true;
                self.read_headset(&path);
            }
            None => {
                self.headset_seen = false;
                self.headset_battery_mv = None;
                self.headset_eq = None;
            }
            _ => {}
        }
    }

    fn open_headset(&self, path: &CString) -> Result<G733<hid::HidTransport>, String> {
        let api = self.api.as_ref().ok_or("No se puede acceder a los dispositivos HID")?;
        let dev = api.open_path(path).map_err(|e| e.to_string())?;
        Ok(G733::new(hid::HidTransport::numbered(dev)))
    }

    fn read_headset(&mut self, path: &CString) {
        let result = self.open_headset(path).map(|mut g| {
            let battery = g.battery().ok().map(|b| b.millivolts);
            (battery, g.sidetone().ok(), g.equalizer().ok())
        });
        match result {
            Ok((battery, sidetone, eq)) => {
                self.headset_battery_mv = battery;
                if let Some(eq) = eq {
                    self.eq_gains = eq.gains.clone();
                    self.headset_eq = Some(eq);
                }
                if let Some(s) = sidetone {
                    self.sidetone = s;
                }
                if battery.is_none() && sidetone.is_none() {
                    self.message = Some((false, "Los cascos no respondieron a la batería ni al sidetone. Usa el volcado de la pestaña Prueba de hardware.".to_string()));
                }
            }
            Err(e) => self.message = Some((false, format!("No se pudo leer los cascos: {e}"))),
        }
    }

    /// Escribe las ganancias del ecualizador y las lee de vuelta para comprobarlas.
    fn apply_eq(&mut self, path: &CString) {
        let wanted = self.eq_gains.clone();
        let result = self.open_headset(path).and_then(|mut g| {
            g.set_equalizer(&wanted).map_err(|e| format!("{e:?}"))?;
            std::thread::sleep(std::time::Duration::from_millis(150));
            g.equalizer().map_err(|e| format!("no se pudo leer de vuelta: {e:?}"))
        });
        self.message = Some(match result {
            Ok(eq) if eq.gains == wanted => {
                self.headset_eq = Some(eq);
                (true, "Ecualizador aplicado y verificado".to_string())
            }
            Ok(eq) => {
                let got = eq.gains.clone();
                self.headset_eq = Some(eq);
                (false, format!("Los cascos informan de {got:?} en vez de {wanted:?}"))
            }
            Err(e) => (false, format!("No se pudo ajustar el ecualizador: {e}")),
        });
    }

    fn apply_sidetone(&mut self, path: &CString) {
        let level = self.sidetone;
        let result = self.open_headset(path).and_then(|mut g| g.set_sidetone(level).map_err(|e| format!("{e:?}")));
        self.message = Some(match result {
            Ok(()) => (true, format!("Sidetone ajustado a {level}")),
            Err(e) => (false, format!("No se pudo ajustar el sidetone: {e}")),
        });
    }

    fn apply_headset_light(&mut self, path: &CString, color: Option<[u8; 3]>, effect: LightEffect) {
        let result = self.open_headset(path).and_then(|mut g| {
            for zone in 0..periferico_core::hidpp::LED_ZONES {
                let sent = match (color, effect) {
                    (Some([r, gr, b]), LightEffect::Fixed) => g.set_light_color(zone, r, gr, b),
                    (Some([r, gr, b]), LightEffect::Breathing) => g.set_light_breathing(zone, r, gr, b, 4000),
                    (Some(_), LightEffect::Cycle) => g.set_light_cycle(zone, 5000),
                    (None, _) => g.set_light_off(zone),
                };
                sent.map_err(|e| format!("zona {zone}: {e:?}"))?;
            }
            Ok(())
        });
        self.message = Some(match result {
            Ok(()) if color.is_some() => (true, "Efecto enviado a las dos zonas; mira si cambian los cascos".to_string()),
            Ok(()) => (true, "Luces apagadas (orden enviada); mira si cambian los cascos".to_string()),
            Err(e) => (false, format!("No se pudieron cambiar las luces: {e}")),
        });
    }

    fn read_mouse(&mut self, path: &CString) {
        let result = (|| -> Result<MouseInfo, String> {
            let api = self.api.as_ref().ok_or("No se puede acceder a los dispositivos HID")?;
            let dev = api.open_path(path).map_err(|e| e.to_string())?;
            let mut mouse = Gladius3::new(hid::HidTransport::unnumbered(dev));
            mouse.handshake().map_err(|e| format!("el ratón no respondió ({e:?})"))?;
            Ok(MouseInfo {
                battery: mouse.read_battery().ok(),
                stage: mouse.read_active_stage().ok(),
                dpi: mouse.read_dpi_stages().ok(),
                polling: mouse.read_polling_hz().ok(),
                light: mouse.read_lighting(0).ok(),
                buttons: mouse.read_buttons().ok(),
            })
        })();
        match result {
            Ok(info) => {
                self.mouse_battery = info.battery;
                self.mouse_polling = info.polling;
                self.mouse_light = info.light;
                if let Some(l) = info.light {
                    self.light_mode = l.mode;
                    self.light_color = [l.r, l.g, l.b];
                }
                if let Some(b) = info.buttons {
                    self.mouse_buttons = b;
                }
                // El ratón guarda sus ajustes: lo que dice él manda sobre lo guardado aquí.
                if let Some(s) = info.stage {
                    self.cfg.active_stage = s;
                }
                if let Some(d) = info.dpi {
                    self.cfg.dpi_stages = d;
                }
                self.save();
            }
            Err(e) => self.message = Some((false, format!("No se pudo leer el ratón: {e}"))),
        }
    }

    fn apply_mouse(&mut self, path: &CString) {
        let wanted = self.cfg.dpi_stages;
        let mut layout = self.mouse_layout;
        let mut outcome = self.try_apply_dpi(path, layout);
        // Si el ratón no hizo caso, se reintenta con el otro formato de escritura.
        if matches!(&outcome, Ok((_, Some(read))) if *read != wanted) {
            let other = if layout == SetLayout::Compact { SetLayout::Padded } else { SetLayout::Compact };
            let retry = self.try_apply_dpi(path, other);
            if matches!(&retry, Ok((_, Some(read))) if *read == wanted) {
                layout = other;
                outcome = retry;
            }
        }
        if matches!(&outcome, Ok((_, Some(read))) if *read == wanted) {
            self.mouse_layout = layout;
        }
        self.message = Some(match outcome {
            Ok((saved, Some(read))) if read == wanted => {
                let tail = if saved { " y guardados en el ratón" } else { " (no se pudieron guardar en el ratón)" };
                (true, format!("DPI aplicados y verificados{tail} (formato {layout:?})"))
            }
            Ok((_, Some(read))) => (false, format!("El ratón informa de {read:?} en vez de {wanted:?} con los dos formatos de escritura")),
            Ok((_, None)) => (true, "DPI enviados, pero no se pudo comprobar lo que el ratón guardó".to_string()),
            Err(e) => (false, e),
        });
        self.save();
    }

    fn try_apply_dpi(&self, path: &CString, layout: SetLayout) -> Result<(bool, Option<[u32; 4]>), String> {
        let api = self.api.as_ref().ok_or("No se puede acceder a los dispositivos HID")?;
        let dev = api.open_path(path).map_err(|e| e.to_string())?;
        let mut mouse = Gladius3::new(hid::HidTransport::unnumbered(dev));
        mouse.set_layout(layout);
        mouse.handshake().map_err(|e| format!("El ratón no respondió como se esperaba ({e:?})"))?;
        for (i, dpi) in self.cfg.dpi_stages.iter().enumerate() {
            mouse.set_dpi_stage(i as u8, *dpi).map_err(|e| format!("{e:?}"))?;
        }
        mouse.set_active_stage(self.cfg.active_stage).map_err(|e| format!("{e:?}"))?;
        // Se lee antes de guardar y con reintentos: justo después de escribir el ratón tarda en contestar.
        let mut read = None;
        for _ in 0..6 {
            std::thread::sleep(std::time::Duration::from_millis(120));
            if let Ok(v) = mouse.read_dpi_stages() {
                read = Some(v);
                break;
            }
        }
        let saved = mouse.save().is_ok();
        Ok((saved, read))
    }

    /// Escribe el sondeo y lo lee de vuelta (con reintentos: justo tras escribir el ratón
    /// puede tardar en contestar). Prueba primero el formato de escritura recordado y, si el
    /// ratón no cambia, el otro. Solo restaura el valor anterior si ninguno funcionó y el
    /// ratón contesta; si no se puede leer, no se toca nada. Se guarda al final.
    fn set_polling(&mut self, path: &CString, hz: u16) {
        let previous = self.mouse_polling;
        let first = self.mouse_layout;
        let second = if first == SetLayout::Padded { SetLayout::Compact } else { SetLayout::Padded };
        let mut outcome: Result<(Option<u16>, SetLayout), String> = Err("sin intentar".to_string());
        for layout in [first, second] {
            outcome = self.try_set_polling(path, hz, layout, None).map(|r| (r, layout));
            if matches!(&outcome, Ok((Some(v), _)) if *v == hz) || matches!(&outcome, Ok((None, _)) | Err(_)) {
                break;
            }
        }
        // Ninguno funcionó pero el ratón contesta: se deja como estaba.
        if matches!(&outcome, Ok((Some(v), _)) if *v != hz) {
            if let Some(old) = previous {
                let _ = self.try_set_polling(path, old, first, Some(()));
            }
        }
        self.message = Some(match outcome {
            Ok((Some(r), layout)) if r == hz => {
                self.mouse_polling = Some(r);
                self.mouse_layout = layout;
                (true, format!("Sondeo a {hz} Hz verificado (formato {layout:?})"))
            }
            Ok((Some(r), _)) => (false, format!("El ratón no aceptó {hz} Hz con ningún formato (leído: {r} Hz); se ha dejado como estaba")),
            Ok((None, _)) => {
                self.mouse_polling = Some(hz);
                (true, format!("Sondeo enviado a {hz} Hz, pero el ratón no contestó a la comprobación; pulsa Actualizar para ver el valor real"))
            }
            Err(e) => (false, e),
        });
    }

    /// Una escritura de sondeo con un formato dado y su lectura de comprobación.
    /// `restore` indica que es una restauración: no hace falta comprobar nada.
    fn try_set_polling(&self, path: &CString, hz: u16, layout: SetLayout, restore: Option<()>) -> Result<Option<u16>, String> {
        let api = self.api.as_ref().ok_or("No se puede acceder a los dispositivos HID")?;
        let dev = api.open_path(path).map_err(|e| e.to_string())?;
        let mut mouse = Gladius3::new(hid::HidTransport::unnumbered(dev));
        mouse.set_layout(layout);
        mouse.handshake().map_err(|e| format!("el ratón no respondió ({e:?})"))?;
        mouse.set_polling_hz(hz).map_err(|e| format!("{e:?}"))?;
        if restore.is_some() {
            let _ = mouse.save();
            return Ok(Some(hz));
        }
        let mut read = None;
        for _ in 0..6 {
            std::thread::sleep(std::time::Duration::from_millis(120));
            if let Ok(v) = mouse.read_polling_hz() {
                read = Some(v);
                break;
            }
        }
        if read.is_none() || read == Some(hz) {
            let _ = mouse.save();
        }
        Ok(read)
    }

    /// Escribe la luz en las 3 zonas, la lee de vuelta para comprobarla y entonces la guarda.
    fn set_mouse_light(&mut self, path: &CString) {
        let level = self.mouse_light.map(|l| l.level).unwrap_or(0x32);
        let wanted = Lighting { mode: self.light_mode, level, r: self.light_color[0], g: self.light_color[1], b: self.light_color[2] };
        let result = (|| -> Result<Option<Lighting>, String> {
            let api = self.api.as_ref().ok_or("No se puede acceder a los dispositivos HID")?;
            let dev = api.open_path(path).map_err(|e| e.to_string())?;
            let mut mouse = Gladius3::new(hid::HidTransport::unnumbered(dev));
            mouse.handshake().map_err(|e| format!("el ratón no respondió ({e:?})"))?;
            for zone in 0..periferico_core::asus::LED_ZONES {
                mouse.set_lighting(zone, wanted).map_err(|e| format!("zona {zone}: {e:?}"))?;
            }
            let mut read = None;
            for _ in 0..6 {
                std::thread::sleep(std::time::Duration::from_millis(120));
                if let Ok(v) = mouse.read_lighting(0) {
                    read = Some(v);
                    break;
                }
            }
            if read.is_none() || read == Some(wanted) {
                let _ = mouse.save();
            }
            Ok(read)
        })();
        self.message = Some(match result {
            Ok(Some(l)) if l == wanted => {
                self.mouse_light = Some(l);
                (true, "Luz del ratón aplicada y verificada".to_string())
            }
            Ok(Some(l)) => (false, format!("El ratón informa de modo {}, color #{:02X}{:02X}{:02X} en vez de lo pedido (modo {}, #{:02X}{:02X}{:02X})", l.mode, l.r, l.g, l.b, wanted.mode, wanted.r, wanted.g, wanted.b)),
            Ok(None) => (true, "Luz enviada, pero el ratón no contestó a la comprobación; pulsa Actualizar".to_string()),
            Err(e) => (false, e),
        });
    }

    fn poll_update(&mut self) {
        let Some(rx) = &self.update_rx else { return };
        let Ok(msg) = rx.try_recv() else { return };
        self.update_rx = None;
        match msg {
            updater::UpdateMsg::Checked(Ok(Some(tag))) => self.update = updater::UpdateState::Available(tag),
            updater::UpdateMsg::Checked(Ok(None)) => self.update = updater::UpdateState::UpToDate,
            updater::UpdateMsg::Checked(Err(e)) => self.update = updater::UpdateState::Error(e),
            // La versión nueva ya está en marcha: esta se cierra del todo (también la bandeja).
            updater::UpdateMsg::Installed(Ok(())) => std::process::exit(0),
            updater::UpdateMsg::Installed(Err(e)) => self.update = updater::UpdateState::Error(e),
        }
    }

    fn update_ui(&mut self, ui: &mut egui::Ui) {
        ui.add_space(14.0);
        match &self.update {
            updater::UpdateState::Checking => {
                ui.label(RichText::new("Buscando actualizaciones...").size(12.0).color(theme::MUTED));
            }
            updater::UpdateState::Installing => {
                ui.label(RichText::new("Descargando e instalando...").size(12.0).color(theme::MUTED));
            }
            updater::UpdateState::UpToDate => {
                ui.label(RichText::new("Estás en la última versión").size(12.0).color(theme::ACCENT));
            }
            updater::UpdateState::Available(tag) => {
                ui.label(RichText::new(format!("Nueva versión {tag}")).size(12.0).color(theme::ACCENT));
            }
            updater::UpdateState::Error(e) => {
                ui.label(RichText::new(e.as_str()).size(11.0).color(theme::WARN));
            }
            updater::UpdateState::Idle => {
                if !updater::configured() {
                    ui.label(RichText::new("Actualización automática no disponible en esta compilación").size(11.0).color(theme::MUTED));
                }
            }
        }
        if !updater::configured() || self.update_rx.is_some() {
            return;
        }
        let available = matches!(self.update, updater::UpdateState::Available(_));
        let label = if available { "Actualizar ahora" } else { "Buscar actualizaciones" };
        let button = egui::Button::new(RichText::new(label).size(13.0).strong())
            .fill(if available { theme::ACCENT } else { theme::ITEM_ACTIVE })
            .min_size(egui::vec2(ui.available_width(), 30.0));
        if ui.add(button).clicked() {
            let ctx = ui.ctx().clone();
            if available {
                self.update = updater::UpdateState::Installing;
                self.update_rx = Some(updater::spawn_install(ctx));
            } else {
                self.update = updater::UpdateState::Checking;
                self.update_rx = Some(updater::spawn_check(ctx, version()));
            }
        }
    }

    fn sidebar(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add(egui::Image::new((self.logo.id(), egui::vec2(36.0, 36.0))));
            ui.vertical(|ui| {
                ui.label(RichText::new("Periféricos").size(17.0).strong());
                ui.label(RichText::new(format!("BETA · v{}", version())).size(11.0).color(theme::MUTED));
            });
        });
        ui.add_space(14.0);
        for (page, label) in [
            (Page::Home, "Inicio"),
            (Page::Device(DeviceKind::Mouse), "Ratón"),
            (Page::Device(DeviceKind::Keyboard), "Teclado"),
            (Page::Device(DeviceKind::Headset), "Cascos"),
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
        self.update_ui(ui);
    }

    fn page_title(ui: &mut egui::Ui, title: &str, subtitle: &str) {
        ui.add_space(6.0);
        ui.label(RichText::new(title).size(24.0).strong());
        ui.label(RichText::new(subtitle).color(theme::MUTED));
        ui.add_space(12.0);
    }

    /// Dibujo sencillo de cada periférico (sin imágenes externas: pesa cero).
    #[allow(dead_code)]
    fn device_icon(ui: &mut egui::Ui, kind: DeviceKind, size: egui::Vec2, color: egui::Color32) {
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let p = ui.painter();
        let stroke = egui::Stroke::new(2.5, color);
        let c = rect.center();
        match kind {
            DeviceKind::Keyboard => {
                let body = egui::Rect::from_center_size(c, egui::vec2(size.x * 0.9, size.y * 0.5));
                p.rect_stroke(body, 8.0, stroke, egui::StrokeKind::Inside);
                for row in 0..3 {
                    let n = if row == 2 { 4 } else { 7 };
                    let y = body.top() + body.height() * (0.22 + 0.28 * row as f32);
                    let w = body.width() * 0.82;
                    for i in 0..n {
                        let x = body.left() + body.width() * 0.09 + w * (i as f32 + 0.5) / n as f32;
                        let kw = if row == 2 { w / n as f32 * 0.8 } else { 6.0 };
                        p.line_segment([egui::pos2(x - kw / 2.0, y), egui::pos2(x + kw / 2.0, y)], egui::Stroke::new(2.0, color));
                    }
                }
            }
            DeviceKind::Mouse => {
                let body = egui::Rect::from_center_size(c, egui::vec2(size.x * 0.42, size.y * 0.95));
                p.rect_stroke(body, body.width() / 2.0, stroke, egui::StrokeKind::Inside);
                p.line_segment([egui::pos2(c.x, body.top()), egui::pos2(c.x, body.top() + body.height() * 0.38)], stroke);
                p.line_segment([egui::pos2(body.left(), body.top() + body.height() * 0.38), egui::pos2(body.right(), body.top() + body.height() * 0.38)], stroke);
                p.rect_filled(egui::Rect::from_center_size(egui::pos2(c.x, body.top() + body.height() * 0.2), egui::vec2(4.0, 12.0)), 2.0, color);
            }
            DeviceKind::Headset => {
                let r = size.y * 0.38;
                let top = egui::pos2(c.x, c.y - size.y * 0.02);
                let pts: Vec<egui::Pos2> = (0..=24)
                    .map(|i| {
                        let a = std::f32::consts::PI * (1.0 + i as f32 / 24.0);
                        egui::pos2(top.x + r * a.cos(), top.y + r * a.sin())
                    })
                    .collect();
                p.add(egui::Shape::line(pts, stroke));
                for dx in [-r, r] {
                    let cup = egui::Rect::from_center_size(egui::pos2(top.x + dx, top.y + size.y * 0.12), egui::vec2(size.x * 0.16, size.y * 0.4));
                    p.rect_filled(cup, 6.0, color);
                }
            }
        }
    }

    fn home_page(&mut self, ui: &mut egui::Ui) {
        let n = self.scan.found.len();
        let subtitle = if n == 0 { "No hay periféricos conectados.".to_string() } else { format!("{n} de 3 conectados.") };
        Self::page_title(ui, "Inicio", &subtitle);
        let gap = 12.0;
        let w = ((ui.available_width() - gap * 2.0) / 3.0).max(150.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (kind, title) in [(DeviceKind::Mouse, "Ratón"), (DeviceKind::Keyboard, "Teclado"), (DeviceKind::Headset, "Cascos")] {
                let found = self.scan.found.iter().find(|f| f.id.kind == kind).map(|f| f.id.name);
                let resp = theme::card()
                    .show(ui, |ui| {
                        ui.set_width(w - 44.0);
                        ui.set_height(190.0);
                        ui.vertical_centered(|ui| {
                            let idx = match kind {
                                DeviceKind::Mouse => 0,
                                DeviceKind::Keyboard => 1,
                                DeviceKind::Headset => 2,
                            };
                            let (tex, size) = &self.photos[idx];
                            let scale = (120.0 / size.y).min((w - 60.0) / size.x);
                            let tint = if found.is_some() { egui::Color32::WHITE } else { egui::Color32::from_gray(70) };
                            ui.allocate_ui(egui::vec2(w - 44.0, 130.0), |ui| {
                                ui.centered_and_justified(|ui| {
                                    ui.add(egui::Image::new((tex.id(), *size * scale)).tint(tint));
                                });
                            });
                            ui.add_space(8.0);
                            ui.label(RichText::new(title).size(18.0).strong());
                            ui.label(RichText::new(found.unwrap_or("No detectado")).size(12.0).color(theme::MUTED));
                            let (txt, col) = if found.is_some() { ("Conectado", theme::ACCENT) } else { ("Desconectado", theme::MUTED) };
                            ui.label(RichText::new(txt).size(12.0).color(col));
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.page = Page::Device(kind);
                }
            }
        });
    }

    fn devices_page(&mut self, ui: &mut egui::Ui, only: DeviceKind) {
        let subtitle = if self.scan.found.iter().any(|f| f.id.kind == only) { "Conectado." } else { "No detectado." };
        let title = match only {
            DeviceKind::Mouse => "Ratón",
            DeviceKind::Keyboard => "Teclado",
            DeviceKind::Headset => "Cascos",
        };
        Self::page_title(ui, title, subtitle);

        if let Some((ok, text)) = &self.message {
            let color = if *ok { theme::ACCENT } else { theme::WARN };
            ui.label(RichText::new(text).color(color));
        }

        let mut action: Option<MouseAction> = None;
        let mut headset_action: Option<HeadsetAction> = None;
        let mut keyboard_action: Option<KeyboardAction> = None;
        for kind in [only] {
            let found = self.scan.found.iter().find(|f| f.id.kind == kind).map(|f| (f.id.name, f.path.clone()));
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                match (&found, kind) {
                    (Some((name, path)), DeviceKind::Mouse) => {
                        ui.label(RichText::new(*name).size(18.0).strong());
                        self.mouse_controls(ui, path, &mut action);
                    }
                    (Some((name, path)), DeviceKind::Headset) => {
                        ui.label(RichText::new(*name).size(18.0).strong());
                        self.headset_controls(ui, path, &mut headset_action);
                    }
                    (Some((name, path)), DeviceKind::Keyboard) => {
                        ui.label(RichText::new(*name).size(18.0).strong());
                        self.keyboard_controls(ui, path, &mut keyboard_action);
                    }
                    (Some((name, _)), _) => {
                        ui.label(RichText::new(*name).size(18.0).strong());
                    }
                    (None, _) => {
                        let (title, hint) = match kind {
                            DeviceKind::Mouse => ("Ratón no detectado", "Conecta el receptor o el cable del ROG Gladius III."),
                            DeviceKind::Keyboard => ("Teclado no detectado", "Conecta el RK-M75."),
                            DeviceKind::Headset => ("Cascos no detectados", "Conecta el receptor de los Logitech G733."),
                        };
                        ui.label(RichText::new(title).size(18.0).strong());
                        ui.label(RichText::new(hint).color(theme::MUTED));
                    }
                }
                ui.add_space(4.0);
                for (feature, status) in features(kind) {
                    let shown_above = match kind {
                        DeviceKind::Mouse => matches!(feature, Feature::Dpi | Feature::Battery | Feature::PollingRate | Feature::Lighting),
                        DeviceKind::Headset => matches!(feature, Feature::Battery | Feature::Sidetone | Feature::Lighting),
                        DeviceKind::Keyboard => matches!(feature, Feature::Lighting),
                    };
                    if found.is_some() && shown_above {
                        continue;
                    }
                    let (tag, color) = match status {
                        Status::Ready => ("listo", theme::ACCENT),
                        Status::Experimental => ("experimental", theme::WARN),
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
        match action {
            Some(MouseAction::Apply(path)) => self.apply_mouse(&path),
            Some(MouseAction::SetPolling(path, hz)) => self.set_polling(&path, hz),
            Some(MouseAction::SetLight(path)) => self.set_mouse_light(&path),
            Some(MouseAction::Refresh(path)) => {
                self.message = None;
                self.read_mouse(&path);
            }
            None => {}
        }
        match keyboard_action {
            Some(KeyboardAction::Refresh(path)) => self.read_keyboard(&path),
            Some(KeyboardAction::ApplyMode(path)) => self.apply_keyboard_mode(&path),
            Some(KeyboardAction::Restore(path)) => self.restore_keyboard(&path),
            None => {}
        }
        match headset_action {
            Some(HeadsetAction::ApplySidetone(path)) => self.apply_sidetone(&path),
            Some(HeadsetAction::LightColor(path, effect)) => {
                let c = self.headset_color;
                self.apply_headset_light(&path, Some(c), effect);
            }
            Some(HeadsetAction::ApplyEq(path)) => self.apply_eq(&path),
            Some(HeadsetAction::LightOff(path)) => self.apply_headset_light(&path, None, LightEffect::Fixed),
            Some(HeadsetAction::Refresh(path)) => {
                self.message = None;
                self.read_headset(&path);
            }
            None => {}
        }
    }

    fn open_keyboard(&self, path: &CString) -> Result<RkKeyboard<hid::HidTransport>, String> {
        let api = self.api.as_ref().ok_or("No se puede acceder a los dispositivos HID")?;
        let dev = api.open_path(path).map_err(|e| e.to_string())?;
        Ok(RkKeyboard::new(hid::HidTransport::numbered(dev)))
    }

    fn keyboard_backup_path() -> PathBuf {
        config_path().with_file_name("teclado_copia.txt")
    }

    fn read_keyboard(&mut self, path: &CString) {
        match self.open_keyboard(path).and_then(|mut k| k.read_config().map_err(|e| format!("{e:?}"))) {
            Ok(config) => {
                self.kb_mode = config[MODE_OFFSET];
                self.kb_config = Some(config);
                self.message = Some((true, "Configuración del teclado leída".to_string()));
            }
            Err(e) => self.message = Some((false, format!("No se pudo leer el teclado: {e}"))),
        }
    }

    /// Cambia solo el modo de luz. Antes de la primera escritura guarda una copia de la
    /// configuración original (no se sobrescribe después) y al final comprueba por lectura
    /// que solo ha cambiado ese byte.
    fn apply_keyboard_mode(&mut self, path: &CString) {
        let mode = self.kb_mode;
        let backup = Self::keyboard_backup_path();
        let result = self.open_keyboard(path).and_then(|mut k| {
            let before = k.read_config().map_err(|e| format!("no se pudo leer antes de escribir: {e:?}"))?;
            if !backup.exists() {
                if let Some(dir) = backup.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let text: String = before.iter().map(|b| format!("{b:02X}")).collect();
                std::fs::write(&backup, text).map_err(|e| format!("no se pudo guardar la copia de seguridad ({e}); no se ha escrito nada"))?;
            }
            let mut config = before.clone();
            config[MODE_OFFSET] = mode;
            k.write_config(&config).map_err(|e| format!("{e:?}"))?;
            std::thread::sleep(std::time::Duration::from_millis(200));
            let after = k.read_config().map_err(|e| format!("no se pudo leer de vuelta: {e:?}"))?;
            Ok((before, after))
        });
        self.message = Some(match result {
            Ok((before, after)) => {
                let extra: Vec<usize> = (0..CONFIG_LEN).filter(|&i| i != MODE_OFFSET && before[i] != after[i]).collect();
                self.kb_config = Some(after.clone());
                if after[MODE_OFFSET] == mode && extra.is_empty() {
                    (true, format!("Modo de luz {mode} aplicado y verificado"))
                } else if after[MODE_OFFSET] == mode {
                    (false, format!("Modo {mode} aplicado, pero también han cambiado los bytes {extra:?}"))
                } else {
                    (false, format!("El teclado informa de modo {} en vez de {mode}", after[MODE_OFFSET]))
                }
            }
            Err(e) => (false, e),
        });
    }

    fn restore_keyboard(&mut self, path: &CString) {
        let result = (|| -> Result<Vec<u8>, String> {
            let text = std::fs::read_to_string(Self::keyboard_backup_path()).map_err(|_| "no hay copia de seguridad guardada".to_string())?;
            let text = text.trim();
            if text.len() != CONFIG_LEN * 2 {
                return Err("la copia de seguridad está dañada".to_string());
            }
            let config: Vec<u8> = (0..CONFIG_LEN)
                .map(|i| u8::from_str_radix(&text[i * 2..i * 2 + 2], 16).map_err(|_| "la copia de seguridad está dañada".to_string()))
                .collect::<Result<_, _>>()?;
            let mut k = self.open_keyboard(path)?;
            k.write_config(&config).map_err(|e| format!("{e:?}"))?;
            std::thread::sleep(std::time::Duration::from_millis(200));
            k.read_config().map_err(|e| format!("no se pudo leer de vuelta: {e:?}"))
        })();
        self.message = Some(match result {
            Ok(config) => {
                self.kb_mode = config[MODE_OFFSET];
                self.kb_config = Some(config);
                (true, "Configuración original del teclado restaurada".to_string())
            }
            Err(e) => (false, format!("No se pudo restaurar: {e}")),
        });
    }

    fn keyboard_controls(&mut self, ui: &mut egui::Ui, path: &CString, action: &mut Option<KeyboardAction>) {
        ui.horizontal(|ui| {
            let state = match &self.kb_config {
                Some(c) => format!("Modo de luz actual: {}", c[MODE_OFFSET]),
                None => "Modo de luz: sin leer".to_string(),
            };
            ui.label(RichText::new(state).color(theme::MUTED));
            if ui.small_button("Leer").clicked() {
                *action = Some(KeyboardAction::Refresh(path.clone()));
            }
        });
        ui.horizontal(|ui| {
            for (mode, label) in [(0u8, "Apagada"), (2, "Respiración")] {
                if ui.selectable_label(self.kb_mode == mode, label).clicked() {
                    self.kb_mode = mode;
                }
            }
            ui.label(RichText::new("Otro modo").size(12.0).color(theme::MUTED));
            ui.add(egui::DragValue::new(&mut self.kb_mode).range(0..=15));
            if ui.button("Aplicar luz").clicked() {
                *action = Some(KeyboardAction::ApplyMode(path.clone()));
            }
        });
        ui.horizontal(|ui| {
            if ui.small_button("Restaurar configuración original").clicked() {
                *action = Some(KeyboardAction::Restore(path.clone()));
            }
            ui.label(
                RichText::new("experimental · solo se cambia el modo; la primera vez se guarda una copia")
                    .size(12.0)
                    .color(theme::WARN),
            );
        });
    }

    fn headset_controls(&mut self, ui: &mut egui::Ui, path: &CString, action: &mut Option<HeadsetAction>) {
        ui.horizontal(|ui| {
            let battery = match self.headset_battery_mv {
                Some(mv) => format!("Batería: ~{} % ({mv} mV)", voltage_to_percent(mv)),
                None => "Batería: sin datos (¿cascos encendidos?)".to_string(),
            };
            ui.label(RichText::new(battery).color(theme::MUTED));
            if ui.small_button("Actualizar").clicked() {
                *action = Some(HeadsetAction::Refresh(path.clone()));
            }
        });
        ui.label(RichText::new("Sidetone (oírte en los cascos)").color(theme::MUTED));
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut self.sidetone, 0..=100));
            if ui.button("Aplicar").clicked() {
                *action = Some(HeadsetAction::ApplySidetone(path.clone()));
            }
        });
        ui.label(RichText::new("Luces (2 zonas)").color(theme::MUTED));
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut self.headset_color);
            for (e, label) in [(LightEffect::Fixed, "Fijo"), (LightEffect::Breathing, "Respiración"), (LightEffect::Cycle, "Ciclo")] {
                if ui.selectable_label(self.headset_effect == e, label).clicked() {
                    self.headset_effect = e;
                }
            }
            if ui.button("Aplicar").clicked() {
                *action = Some(HeadsetAction::LightColor(path.clone(), self.headset_effect));
            }
            if ui.button("Apagar luces").clicked() {
                *action = Some(HeadsetAction::LightOff(path.clone()));
            }
            ui.label(RichText::new("experimental").size(12.0).color(theme::WARN));
        });
        if let Some(eq) = self.headset_eq.clone() {
            ui.add_space(4.0);
            ui.label(RichText::new("Ecualizador").color(theme::MUTED));
            ui.horizontal(|ui| {
                for (name, gains) in [
                    ("Plano", [0i8, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
                    ("Graves", [6, 5, 4, 2, 0, 0, 0, 0, 0, 0]),
                    ("Agudos", [0, 0, 0, 0, 0, 0, 2, 4, 5, 6]),
                    ("Voz", [-2, -1, 0, 1, 3, 3, 2, 0, -1, -2]),
                ] {
                    if ui.small_button(name).clicked() && gains.len() == eq.gains.len() {
                        self.eq_gains = gains.to_vec();
                    }
                }
            });
            let range = eq.range_db as i8;
            ui.horizontal(|ui| {
                for (i, freq) in eq.frequencies.iter().enumerate() {
                    ui.vertical(|ui| {
                        if let Some(g) = self.eq_gains.get_mut(i) {
                            ui.add(egui::Slider::new(g, -range..=range).vertical());
                        }
                        let label = if *freq >= 1000 { format!("{}k", freq / 1000) } else { format!("{freq}") };
                        ui.label(RichText::new(label).size(11.0).color(theme::MUTED));
                    });
                }
            });
            if ui.button("Aplicar ecualizador").clicked() {
                *action = Some(HeadsetAction::ApplyEq(path.clone()));
            }
        }
        ui.label(RichText::new("Experimental: basado en el estándar HID++, sin probar con unos G733 reales.").size(12.0).color(theme::WARN));
    }

    fn mouse_controls(&mut self, ui: &mut egui::Ui, path: &CString, action: &mut Option<MouseAction>) {
        ui.horizontal(|ui| {
            let battery = match self.mouse_battery {
                Some(p) => format!("Batería: {p} %"),
                None => "Batería: sin datos".to_string(),
            };
            ui.label(RichText::new(battery).color(theme::MUTED));
            if ui.small_button("Actualizar").clicked() {
                *action = Some(MouseAction::Refresh(path.clone()));
            }
        });
        ui.horizontal(|ui| {
            let polling = match self.mouse_polling {
                Some(hz) => format!("Frecuencia de sondeo: {hz} Hz"),
                None => "Frecuencia de sondeo: sin datos".to_string(),
            };
            ui.label(RichText::new(polling).color(theme::MUTED));
            for hz in periferico_core::asus::POLLING_HZ {
                if ui.selectable_label(self.mouse_polling == Some(hz), format!("{hz}")).clicked() {
                    *action = Some(MouseAction::SetPolling(path.clone(), hz));
                }
            }
            ui.label(RichText::new("experimental").size(12.0).color(theme::WARN));
        });
        ui.horizontal(|ui| {
            match self.mouse_light {
                Some(l) => {
                    ui.label(RichText::new("■").size(18.0).color(egui::Color32::from_rgb(l.r, l.g, l.b)));
                    ui.label(
                        RichText::new(format!("Iluminación actual: modo {}, color #{:02X}{:02X}{:02X}", l.mode, l.r, l.g, l.b))
                            .color(theme::MUTED),
                    );
                }
                None => {
                    ui.label(RichText::new("Iluminación: sin datos").color(theme::MUTED));
                }
            }
        });
        ui.horizontal(|ui| {
            for (mode, label) in [(0u8, "Fija"), (1, "Respiración"), (2, "Ciclo"), (4, "Apagada")] {
                if ui.selectable_label(self.light_mode == mode, label).clicked() {
                    self.light_mode = mode;
                }
            }
            ui.color_edit_button_srgb(&mut self.light_color);
            if ui.button("Aplicar luz").clicked() {
                *action = Some(MouseAction::SetLight(path.clone()));
            }
        });
        ui.horizontal(|ui| {
            ui.label(RichText::new("Otro modo").size(12.0).color(theme::MUTED));
            ui.add(egui::DragValue::new(&mut self.light_mode).range(0..=7));
            ui.label(
                RichText::new("los modos 3 y 5 el ratón los cambia solo a 2 y 4; 6 y 7 usan su propio azul")
                    .size(12.0)
                    .color(theme::MUTED),
            );
        });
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
            *action = Some(MouseAction::Apply(path.clone()));
        }
        if !self.mouse_buttons.is_empty() {
            ui.add_space(6.0);
            ui.label(RichText::new("Botones (solo lectura; reasignar está pendiente)").color(theme::MUTED));
            for (i, b) in self.mouse_buttons.iter().enumerate() {
                ui.label(RichText::new(format!("Botón {}: {}", i + 1, button_name(b.code))).size(13.0).color(theme::MUTED));
            }
        }
    }

    fn hardware_page(&mut self, ui: &mut egui::Ui) {
        Self::page_title(ui, "Prueba de hardware", "Interfaces HID que ve Windows. Si algo no se detecta, aquí se ve por qué.");
        ui.horizontal(|ui| {
            if ui.button("Volver a buscar").clicked() {
                self.rescan();
            }
            if ui.button("Volcar ratón").clicked() {
                let new = match (&self.api, self.mouse_path()) {
                    (Some(api), Some(path)) => diag::mouse(api, &path),
                    _ => diag::Dump::text("No se detecta el ratón."),
                };
                self.dump = new.with_changes(self.last_mouse_dump.as_ref());
                self.last_mouse_dump = Some(new);
            }
            if ui.button("Volcar cascos").clicked() {
                self.dump = match (&self.api, self.headset_path()) {
                    (Some(api), Some(path)) => diag::headset(api, &path).text,
                    _ => "No se detectan los cascos.".to_string(),
                };
            }
            if ui.button("Volcar teclado").clicked() {
                let new = match &self.api {
                    Some(api) => diag::keyboard(api, &self.scan.raw),
                    None => diag::Dump::text("No se puede acceder a los dispositivos HID."),
                };
                self.dump = new.with_changes(self.last_keyboard_dump.as_ref());
                self.last_keyboard_dump = Some(new);
            }
        });
        if !self.dump.is_empty() {
            ui.label(RichText::new("Volcado (solo lectura). Si lo repites tras cambiar un ajuste en el programa oficial, abajo salen los bytes que cambian.").color(theme::MUTED));
            ui.add(
                egui::TextEdit::multiline(&mut self.dump.as_str())
                    .font(egui::TextStyle::Monospace)
                    .desired_rows(8)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Copiar volcado").clicked() {
                ui.ctx().copy_text(self.dump.clone());
            }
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
            ui.add_space(6.0);
            if self.tray.is_some() {
                ui.label(RichText::new("Al cerrar la ventana, la app sigue en la bandeja del sistema.").color(theme::MUTED));
            }
            if ui.button("Salir de Periféricos").clicked() {
                std::process::exit(0);
            }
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
            // Con bandeja, arrancar oculta; sin ella, minimizada.
            if self.tray.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }

        // Cerrar la ventana la manda a la bandeja; "Salir" cierra de verdad.
        if self.tray.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // Reposo: sin eventos no se repinta; solo se busca cambios de conexión cada pocos segundos.
        if self.last_scan.elapsed() >= SCAN_EVERY {
            self.rescan();
        }
        self.sync_mouse();
        self.sync_headset();
        self.poll_update();
        ctx.request_repaint_after(SCAN_EVERY);

        egui::SidePanel::left("nav")
            .exact_width(220.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(theme::SIDEBAR).inner_margin(egui::Margin::same(14)))
            .show(ctx, |ui| self.sidebar(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::same(24)))
            .show(ctx, |ui| match self.page {
                Page::Home => egui::ScrollArea::vertical().show(ui, |ui| self.home_page(ui)).inner,
                Page::Device(kind) => egui::ScrollArea::vertical().show(ui, |ui| self.devices_page(ui, kind)).inner,
                Page::HardwareTest => self.hardware_page(ui),
                Page::Settings => self.settings_page(ui),
            });
    }
}
