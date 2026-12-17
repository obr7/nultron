//! Small Windows-only touches for the window.

use slint::winit_030::winit;

/// Ask Windows 11 to draw the borderless window with rounded corners.
#[cfg(windows)]
pub fn round_corners(window: &winit::window::Window) {
    use windows_sys::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    let Ok(handle) = window.window_handle() else { return };
    if let RawWindowHandle::Win32(h) = handle.as_raw() {
        let preference = DWMWCP_ROUND;
        unsafe {
            DwmSetWindowAttribute(
                h.hwnd.get() as _,
                DWMWA_WINDOW_CORNER_PREFERENCE as u32,
                &preference as *const _ as *const core::ffi::c_void,
                std::mem::size_of_val(&preference) as u32,
            );
        }
    }
}

#[cfg(not(windows))]
pub fn round_corners(_window: &winit::window::Window) {}

// ---------------------------------------------------------------------------
// Only one Nultron at a time.
// The first copy creates a named Windows "event" and waits on it. A second
// copy finds the event already there, rings it (so the first copy shows its
// window), and exits straight away.
// ---------------------------------------------------------------------------

/// Returns `true` if another Nultron is already running (it has been told to show itself).
#[cfg(windows)]
pub fn already_running(on_ring: impl Fn() + Send + 'static) -> bool {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent, WaitForSingleObject, INFINITE};

    let name: Vec<u16> = "Local\\Nultron.Show".encode_utf16().chain(Some(0)).collect();
    // Auto-reset event: each ring wakes the waiting thread once.
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
    if event.is_null() {
        return false; // can't tell; just run normally
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { SetEvent(event) };
        return true;
    }
    // We are the first copy: wait for rings from later copies, forever.
    let event_addr = event as usize; // raw handles aren't Send; pass the number
    std::thread::spawn(move || loop {
        unsafe { WaitForSingleObject(event_addr as _, INFINITE) };
        on_ring();
    });
    false
}

#[cfg(not(windows))]
pub fn already_running(_on_ring: impl Fn() + Send + 'static) -> bool {
    false
}

// ---------------------------------------------------------------------------
// Icon in the notification area (the ^ arrow on the taskbar).
// Left click shows the launcher; right click opens a menu: Show / Quit.
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub struct Tray {
    _icon: tray_icon::TrayIcon, // must stay alive, or the icon disappears
}

#[cfg(windows)]
pub fn create_tray(
    on_show: impl Fn() + Send + Sync + Clone + 'static,
    on_quit: impl Fn() + Send + Sync + 'static,
) -> Option<Tray> {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let rgba = include_bytes!("../assets/tray-32.rgba").to_vec();
    let icon = Icon::from_rgba(rgba, 32, 32).ok()?;

    let show = MenuItem::new("Show Nultron   Alt+Space", true, None);
    let quit = MenuItem::new("Quit Nultron", true, None);
    let menu = Menu::new();
    menu.append_items(&[&show, &PredefinedMenuItem::separator(), &quit]).ok()?;

    let show_id = show.id().clone();
    let quit_id = quit.id().clone();
    let on_show_menu = on_show.clone();
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |event: MenuEvent| {
        if event.id == quit_id {
            on_quit();
        } else if event.id == show_id {
            on_show_menu();
        }
    })));
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            on_show();
        }
    }));

    let icon = TrayIconBuilder::new()
        .with_icon(icon)
        .with_tooltip("Nultron (Alt+Space)")
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .ok()?;
    Some(Tray { _icon: icon })
}

#[cfg(not(windows))]
pub struct Tray;

#[cfg(not(windows))]
pub fn create_tray(
    _on_show: impl Fn() + Send + Sync + Clone + 'static,
    _on_quit: impl Fn() + Send + Sync + 'static,
) -> Option<Tray> {
    None
}
