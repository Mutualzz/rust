use std::path::PathBuf;

use gpui::ImageFormat;
use mutualzz_ui::PastedFile;

const PASTED_FOLDER: &str = "mutualzz-pasted";
const PASTED_IMAGE_NAME: &str = "image.png";

fn png_bytes(image: &gpui::Image) -> Option<Vec<u8>> {
    let source_format = match image.format() {
        ImageFormat::Png => return Some(image.bytes().to_vec()),
        ImageFormat::Jpeg => image::ImageFormat::Jpeg,
        ImageFormat::Webp => image::ImageFormat::WebP,
        ImageFormat::Gif => image::ImageFormat::Gif,
        ImageFormat::Bmp => image::ImageFormat::Bmp,
        _ => return None,
    };
    let decoded = image::load_from_memory_with_format(image.bytes(), source_format).ok()?;
    let mut encoded = Vec::new();
    decoded
        .write_to(
            &mut std::io::Cursor::new(&mut encoded),
            image::ImageFormat::Png,
        )
        .ok()?;
    Some(encoded)
}

fn save_pasted_image(image: &gpui::Image) -> Option<PathBuf> {
    let bytes = png_bytes(image)?;
    let folder = std::env::temp_dir()
        .join(PASTED_FOLDER)
        .join(format!("{:016x}", image.id));
    std::fs::create_dir_all(&folder).ok()?;
    let path = folder.join(PASTED_IMAGE_NAME);
    std::fs::write(&path, bytes).ok()?;
    Some(path)
}

pub fn resolve_pasted_files(files: Vec<PastedFile>) -> Vec<PathBuf> {
    files
        .into_iter()
        .filter_map(|file| match file {
            PastedFile::Path(path) => path.is_file().then_some(path),
            PastedFile::Image(image) => save_pasted_image(&image),
        })
        .collect()
}
