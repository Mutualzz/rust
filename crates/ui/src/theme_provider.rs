use std::cell::Cell;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Global, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, Pixels, Window, WindowAppearance,
};
use mutualzz_ui_core::{Theme, ThemeKind, TypographyLevels, base_dark_theme, base_light_theme};

pub(crate) struct GlobalTheme {
    pub(crate) theme: Theme,
    pub(crate) kind: Option<ThemeKind>,
}

impl Global for GlobalTheme {}

thread_local! {
    static TYPOGRAPHY_PRIMARY: Cell<Option<Hsla>> = const { Cell::new(None) };
    static TYPOGRAPHY_LEVELS: Cell<Option<TypographyLevels>> = const { Cell::new(None) };
    static WALLPAPER_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

pub fn has_wallpaper() -> bool {
    WALLPAPER_ACTIVE.with(Cell::get)
}

pub fn set_wallpaper_active(active: bool, cx: &mut App) {
    if WALLPAPER_ACTIVE.with(|current| current.replace(active)) != active {
        cx.refresh_windows();
    }
}

pub fn typography_primary() -> Option<Hsla> {
    TYPOGRAPHY_PRIMARY.with(Cell::get)
}

pub fn typography_levels() -> Option<TypographyLevels> {
    TYPOGRAPHY_LEVELS.with(Cell::get)
}

fn sync_typography_primary(theme: &Theme) {
    TYPOGRAPHY_PRIMARY.with(|primary| primary.set(Some(theme.typography.colors.primary)));
    TYPOGRAPHY_LEVELS.with(|levels| levels.set(Some(theme.typography.levels)));
}

fn system_theme(cx: &App) -> Theme {
    match cx.window_appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => base_dark_theme(),
        WindowAppearance::Light | WindowAppearance::VibrantLight => base_light_theme(),
    }
}

pub(crate) fn init(cx: &mut App) {
    let theme = system_theme(cx);
    sync_typography_primary(&theme);
    cx.set_global(GlobalTheme { theme, kind: None });
}

pub fn change_theme(theme: Option<Theme>, cx: &mut App) {
    let (theme, kind) = match theme {
        Some(theme) => {
            let kind = theme.kind;
            (theme, Some(kind))
        }
        None => (system_theme(cx), None),
    };

    let is_same_theme = cx.try_global::<GlobalTheme>().is_some_and(|current| {
        current.theme.id == theme.id
            && current.kind == kind
            && current.theme.colors == theme.colors
            && current.theme.typography == theme.typography
    });
    if is_same_theme {
        return;
    }

    sync_typography_primary(&theme);
    cx.set_global(GlobalTheme { theme, kind });
    cx.refresh_windows();
}

pub fn with_scoped_theme<Output>(
    theme: Option<Theme>,
    cx: &mut App,
    build: impl FnOnce(&mut App) -> Output,
) -> Output {
    let Some(scoped) = theme else {
        return build(cx);
    };
    sync_typography_primary(&scoped);
    let previous = std::mem::replace(&mut cx.global_mut::<GlobalTheme>().theme, scoped);
    let output = build(cx);
    sync_typography_primary(&previous);
    cx.global_mut::<GlobalTheme>().theme = previous;
    output
}

pub fn with_scoped_theme_and_wallpaper<Output>(
    theme: &Theme,
    wallpaper: bool,
    cx: &mut App,
    build: impl FnOnce(&mut App) -> Output,
) -> Output {
    let previous_wallpaper = WALLPAPER_ACTIVE.with(|current| current.replace(wallpaper));
    let output = with_scoped_theme(Some(theme.clone()), cx, build);
    WALLPAPER_ACTIVE.with(|current| current.set(previous_wallpaper));
    output
}

pub struct ScopedTheme {
    theme: Theme,
    wallpaper: bool,
    child: AnyElement,
}

pub fn scoped_theme(theme: Theme, wallpaper: bool, child: impl IntoElement) -> ScopedTheme {
    ScopedTheme {
        theme,
        wallpaper,
        child: child.into_any_element(),
    }
}

impl Element for ScopedTheme {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let child = &mut self.child;
        let layout_id = with_scoped_theme_and_wallpaper(&self.theme, self.wallpaper, cx, |cx| {
            child.request_layout(window, cx)
        });
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let child = &mut self.child;
        with_scoped_theme_and_wallpaper(&self.theme, self.wallpaper, cx, |cx| {
            child.prepaint(window, cx)
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let child = &mut self.child;
        with_scoped_theme_and_wallpaper(&self.theme, self.wallpaper, cx, |cx| {
            child.paint(window, cx)
        });
    }
}
