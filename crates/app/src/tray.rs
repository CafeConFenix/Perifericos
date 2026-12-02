//! Icono de la bandeja del sistema: clic izquierdo o "Mostrar" abren la ventana;
//! "Salir" cierra la app. Los eventos llegan desde otro hilo, así que despiertan
//! a egui con `request_repaint` tras enviar el comando a la ventana.

use eframe::egui::{Context, ViewportCommand};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

fn reveal(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

/// Devuelve `None` si no se pudo crear (la app sigue funcionando sin bandeja).
pub fn build(ctx: Context) -> Option<TrayIcon> {
    let menu = Menu::new();
    let show = MenuItem::new("Mostrar", true, None);
    let quit = MenuItem::new("Salir", true, None);
    menu.append_items(&[&show, &quit]).ok()?;

    let icon = Icon::from_rgba(crate::ICON_RGBA.to_vec(), crate::ICON_SIZE, crate::ICON_SIZE).ok()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Periféricos")
        .with_icon(icon)
        .build()
        .ok()?;

    let show_id = show.id().clone();
    let quit_id = quit.id().clone();
    let menu_ctx = ctx.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        if event.id == show_id {
            reveal(&menu_ctx);
        } else if event.id == quit_id {
            std::process::exit(0);
        }
    }));

    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            reveal(&ctx);
        }
    }));

    Some(tray)
}
