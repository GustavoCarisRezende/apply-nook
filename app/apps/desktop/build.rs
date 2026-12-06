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
    println!("cargo:rerun-if-changed=lang");
    println!("cargo:rerun-if-changed=ui");
}
