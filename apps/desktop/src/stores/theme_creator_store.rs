use gpui::{App, Global, WindowAppearance};
use mutualzz_client::theme_creator::ThemeCreatorState;

pub struct ThemeCreatorStore(ThemeCreatorState);

impl Global for ThemeCreatorStore {}

pub fn prefers_dark(cx: &App) -> bool {
    matches!(
        cx.window_appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

pub fn init(cx: &mut App) {
    let state = ThemeCreatorState::new(prefers_dark(cx));
    cx.set_global(ThemeCreatorStore(state));
}

pub fn sync_prefers_dark(cx: &mut App) {
    let prefers_dark = prefers_dark(cx);
    cx.global_mut::<ThemeCreatorStore>()
        .0
        .set_prefers_dark(prefers_dark);
}

pub fn read(cx: &App) -> &ThemeCreatorState {
    &cx.global::<ThemeCreatorStore>().0
}

pub fn update<Output>(
    cx: &mut App,
    change: impl FnOnce(&mut ThemeCreatorState) -> Output,
) -> Output {
    let output = change(&mut cx.global_mut::<ThemeCreatorStore>().0);
    cx.refresh_windows();
    output
}
