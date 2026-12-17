// Compiles the Slint interface file into Rust code before the app is built.
// "fluent-dark" makes the built-in widgets (the search box) match the dark window.
fn main() {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("failed to compile ui/app.slint");
}
