fn main() {
    // Embeds the icon in the Windows executable (Explorer, taskbar, shortcuts).
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().expect("failed to embed the Windows icon");
    }
    // Native style per system: Cupertino on macOS and Fluent elsewhere.
    // The SLINT_STYLE variable, if set, takes precedence.
    println!("cargo:rerun-if-env-changed=SLINT_STYLE");
    let mut config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    if std::env::var_os("SLINT_STYLE").is_none() {
        let style = match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
            Ok("macos") => "cupertino",
            _ => "fluent",
        };
        config = config.with_style(style.into());
    }
    println!("cargo:rerun-if-changed=lang");
    slint_build::compile_with_config("ui/app.slint", config).expect("Slint build failed");
}
