use mutualzz_i18n::{t, t_args};
use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, FontWeight, SharedString, Window, WindowControlArea, div, prelude::*,
    px, relative,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerColor, DividerOrientation, DividerProps,
    IconButton, IconButtonProps, PaperProps, PaperVariant, StyledTypography, Tooltip, divider,
    paper, resolve_icon_button_container_styles,
};
use mutualzz_ui_core::{Color, Size, SizeValue, TypographyColor, Variant, theme_spacing};

use crate::components::icon_button;
use crate::components::navigation::title_bar_mode_switcher::TitleBarModeSwitcher;
use crate::components::notification_center::notification_center_button::NotificationCenterButton;
use crate::routes::authenticated::ChatView;

const IS_MAC: bool = cfg!(target_os = "macos");
const MIN_HEIGHT: f32 = 44.0;
const DIVIDER_OPACITY: f32 = 0.25;
const WINDOW_CONTROL_ICON_SIZE: f32 = 16.0;
const WINDOW_CONTROL_PADDING: f32 = 4.0;
const ICON_LINE_HEIGHT: f32 = 1.2;
const MAC_TRAFFIC_LIGHT_INSET: f32 = 20.0;

pub type TitleBarAction = Rc<dyn Fn(&mut Window, &mut App)>;

pub struct PageTitleBar {
    pub title: SharedString,
    pub back_label: SharedString,
    pub on_back: TitleBarAction,
    pub end: Vec<AnyElement>,
    pub center_extra: Option<CenterExtra>,
}

pub type CenterExtra = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

#[derive(IntoElement)]
pub struct WindowTitleBar {
    chat_view: Option<Entity<ChatView>>,
}

impl WindowTitleBar {
    pub fn new(chat_view: Option<Entity<ChatView>>) -> Self {
        Self { chat_view }
    }
}

fn no_drag(child: impl IntoElement) -> impl IntoElement {
    div().occlude().flex().child(child)
}

#[derive(Clone, Copy)]
enum NavigationDirection {
    Back,
    Forward,
}

fn navigation_button(
    id: &'static str,
    label: &str,
    icon: IconName,
    direction: NavigationDirection,
    chat_view: Entity<ChatView>,
    cx: &App,
) -> gpui::AnyElement {
    let enabled = match direction {
        NavigationDirection::Back => chat_view.read(cx).can_navigate_back(cx),
        NavigationDirection::Forward => chat_view.read(cx).can_navigate_forward(cx),
    };
    no_drag(
        Tooltip::new(
            format!("{id}-tooltip"),
            crate::components::tooltip::props(label),
        )
        .child(
            IconButton::new(
                id,
                Icon::new(icon).weight(Weight::Fill),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    disabled: !enabled,
                    ..icon_button::default_props(cx)
                },
            )
            .on_click(move |_event, window, cx| {
                chat_view.update(cx, |chat, cx| match direction {
                    NavigationDirection::Back => chat.navigate_back(window, cx),
                    NavigationDirection::Forward => chat.navigate_forward(window, cx),
                });
            }),
        ),
    )
    .into_any_element()
}

fn window_control(
    id: &'static str,
    icon: IconName,
    area: WindowControlArea,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let base = resolve_icon_button_container_styles(
        theme,
        ButtonColor::Custom(theme.typography.colors.primary),
        None,
        Variant::Plain,
        false,
        false,
    );
    let pressed = if area == WindowControlArea::Close {
        let danger = resolve_icon_button_container_styles(
            theme,
            ButtonColor::from(Color::Danger),
            None,
            Variant::Solid,
            false,
            false,
        );
        (
            danger.background,
            Some(danger.text_color),
            danger.active_background,
        )
    } else {
        (base.hover_background, None, base.active_background)
    };
    let (hover_background, hover_text_color, active_background) = pressed;

    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .p(px(WINDOW_CONTROL_PADDING))
        .text_size(px(WINDOW_CONTROL_ICON_SIZE))
        .line_height(relative(ICON_LINE_HEIGHT))
        .text_color(base.text_color)
        .occlude()
        .window_control_area(area)
        .hover(move |style| {
            let style = match hover_background {
                Some(background) => style.bg(background),
                None => style,
            };
            match hover_text_color {
                Some(text_color) => style.text_color(text_color),
                None => style,
            }
        })
        .active(move |style| match active_background {
            Some(background) => style.bg(background),
            None => style,
        })
        .child(Icon::new(icon).size(px(WINDOW_CONTROL_ICON_SIZE)))
        .into_any_element()
}

impl RenderOnce for WindowTitleBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let chat_view = self.chat_view;
        let mut page = chat_view
            .as_ref()
            .and_then(|chat| chat.read(cx).page_title_bar(chat.clone(), cx));
        let page_title = page.as_ref().map(|page| page.title.clone());
        let page_end = page.as_mut().map(|page| std::mem::take(&mut page.end));
        let page_center_extra = page
            .as_mut()
            .and_then(|page| page.center_extra.take())
            .map(|build| build(window, cx));
        let page_back = page.map(|page| (page.back_label, page.on_back));

        let left = div().relative().flex().flex_1().items_center().when_some(
            chat_view.clone(),
            |left, chat_view| {
                let navigation = match page_back {
                    Some((label, on_back)) => no_drag(
                        Button::new(
                            "page-title-bar-back",
                            label.clone(),
                            ButtonProps {
                                size: SizeValue::Size(Size::Sm),
                                variant: Variant::Soft,
                                color: if label.as_ref() == t("common:close") {
                                    Color::Danger.into()
                                } else {
                                    Color::Neutral.into()
                                },
                                ..ButtonProps::default()
                            },
                        )
                        .start_decorator(Icon::new(IconName::ArrowLeft).weight(Weight::Bold))
                        .on_click(move |_event, window, cx| on_back(window, cx)),
                    )
                    .into_any_element(),
                    None => div()
                        .flex()
                        .items_center()
                        .gap(theme_spacing(0.75))
                        .mt(theme_spacing(1.75))
                        .child(navigation_button(
                            "navigation-back",
                            &t("common:nav.goBack"),
                            IconName::ArrowLeft,
                            NavigationDirection::Back,
                            chat_view.clone(),
                            cx,
                        ))
                        .child(navigation_button(
                            "navigation-forward",
                            &t("common:nav.goForward"),
                            IconName::ArrowRight,
                            NavigationDirection::Forward,
                            chat_view.clone(),
                            cx,
                        ))
                        .into_any_element(),
                };
                let creator = crate::stores::theme_creator_store::read(cx);
                let preview_banner = creator.in_preview.then(|| {
                    let name = creator.values.name.clone();
                    let stop_chat = chat_view.clone();
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(5.0))
                        .child(
                            div()
                                .font_weight(gpui::FontWeight::BOLD)
                                .ml(theme_spacing(2.0))
                                .child(if name.is_empty() {
                                    t("settings:themeCreator.preview.banner")
                                } else {
                                    t_args(
                                        "settings:themeCreator.preview.bannerNamed",
                                        &[("name", &name)],
                                    )
                                }),
                        )
                        .child(no_drag(
                            Button::new(
                                "theme-preview-stop",
                                t("settings:themeCreator.preview.stop"),
                                ButtonProps {
                                    variant: Variant::Solid,
                                    color: Color::Danger.into(),
                                    ..ButtonProps::default()
                                },
                            )
                            .on_click(move |_event, _window, cx| {
                                stop_chat.update(cx, |chat, cx| chat.stop_theme_preview(cx));
                            }),
                        ))
                });
                left.child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.5))
                        .pl(if IS_MAC {
                            theme_spacing(MAC_TRAFFIC_LIGHT_INSET)
                        } else {
                            theme_spacing(1.25)
                        })
                        .child(navigation)
                        .children(preview_banner),
                )
            },
        );

        let center = div()
            .relative()
            .flex()
            .flex_row()
            .flex_1()
            .w_full()
            .items_center()
            .justify_center()
            .gap(theme_spacing(1.25))
            .when_some(
                chat_view.clone().filter(|_| page_title.is_none()),
                |center, chat_view| center.child(TitleBarModeSwitcher::new(chat_view)),
            );

        let right = div()
            .relative()
            .flex()
            .flex_row()
            .flex_1()
            .items_center()
            .justify_end()
            .gap(theme_spacing(1.25))
            .when_some(page_end, |right, end| {
                right.child(no_drag(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(1.0))
                        .pr(if IS_MAC { theme_spacing(1.0) } else { px(0.0) })
                        .children(end),
                ))
            })
            .when_some(chat_view, |right, chat_view| {
                right.child(NotificationCenterButton::new(chat_view))
            })
            .when(!IS_MAC, |right| {
                right
                    .child(
                        divider(
                            DividerProps {
                                orientation: DividerOrientation::Vertical,
                                line_color: DividerColor::Typography(TypographyColor::Muted),
                                ..DividerProps::default()
                            },
                            cx,
                        )
                        .opacity(DIVIDER_OPACITY),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .child(window_control(
                                "window-minimize",
                                IconName::Minus,
                                WindowControlArea::Min,
                                cx,
                            ))
                            .child(window_control(
                                "window-maximize",
                                IconName::Square,
                                WindowControlArea::Max,
                                cx,
                            ))
                            .child(window_control(
                                "window-close",
                                IconName::X,
                                WindowControlArea::Close,
                                cx,
                            )),
                    )
            });

        let offline_banner = (!crate::stores::network_store::is_online(cx)).then(|| {
            paper(
                PaperProps {
                    variant: PaperVariant::Solid,
                    color: mutualzz_ui_core::Color::Danger.into(),
                    ..PaperProps::default()
                },
                cx,
            )
            .window_control_area(WindowControlArea::Drag)
            .w_full()
            .items_center()
            .justify_center()
            .child(
                div()
                    .typography(mutualzz_ui_core::TypographyLevel::BodyLg)
                    .child(t("common:connection.offlineBanner")),
            )
        });
        let bar = paper(
            PaperProps {
                variant: crate::components::paper::embossed(
                    PaperVariant::Elevation,
                    PaperVariant::Plain,
                ),
                elevation: crate::components::paper::embossed(1, 0),
                ..PaperProps::default()
            },
            cx,
        )
        .id("window-title-bar")
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            mutualzz_ui::QUICK_TRANSITION,
            gpui::css_ease,
        )
        .window_control_area(WindowControlArea::Drag)
        .relative()
        .w_full()
        .flex_none()
        .justify_between()
        .items_center()
        .p(theme_spacing(1.5))
        .min_h(px(MIN_HEIGHT))
        .when_some(page_title, |bar, title| {
            bar.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(1.0))
                    .px(theme_spacing(1.5))
                    .child(
                        div()
                            .flex_shrink_0()
                            .font_weight(FontWeight::BOLD)
                            .whitespace_nowrap()
                            .child(title),
                    )
                    .children(page_center_extra.map(no_drag)),
            )
        })
        .child(left)
        .child(center)
        .child(right);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w_full()
            .children(offline_banner)
            .child(bar)
    }
}
