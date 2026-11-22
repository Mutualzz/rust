fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_directory = std::env::var("CARGO_MANIFEST_DIR").expect("manifest directory");
    let icon = std::path::Path::new(&manifest_directory)
        .join("assets")
        .join("icons")
        .join("base")
        .join("icon.ico");
    let out_directory = std::env::var("OUT_DIR").expect("out directory");
    let resource_file = std::path::Path::new(&out_directory).join("app.rc");
    let escaped_icon = icon.to_string_lossy().replace('\\', "\\\\");
    std::fs::write(
        &resource_file,
        format!("#pragma code_page(65001)\n1 ICON \"{escaped_icon}\"\n"),
    )
    .expect("failed to write app.rc");
    println!("cargo:rerun-if-changed=assets/icons/base/icon.ico");
    embed_resource::compile(&resource_file, embed_resource::NONE)
        .manifest_optional()
        .expect("failed to embed Windows resources");
}
