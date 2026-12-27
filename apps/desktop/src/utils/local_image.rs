use std::path::Path;
use std::sync::Arc;

use gpui::{
    App, Asset, Image, ImageCacheError, ImageFormat, ImageSource, Img, ImgResourceLoader,
    InteractiveElement, RenderImage, Resource, SharedString, Stateful, Window, img,
};
use mutualzz_client::jxl::{is_jxl, is_jxl_path};

use crate::components::scaled_image::decode_scaled;

const JXL_PREVIEW_SHORTEST_SIDE: u32 = 1080;

enum JxlFileLoader {}

impl Asset for JxlFileLoader {
    type Source = Arc<Path>;
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        _cx: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        load_jxl_file(source)
    }
}

async fn load_jxl_file(path: Arc<Path>) -> Result<Arc<RenderImage>, ImageCacheError> {
    let bytes = std::fs::read(&path).map_err(|error| Arc::new(error.into()))?;
    Ok(decode_jxl(&bytes).map_err(Arc::new)?)
}

fn decode_jxl(bytes: &[u8]) -> anyhow::Result<Arc<RenderImage>> {
    let frames = decode_scaled(bytes, JXL_PREVIEW_SHORTEST_SIDE)?;
    Ok(Arc::new(RenderImage::new(frames)))
}

pub fn use_resource(
    resource: &Resource,
    window: &mut Window,
    cx: &mut App,
) -> Option<Result<Arc<RenderImage>, ImageCacheError>> {
    match resource {
        Resource::Path(path) if is_jxl_path(path) => window.use_asset::<JxlFileLoader>(path, cx),
        _ => window.use_asset::<ImgResourceLoader>(resource, cx),
    }
}

pub fn resource_source(resource: impl Into<Resource>) -> ImageSource {
    match resource.into() {
        Resource::Path(path) if is_jxl_path(&path) => {
            ImageSource::Custom(Arc::new(move |window, cx| {
                window.use_asset::<JxlFileLoader>(&path, cx)
            }))
        }
        resource => ImageSource::Resource(resource),
    }
}

pub fn resource_img(resource: impl Into<Resource>) -> Stateful<Img> {
    let resource = resource.into();
    let id = match &resource {
        Resource::Uri(uri) => format!("img:{uri}"),
        Resource::Path(path) => format!("img:{}", path.display()),
        Resource::Embedded(name) => format!("img:{name}"),
    };
    img(resource_source(resource)).id(SharedString::from(id))
}

#[derive(Clone)]
pub enum PreviewImage {
    Encoded(Arc<Image>),
    Decoded(Arc<RenderImage>),
}

impl PreviewImage {
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if is_jxl(bytes) {
            return decode_jxl(bytes).ok().map(Self::Decoded);
        }
        let format = match image::guess_format(bytes).ok()? {
            image::ImageFormat::Gif => ImageFormat::Gif,
            image::ImageFormat::Jpeg => ImageFormat::Jpeg,
            image::ImageFormat::WebP => ImageFormat::Webp,
            _ => ImageFormat::Png,
        };
        Some(Self::Encoded(Arc::new(Image::from_bytes(
            format,
            bytes.to_vec(),
        ))))
    }

    pub fn source(&self) -> ImageSource {
        match self {
            Self::Encoded(image) => ImageSource::Image(image.clone()),
            Self::Decoded(image) => ImageSource::Render(image.clone()),
        }
    }
}

pub fn image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    if is_jxl(bytes) {
        return mutualzz_client::jxl::dimensions_of(bytes);
    }
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

pub fn file_dimensions(path: &Path) -> Option<(u32, u32)> {
    if is_jxl_path(path) {
        return mutualzz_client::jxl::dimensions(path);
    }
    image::image_dimensions(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANIMATED: &[u8] =
        include_bytes!("../../../../crates/client/tests/fixtures/jxl/animated.jxl");

    #[test]
    fn animated_jxl_previews_keep_every_frame() {
        let Some(PreviewImage::Decoded(image)) = PreviewImage::from_bytes(ANIMATED) else {
            panic!("expected decoded frames");
        };
        assert_eq!(image.frame_count(), 3);
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[0, 0, 255, 255]);
        assert_eq!(image_dimensions(ANIMATED), Some((64, 48)));
    }

    #[test]
    fn only_jxl_files_use_the_jxl_loader() {
        assert!(matches!(
            resource_source(Path::new("photo.jxl").to_path_buf()),
            ImageSource::Custom(_)
        ));
        assert!(matches!(
            resource_source(Path::new("photo.png").to_path_buf()),
            ImageSource::Resource(_)
        ));
    }
}
