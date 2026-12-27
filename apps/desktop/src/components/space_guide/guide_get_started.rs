use std::rc::Rc;

use gpui::{AnyElement, App, FontWeight, SharedString, Window, div, prelude::*, px};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_guide::GuideProgress;
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{
    ActiveTheme, LinearProgress, LinearProgressLength, LinearProgressProps, StyledTypography,
};
use mutualzz_ui_core::{Color, SizeValue, TypographyLevel, theme_spacing, with_alpha};

pub type GetStartedClick = Rc<dyn Fn(&mut Window, &mut App)>;

const BUTTON_RADIUS: f32 = 6.0;
const HOVER_ALPHA: u8 = 8;
const CARET_SIZE: f32 = 12.0;
const PROGRESS_THICKNESS: f32 = 4.0;

pub fn guide_get_started(
    id: impl Into<SharedString>,
    progress: GuideProgress,
    on_click: GetStartedClick,
    cx: &App,
) -> Option<AnyElement> {
    if !progress.shows_get_started() {
        return None;
    }
    let theme = cx.theme();
    let hover = with_alpha(theme.colors.neutral, HOVER_ALPHA);
    let muted = theme.typography.colors.muted;
    let primary = theme.typography.colors.primary;
    Some(
        div()
            .flex()
            .flex_col()
            .ml(theme_spacing(1.5))
            .mr(theme_spacing(2.5))
            .child(
                div()
                    .id(id.into())
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(1.5))
                    .w_full()
                    .py(theme_spacing(1.5))
                    .px(theme_spacing(3.0))
                    .rounded(px(BUTTON_RADIUS))
                    .text_color(primary)
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(move |_event, window, cx| on_click(window, cx))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .w_full()
                            .gap(theme_spacing(1.0))
                            .child(
                                div()
                                    .flex_1()
                                    .typography(TypographyLevel::LabelSm)
                                    .font_weight(FontWeight::BOLD)
                                    .child(t("space:guide.getStarted")),
                            )
                            .child(
                                div()
                                    .typography(TypographyLevel::BodyXs)
                                    .text_color(muted)
                                    .child(t_args(
                                        "space:guide.progress",
                                        &[("done", &progress.done), ("total", &progress.total)],
                                    )),
                            )
                            .child(
                                Icon::new(IconName::CaretRight)
                                    .weight(Weight::Bold)
                                    .size(px(CARET_SIZE)),
                            ),
                    )
                    .child(LinearProgress::determinate(LinearProgressProps {
                        length: LinearProgressLength::Fraction(1.0),
                        thickness: SizeValue::Pixels(PROGRESS_THICKNESS),
                        color: Color::Success.into(),
                        value: progress.fraction() * 100.0,
                        ..LinearProgressProps::default()
                    })),
            )
            .into_any_element(),
    )
}
