// Hide the black console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod apps;
mod platform;
mod search;

use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// Brings in the window type generated from ui/app.slint by build.rs.
slint::include_modules!();

const MAX_RESULTS: usize = 8;
/// Refresh the app list at most this often (new installs show up without a restart).
const REFRESH_EVERY: Duration = Duration::from_secs(60);

/// Everything the window needs, shared by the callbacks on the UI thread.
struct State {
    searcher: search::Searcher,
    usage: search::Usage,
    shown: Vec<apps::App>,   // the apps currently listed, in order
    model: Rc<VecModel<ResultRow>>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Use the winit backend so we can reach the real window (focus, monitor, corners).
    slint::BackendSelector::new().backend_name("winit".into()).select()?;

    let window = LauncherWindow::new()?;

    // --- Only one Nultron: a second copy just tells this one to show, then exits ---
    let weak = window.as_weak();
    if platform::already_running(move || show_from_any_thread(&weak)) {
        return Ok(());
    }

    // App list: last saved copy now, fresh copy from Windows in the background.
    let index: Arc<Mutex<Vec<apps::App>>> = Arc::new(Mutex::new(apps::load_cached()));
    let last_refresh: Rc<RefCell<Option<Instant>>> = Rc::new(RefCell::new(None));
    refresh_apps(&window, &index, &last_refresh);

    let model = Rc::new(VecModel::<ResultRow>::default());
    window.set_results(ModelRc::from(model.clone()));
    let state = Rc::new(RefCell::new(State {
        searcher: search::Searcher::new(),
        usage: search::Usage::load(),
        shown: Vec::new(),
        model,
    }));

    // --- Typing: search the app list ---
    {
        let index = index.clone();
        let state = state.clone();
        window.on_query_changed(move |text| {
            let apps = index.lock().unwrap();
            let mut st = state.borrow_mut();
            let st = &mut *st;
            let hits = st.searcher.search(&text, &apps, &st.usage, MAX_RESULTS);
            st.shown = hits.iter().map(|&i| apps[i].clone()).collect();
            let rows: Vec<ResultRow> = st
                .shown
                .iter()
                .map(|a| ResultRow {
                    title: a.name.clone().into(),
                    letter: a.name.chars().next().unwrap_or('?').to_uppercase().to_string().into(),
                })
                .collect();
            st.model.set_vec(rows);
        });
    }

    // --- Enter or click: open the app, remember it, hide ---
    {
        let state = state.clone();
        let weak = window.as_weak();
        window.on_launch(move |i| {
            let app = {
                let st = state.borrow();
                if st.model.row_count() == 0 {
                    return;
                }
                st.shown.get(i.max(0) as usize).cloned()
            };
            if let Some(app) = app {
                apps::launch(&app);
                state.borrow_mut().usage.record(&app.id);
                if let Some(w) = weak.upgrade() {
                    let _ = w.hide();
                }
            }
        });
    }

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
    // Only after it really had focus, so it doesn't vanish while opening.
    let had_focus = Rc::new(std::cell::Cell::new(false));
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
        Err(_) => {
            // Another program (Raycast, PowerToys Run) already owns Alt+Space.
            window.set_notice("Alt+Space is taken by another app. Close Raycast or PowerToys Run, then restart Nultron.".into());
        }
    }

    // Refresh the app list now and then, while the app runs.
    {
        let weak = window.as_weak();
        let index = index.clone();
        let last_refresh = last_refresh.clone();
        let timer = slint::Timer::default();
        timer.start(slint::TimerMode::Repeated, REFRESH_EVERY, move || {
            if let Some(w) = weak.upgrade() {
                refresh_apps(&w, &index, &last_refresh);
            }
        });
        std::mem::forget(timer); // keep it running for the life of the app
    }

    // --- Tray icon: left click shows, right click → Show / Quit ---
    let weak = window.as_weak();
    let _tray = platform::create_tray(
        move || show_from_any_thread(&weak),
        || {
            let _ = slint::invoke_from_event_loop(|| {
                let _ = slint::quit_event_loop();
            });
        },
    );

    // Show once at start so it's clear Nultron is running.
    show_launcher(&window);

    // Keep running even when the window is hidden; only Ctrl+Q ends the app.
    slint::run_event_loop_until_quit()?;
    drop(manager);
    Ok(())
}

/// Re-read the installed apps in a background thread, then re-run the current search.
fn refresh_apps(
    window: &LauncherWindow,
    index: &Arc<Mutex<Vec<apps::App>>>,
    last_refresh: &Rc<RefCell<Option<Instant>>>,
) {
    if let Some(t) = *last_refresh.borrow() {
        if t.elapsed() < REFRESH_EVERY / 2 {
            return;
        }
    }
    *last_refresh.borrow_mut() = Some(Instant::now());
    let index = index.clone();
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let fresh = apps::scan();
        if fresh.is_empty() {
            return;
        }
        *index.lock().unwrap() = fresh;
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(w) = weak.upgrade() {
                let q = w.get_query();
                if !q.is_empty() {
                    w.invoke_query_changed(q);
                }
            }
        });
    });
}

/// Show the launcher from a background thread (tray click, second copy started).
fn show_from_any_thread(weak: &slint::Weak<LauncherWindow>) {
    let weak = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(w) = weak.upgrade() {
            if !w.window().is_visible() {
                show_launcher(&w);
            } else {
                place_and_focus(&w);
            }
        }
    });
}

/// Show the launcher if hidden, hide it if shown.
fn toggle(window: &LauncherWindow) {
    if window.window().is_visible() {
        let _ = window.hide();
    } else {
        show_launcher(window);
    }
}

/// Empty the search box, show the window and give it focus.
fn show_launcher(window: &LauncherWindow) {
    window.invoke_reset();
    let _ = window.show();
    place_and_focus(window);
    // The very first time, the real window may not exist yet; try again right after.
    let weak = window.as_weak();
    slint::Timer::single_shot(Duration::from_millis(30), move || {
        if let Some(w) = weak.upgrade() {
            place_and_focus(&w);
        }
    });
}

/// Put the window's top a quarter down the screen, centred, rounded, focused.
/// The top stays fixed while the results list grows downward.
fn place_and_focus(window: &LauncherWindow) {
    window.window().with_winit_window(|w| {
        platform::round_corners(w);
        if let Some(monitor) = w.current_monitor().or_else(|| w.primary_monitor()) {
            let screen = monitor.size();
            let origin = monitor.position();
            let size = w.outer_size();
            let x = origin.x + (screen.width as i32 - size.width as i32) / 2;
            let y = origin.y + screen.height as i32 / 4;
            w.set_outer_position(winit::dpi::PhysicalPosition::new(x, y));
        }
        w.focus_window();
    });
}
