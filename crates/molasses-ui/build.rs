fn main() {
    // The testing backend's ElementHandle needs debug info; release binaries omit it.
    let config = slint_build::CompilerConfiguration::new()
        .with_debug_info(std::env::var("PROFILE").as_deref() != Ok("release"));

    slint_build::compile_with_config("ui/hello_window.slint", config)
        .expect("Slint compilation failed");
}
