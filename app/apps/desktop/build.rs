fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("fluent".into())
        // Fonts and SVG icons are baked into the binary: identical rendering on every OS.
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles)
        // @tr() source strings are pt-BR; lang/en_US/LC_MESSAGES/apply-nook-desktop.po is
        // compiled in and selected at runtime with slint::select_bundled_translation().
        .with_bundled_translations(concat!(env!("CARGO_MANIFEST_DIR"), "/lang"))
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).expect("slint build failed");
    // Icon and names of the Windows executable (the target, not the machine building it).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/apply-nook.ico")
            .set("ProductName", "Apply Nook")
            .set("FileDescription", "Apply Nook")
            .compile()
            .expect("could not add the icon to the executable");
    }
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=lang");
    println!("cargo:rerun-if-changed=ui");
}
