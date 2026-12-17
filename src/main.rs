// Hide the black console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::ComponentHandle;

// Brings in the window type generated from ui/app.slint by build.rs.
slint::include_modules!();

const HINT: &str = "Type to search  ·  Alt+Space to show or hide  ·  Ctrl+Q to quit";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Use the winit backend so we can reach the real window (focus, monitor).
    slint::BackendSelector::new().backend_name("winit".into()).select()?;

    let window = LauncherWindow::new()?;
    window.set_hint(HINT.into());

    // --- Search box (still only echoes the text; real search comes in M2) ---
    let weak = window.as_weak();
    window.on_query_changed(move |text| {
        if let Some(w) = weak.upgrade() {
            let hint = if text.is_empty() {
                slint::SharedString::from(HINT)
            } else {
                slint::format!("You typed: {}", text)
            };
            w.set_hint(hint);
        }
    });

    // --- Esc hides, Ctrl+Q quits ---
    let weak = window.as_weak();
    window.on_hide_requested(move || {
        if let Some(w) = weak.upgrade() {
            let _ = w.hide();
        }
    });
    window.on_quit_requested(|| {
        let _ = slint::quit_event_loop();
    });

    // --- Hide when the window loses focus (click outside), or on Alt+F4 ---
    // Only hide on focus loss after the window really had focus, so a stray
    // "not focused" event while it is still opening doesn't hide it at once.
    let had_focus = std::rc::Rc::new(std::cell::Cell::new(false));
    window.window().on_winit_window_event(move |slint_window, event| match event {
        winit::event::WindowEvent::Focused(true) => {
            had_focus.set(true);
            EventResult::Propagate
        }
        winit::event::WindowEvent::Focused(false) => {
            if had_focus.replace(false) {
                let _ = slint_window.hide();
            }
            EventResult::Propagate
        }
        winit::event::WindowEvent::CloseRequested => {
            // Alt+F4 only hides; Nultron keeps running in the background.
            let _ = slint_window.hide();
            EventResult::PreventDefault
        }
        _ => EventResult::Propagate,
    });

    // --- Global hotkey: Alt+Space toggles the window ---
    // The manager must live as long as the app, so it is kept in this variable.
    let manager = GlobalHotKeyManager::new()?;
    let hotkey = HotKey::new(Some(Modifiers::ALT), Code::Space);
    match manager.register(hotkey) {
        Ok(()) => {
            let weak = window.as_weak();
            GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
                if event.id == hotkey.id() && event.state == HotKeyState::Pressed {
                    // Hotkey events can arrive outside the UI loop; hop back onto it.
                    let weak = weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(w) = weak.upgrade() {
                            toggle(&w);
                        }
                    });
                }
            }));
        }
        Err(err) => {
            // Another program (Raycast, PowerToys Run) already owns Alt+Space.
            window.set_hint(slint::format!(
                "Alt+Space is taken by another program ({}). Close Raycast or PowerToys Run, then restart Nultron.",
                err
            ));
        }
    }

    // Show once at start so it's clear Nultron is running.
    show_launcher(&window);

    // Keep running even when the window is hidden; only Ctrl+Q ends the app.
    slint::run_event_loop_until_quit()?;
    drop(manager);
    Ok(())
}

/// Show the launcher if hidden, hide it if shown.
fn toggle(window: &LauncherWindow) {
    if window.window().is_visible() {
        let _ = window.hide();
    } else {
        show_launcher(window);
    }
}

/// Empty the search box, centre the window on the current screen, show it and give it focus.
fn show_launcher(window: &LauncherWindow) {
    window.invoke_reset();
    let _ = window.show();
    place_and_focus(window);
    // The very first time, the real window may not exist yet; try again right after.
    let weak = window.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(30), move || {
        if let Some(w) = weak.upgrade() {
            place_and_focus(&w);
        }
    });
}

/// Centre the window on its screen and ask the system to give it keyboard focus.
fn place_and_focus(window: &LauncherWindow) {
    window.window().with_winit_window(|w| {
        if let Some(monitor) = w.current_monitor().or_else(|| w.primary_monitor()) {
            let screen = monitor.size();
            let origin = monitor.position();
            let size = w.outer_size();
            // Centred horizontally, a bit above the middle (like Raycast).
            let x = origin.x + (screen.width as i32 - size.width as i32) / 2;
            let y = origin.y + (screen.height as i32 - size.height as i32) / 3;
            w.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        }
        w.focus_window();
    });
}
