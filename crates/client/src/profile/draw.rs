use anyhow::{Context, Result};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

pub const DEFAULT_DRAW_CANVAS_SIZE: f64 = 380.0;

pub fn process_exported_svg(svg: &str) -> String {
    let dimension = |name: &str| {
        regex::Regex::new(&format!(r#"<svg[^>]+\s+{name}="(\d+(?:\.\d+)?)""#))
            .ok()
            .and_then(|pattern| pattern.captures(svg))
            .and_then(|captures| captures.get(1))
            .map(|value| value.as_str().to_owned())
    };
    let default_size = DEFAULT_DRAW_CANVAS_SIZE.to_string();
    let width = dimension("width").unwrap_or_else(|| default_size.clone());
    let height = dimension("height").unwrap_or(default_size);
    let Ok(tag) = regex::Regex::new(r"<svg([^>]*)>") else {
        return svg.to_owned();
    };
    let strip = |attributes: &str, name: &str| {
        regex::Regex::new(&format!(r#"\s+{name}="[^"]*""#))
            .map(|pattern| pattern.replace(attributes, "").into_owned())
            .unwrap_or_else(|_| attributes.to_owned())
    };
    tag.replace(svg, |captures: &regex::Captures| {
        let attributes = strip(&captures[1], "width");
        let attributes = strip(&attributes, "height");
        let attributes = strip(&attributes, "viewBox");
        format!(r#"<svg{attributes} viewBox="0 0 {width} {height}">"#)
    })
    .into_owned()
}

pub fn render_svg_contain_bgra(svg: &str, width: u32, height: u32) -> Result<Vec<u8>> {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default())?;
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).context("invalid drawing size")?;
    let tree_size = tree.size();
    let scale = (width as f32 / tree_size.width()).min(height as f32 / tree_size.height());
    let offset_x = (width as f32 - tree_size.width() * scale) / 2.0;
    let offset_y = (height as f32 - tree_size.height() * scale) / 2.0;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale).post_translate(offset_x, offset_y),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.blue(), color.green(), color.red(), color.alpha()]
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exported_svgs_get_a_scalable_view_box() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="552" height="552" viewBox="0 0 10 10"><path/></svg>"#;
        assert_eq!(
            process_exported_svg(svg),
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 552 552"><path/></svg>"#
        );
    }

    #[test]
    fn drawings_are_letterboxed_like_object_fit_contain() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>"##;
        let pixels = render_svg_contain_bgra(svg, 20, 10).unwrap();
        let pixel = |x: usize, y: usize| &pixels[(y * 20 + x) * 4..(y * 20 + x) * 4 + 4];
        assert_eq!(pixel(10, 5), &[0, 0, 255, 255]);
        assert_eq!(pixel(1, 5)[3], 0);
    }
}
