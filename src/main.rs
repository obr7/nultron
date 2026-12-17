// Hide the black console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

// Brings in the window type generated from ui/app.slint by build.rs.
slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let window = LauncherWindow::new()?;

    // For now the search box only echoes what is typed (M0: the window works).
    let weak = window.as_weak();
    window.on_query_changed(move |text| {
        if let Some(w) = weak.upgrade() {
            let hint = if text.is_empty() {
                slint::SharedString::from("Type to search")
            } else {
                slint::format!("You typed: {}", text)
            };
            w.set_hint(hint);
        }
    });

    window.run()
}
