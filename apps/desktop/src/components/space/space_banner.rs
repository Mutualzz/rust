use gpui::{AnyElement, App, Hsla, ImageSource, ObjectFit, Resource, Window, div, img, prelude::*};
use mutualzz_client::space_profile::{DEFAULT_BANNER_ASPECT_RATIO, banner_aspect_ratio};

pub fn banner_aspect_ratio_for(
    resource: Option<Resource>,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    resource
        .and_then(|resource| {
            let image = window
                .use_asset::<gpui::ImgResourceLoader>(&resource, cx)?
                .ok()?;
            let size = image.size(0);
            banner_aspect_ratio(size.width.0 as f32, size.height.0 as f32)
        })
        .unwrap_or(DEFAULT_BANNER_ASPECT_RATIO)
}

pub fn url_resource(url: &str) -> Resource {
    Resource::Uri(gpui::SharedUri::from(url.to_owned()))
}

pub fn space_banner(
    banner: Resource,
    banner_color: Option<Hsla>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let aspect_ratio = banner_aspect_ratio_for(Some(banner.clone()), window, cx);
    div()
        .flex_none()
        .w_full()
        .aspect_ratio(aspect_ratio)
        .overflow_hidden()
        .when_some(banner_color, |banner, color| banner.bg(color))
        .child(
            img(ImageSource::Resource(banner))
                .size_full()
                .object_fit(ObjectFit::Cover),
        )
        .into_any_element()
}
