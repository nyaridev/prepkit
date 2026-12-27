//! Tray: PrepKit's icon while it runs. A click shows the window, a right click its menu.

// ── Imports ───────────────────────────────
use iro_ui::rune::{AppHandle, OverlayHandle, Tray, TrayError, TrayEvent, TrayIcon, TraySpec};

use crate::app::{self, App};
use crate::config;
use crate::system::tray_menu::{self, TrayMenu};

/// At 16 and 32 px. Windows draws it black or white, whatever its taskbar needs.
const ICONS: [&[u8]; 2] = [include_bytes!("../../build/tray.png"), include_bytes!("../../build/tray@2x.png")];

/// Adds the icon; it stays for as long as the answer is kept.
pub fn add(window: AppHandle<App>, menu: OverlayHandle<TrayMenu>) -> Result<Tray, TrayError> {
    let [small, large] = ICONS;
    let icon = TrayIcon::from_png(small)?.with_representation(TrayIcon::from_png(large)?).template(true);
    // Without entries Windows opens no menu of its own, and only says it was asked for.
    let spec = TraySpec::new(config::ID, "PrepKit", icon).tooltip("PrepKit").menu(Vec::new());
    Tray::new(spec, move |event| match event {
        TrayEvent::Activate { .. } => window.update(|s, tx| app::open_with(s, None, tx)),
        TrayEvent::MenuOpened => {
            let menu = menu.clone();
            window.update(move |s, _| tray_menu::show(s, &menu));
        }
        _ => {}
    })
}
