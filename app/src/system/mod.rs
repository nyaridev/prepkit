//! System: the parts that reach outside the window: its edge, the tray icon and its menu, the taskbar button's picture
//! and what its menu starts, and starting with Windows.

pub mod edge;
pub mod pick;
pub mod start;
pub mod taskbar_icon;
pub mod tray;
pub mod tray_menu;

/// The window as Windows names it; 0 for none.
fn hwnd(window: &iro_ui::rune::WindowHandle) -> isize {
    use iro_ui::rune::raw_window_handle::RawWindowHandle;
    let handle = window.with_raw_handle(|handle| match handle.as_raw() {
        RawWindowHandle::Win32(handle) => handle.hwnd.get(),
        _ => 0,
    });
    handle.unwrap_or(0)
}
