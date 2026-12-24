//! Integración con la bandeja del sistema en Windows (`tray-icon`).

#[cfg(windows)]
use tracing::warn;

/// Mantiene vivo el ícono de bandeja junto al reloj y los IDs de su menú contextual.
#[cfg(windows)]
pub struct TrayHandle {
    _tray: tray_icon::TrayIcon,
    pub open_id: tray_icon::menu::MenuId,
    pub quit_id: tray_icon::menu::MenuId,
}

/// Crea el ícono de MonoDrop en la bandeja del sistema de Windows.
#[cfg(windows)]
pub fn create_tray_icon(icon_rgba: &[u8]) -> Option<TrayHandle> {
    use tray_icon::{
        menu::{Menu, MenuItem},
        Icon as TrayIconImg, TrayIconBuilder,
    };
    let icon = match TrayIconImg::from_rgba(icon_rgba.to_vec(), 64, 64) {
        Ok(i) => i,
        Err(err) => {
            warn!("failed decoding tray icon rgba: {err}");
            return None;
        }
    };
    let menu = Menu::new();
    let open_item = MenuItem::new("Abrir MonoDrop", true, None);
    let quit_item = MenuItem::new("Salir", true, None);
    let open_id = open_item.id().clone();
    let quit_id = quit_item.id().clone();
    let _ = menu.append(&open_item);
    let _ = menu.append(&quit_item);
    let tray = match TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("MonoDrop")
        .with_icon(icon)
        .build()
    {
        Ok(t) => t,
        Err(err) => {
            warn!("failed creating Windows tray icon: {err}");
            return None;
        }
    };
    Some(TrayHandle {
        _tray: tray,
        open_id,
        quit_id,
    })
}
