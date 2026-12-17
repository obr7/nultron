// Compiles the Slint interface file into Rust code before the app is built.
// "fluent-dark" makes the built-in widgets (the search box) match the dark window.
fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("failed to compile ui/app.slint");

    // Give nultron.exe its icon (only when actually building on Windows).
    let target_windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let host_windows = std::env::var("HOST").map(|h| h.contains("windows")).unwrap_or(false);
    if target_windows && host_windows {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("failed to add the app icon");
    }
}
