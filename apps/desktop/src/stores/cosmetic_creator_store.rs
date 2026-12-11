use gpui::{App, Global};
use mutualzz_client::cosmetics::creator::CosmeticCreatorState;

pub struct CosmeticCreatorStore(CosmeticCreatorState);

impl Global for CosmeticCreatorStore {}

pub fn init(cx: &mut App) {
    cx.set_global(CosmeticCreatorStore(CosmeticCreatorState::default()));
}

pub fn read(cx: &App) -> &CosmeticCreatorState {
    &cx.global::<CosmeticCreatorStore>().0
}

pub fn update<Output>(
    cx: &mut App,
    change: impl FnOnce(&mut CosmeticCreatorState) -> Output,
) -> Output {
    let output = change(&mut cx.global_mut::<CosmeticCreatorStore>().0);
    cx.refresh_windows();
    output
}
