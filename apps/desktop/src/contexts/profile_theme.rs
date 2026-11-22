use gpui::{Hsla, SharedString};
use mutualzz_ui_core::{
    ColorLike, Theme, ThemeKind, base_dark_theme, base_light_theme, parse_css_color,
    parse_linear_gradient,
};
use serde_json::Value;

fn color(map: Option<&Value>, key: &str) -> Option<Hsla> {
    let value = map?.get(key)?.as_str()?.trim();
    parse_css_color(value)
        .or_else(|| parse_linear_gradient(value).and_then(|gradient| gradient.first_color()))
}

fn apply(target: &mut Hsla, map: Option<&Value>, key: &str) {
    if let Some(value) = color(map, key) {
        *target = value;
    }
}

fn apply_color_like(target: &mut ColorLike, map: Option<&Value>, key: &str) {
    if let Some(value) = color(map, key) {
        *target = ColorLike::Solid(value);
    }
}

pub fn build_profile_theme(profile_theme: &Value) -> Option<Theme> {
    let object = profile_theme.as_object()?;
    let kind = match object.get("type").and_then(Value::as_str) {
        Some("light") => ThemeKind::Light,
        _ => ThemeKind::Dark,
    };
    let mut theme = match kind {
        ThemeKind::Dark => base_dark_theme(),
        ThemeKind::Light => base_light_theme(),
    };
    let source_id = object
        .get("sourceId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    theme.id = SharedString::from(format!("profile-{source_id}"));
    if let Some(name) = object.get("name").and_then(Value::as_str) {
        theme.name = SharedString::from(name.to_owned());
    }
    theme.adaptive = false;
    let colors = object.get("colors");
    apply(&mut theme.colors.primary, colors, "primary");
    apply(&mut theme.colors.neutral, colors, "neutral");
    apply_color_like(&mut theme.colors.background, colors, "background");
    apply_color_like(&mut theme.colors.surface, colors, "surface");
    apply(&mut theme.colors.danger, colors, "danger");
    apply(&mut theme.colors.warning, colors, "warning");
    apply(&mut theme.colors.success, colors, "success");
    apply(&mut theme.colors.info, colors, "info");
    let typography = object.get("typographyColors");
    apply(&mut theme.typography.colors.primary, typography, "primary");
    apply(
        &mut theme.typography.colors.secondary,
        typography,
        "secondary",
    );
    apply(&mut theme.typography.colors.accent, typography, "accent");
    apply(&mut theme.typography.colors.muted, typography, "muted");
    Some(theme)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_theme_merges_over_the_base_theme() {
        let theme = build_profile_theme(&serde_json::json!({
            "sourceId": "abc",
            "name": "Mine",
            "type": "light",
            "colors": { "primary": "#ff0000", "surface": "linear-gradient(90deg, #00ff00, #0000ff)" },
            "typographyColors": { "accent": "#123456" }
        }))
        .unwrap();
        assert_eq!(theme.kind, ThemeKind::Light);
        assert_eq!(theme.id.as_ref(), "profile-abc");
        assert_eq!(theme.colors.primary, parse_css_color("#ff0000").unwrap());
        assert_eq!(
            theme.colors.surface.solid(),
            parse_css_color("#00ff00").unwrap()
        );
        assert_eq!(
            theme.typography.colors.accent,
            parse_css_color("#123456").unwrap()
        );
        assert_eq!(theme.colors.danger, base_light_theme().colors.danger);
        assert!(build_profile_theme(&serde_json::json!("nope")).is_none());
    }
}
