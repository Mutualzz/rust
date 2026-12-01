use std::path::{Path, PathBuf};
use std::process::Command;

fn objective_c_sources(directory: &Path) -> Vec<PathBuf> {
    ["adapter", "private", "utility"]
        .iter()
        .flat_map(|folder| {
            std::fs::read_dir(directory.join("src").join(folder))
                .expect("failed to read the MediaRemote adapter sources")
        })
        .map(|entry| entry.expect("directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "m"))
        .collect()
}

fn build_media_remote_adapter() {
    println!("cargo:rerun-if-changed=native/mediaremote");
    let manifest_directory = std::env::var("CARGO_MANIFEST_DIR").expect("manifest directory");
    let source = Path::new(&manifest_directory).join("native/mediaremote");
    let out_directory = std::env::var("OUT_DIR").expect("out directory");
    let library = Path::new(&out_directory).join("libMediaRemoteAdapter.dylib");
    if !cfg!(target_os = "macos") {
        std::fs::write(&library, []).expect("failed to write the empty MediaRemote adapter");
        println!("cargo:warning=the MediaRemote adapter can only be built on macOS");
        return;
    }
    let compiled = Command::new("xcrun")
        .args(["clang", "-dynamiclib", "-O2", "-fobjc-arc"])
        .args(["-fvisibility=default", "-mmacosx-version-min=11.0"])
        .args(["-arch", "x86_64", "-arch", "arm64"])
        .arg("-I")
        .arg(source.join("include"))
        .arg("-I")
        .arg(source.join("src"))
        .args(["-framework", "Foundation", "-framework", "AppKit"])
        .args(["-framework", "ImageIO"])
        .args(["-framework", "UniformTypeIdentifiers"])
        .args(["-install_name", "@rpath/libMediaRemoteAdapter.dylib"])
        .args(objective_c_sources(&source))
        .arg("-o")
        .arg(&library)
        .status()
        .expect("failed to run clang");
    assert!(
        compiled.success(),
        "failed to build the MediaRemote adapter"
    );
    let signed = Command::new("codesign")
        .args(["--force", "--sign", "-"])
        .arg(&library)
        .status()
        .expect("failed to run codesign");
    assert!(signed.success(), "failed to sign the MediaRemote adapter");
}

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        build_media_remote_adapter();
    }
    if target_os != "windows" {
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
