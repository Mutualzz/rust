use mutualzz_i18n::t;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    AnyElement, Bounds, Context, EventEmitter, FontWeight, Pixels, Render, SharedString,
    WeakEntity, Window, anchored, deferred, div, point, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::custom_status::{STATUS_DURATION_OPTIONS, status_duration_label};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonColor, ButtonProps, DividerColor, DividerProps, HorizontalAlign,
    PaperProps, PaperVariant, StyledTypography, divider,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, ShapeValue, Size, SizeValue, SurfaceRole, TypographyColor,
    TypographyLevel, Variant, theme_spacing, with_alpha,
};

use crate::components::custom_status::{CardProps, custom_status_card};
use crate::components::paper::{self, paper};
use crate::components::status_badge::status_picker_badge;
use crate::routes::authenticated::ChatView;
use crate::stores::custom_status_store;

const MENU_WIDTH: f32 = 256.0;
const MENU_RADIUS: f32 = 8.0;
const MENU_ELEVATION: i8 = 1;
const MENU_ELEVATION_EMBOSSED: i8 = 5;
const MENU_OFFSET: f32 = 8.0;
const MENU_PRIORITY: usize = 5;
const SUBMENU_PRIORITY: usize = 6;
const SUBMENU_MIN_WIDTH: f32 = 160.0;
const BADGE_SIZE: f32 = 28.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_HOVER_ALPHA: u8 = 15;
const ACTIVE_ALPHA: u8 = 20;
const DESCRIPTION_MAX_WIDTH: f32 = 176.0;
const CHECK_SIZE: f32 = 16.0;
const HEADER_DIVIDER_OPACITY: f32 = 0.5;
const HEADER_DIVIDER_MARGIN: f32 = 16.0;
const ITEM_RADIUS: f32 = 6.0;
const ARROW_SIZE: f32 = 18.0;
const SUBMENU_SIDE_OFFSET: f32 = 3.0;
const SUBMENU_TOP_OFFSET: f32 = 2.0;
const SUBMENU_CLOSE_DELAY: Duration = Duration::from_millis(140);
const NAV_DIVIDER_OPACITY: f32 = 0.45;
const NAV_DIVIDER_MARGIN: f32 = 4.0;

pub struct AccountMenuClosed;

const STATUS_OPTIONS: [(&str, &str, Option<&str>); 4] = [
    ("online", "common:status.online", None),
    (
        "idle",
        "common:status.idle",
        Some("common:status.idleDescription"),
    ),
    (
        "dnd",
        "common:status.dnd",
        Some("common:status.dndDescription"),
    ),
    (
        "invisible",
        "common:status.invisible",
        Some("common:status.invisibleDescription"),
    ),
];

pub struct AccountMenu {
    chat: WeakEntity<ChatView>,
    anchor: Bounds<Pixels>,
    hovered_status: Option<&'static str>,
    close_generation: usize,
    row_bounds: Vec<Rc<Cell<Option<Bounds<Pixels>>>>>,
}

impl EventEmitter<AccountMenuClosed> for AccountMenu {}

impl AccountMenu {
    pub fn new(chat: WeakEntity<ChatView>, anchor: Bounds<Pixels>) -> Self {
        Self {
            chat,
            anchor,
            hovered_status: None,
            close_generation: 0,
            row_bounds: STATUS_OPTIONS
                .iter()
                .map(|_| Rc::new(Cell::new(None)))
                .collect(),
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        cx.emit(AccountMenuClosed);
    }

    fn open_submenu(&mut self, status: &'static str, cx: &mut Context<Self>) {
        self.close_generation += 1;
        if self.hovered_status != Some(status) {
            self.hovered_status = Some(status);
            cx.notify();
        }
    }

    fn cancel_submenu_close(&mut self) {
        self.close_generation += 1;
    }

    fn schedule_submenu_close(&mut self, cx: &mut Context<Self>) {
        self.close_generation += 1;
        let generation = self.close_generation;
        cx.spawn(async move |menu, cx| {
            cx.background_executor().timer(SUBMENU_CLOSE_DELAY).await;
            let _ = menu.update(cx, |menu, cx| {
                if menu.close_generation == generation {
                    menu.hovered_status = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn choose(&mut self, status: &str, duration_ms: Option<i64>, cx: &mut Context<Self>) {
        let status = status.to_owned();
        let _ = self
            .chat
            .update(cx, |chat, cx| chat.choose_status(&status, duration_ms, cx));
        self.close(cx);
    }

    fn status_row(&self, index: usize, current_status: &str, cx: &mut Context<Self>) -> AnyElement {
        let (status, label, description) = STATUS_OPTIONS[index];
        let theme = cx.theme().clone();
        let active = current_status == status;
        let hover_background = with_alpha(theme.colors.neutral, ROW_HOVER_ALPHA);
        let surface = theme.colors.surface.solid();
        let bounds_cell = self.row_bounds[index].clone();
        let background = active.then(|| with_alpha(theme.colors.primary, ACTIVE_ALPHA));
        div()
            .on_children_prepainted(move |children_bounds, _window, _cx| {
                bounds_cell.set(children_bounds.first().copied());
            })
            .child(
                div()
                    .id(SharedString::from(format!("account-status-{status}")))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(theme_spacing(1.0))
                    .px(theme_spacing(1.0))
                    .py(theme_spacing(0.5))
                    .rounded(px(ROW_RADIUS))
                    .cursor_pointer()
                    .when_some(background, |row, background| row.bg(background))
                    .when(!active, |row| {
                        row.hover(move |style| style.bg(hover_background))
                    })
                    .on_hover(cx.listener(move |menu, hovered: &bool, _window, cx| {
                        if *hovered {
                            menu.open_submenu(status, cx);
                        } else {
                            menu.schedule_submenu_close(cx);
                        }
                    }))
                    .on_click(
                        cx.listener(move |menu, _event, _window, cx| menu.choose(status, None, cx)),
                    )
                    .child(status_picker_badge(status, BADGE_SIZE, surface, cx))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(theme_spacing(0.125))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .typography(TypographyLevel::BodySm)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(t(label)),
                                    )
                                    .children(description.map(|description| {
                                        div()
                                            .typography(TypographyLevel::BodyXs)
                                            .text_color(theme.typography.colors.muted)
                                            .max_w(px(DESCRIPTION_MAX_WIDTH))
                                            .whitespace_nowrap()
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .child(t(description))
                                    })),
                            )
                            .when(active, |row| {
                                row.child(
                                    Icon::new(IconName::Check)
                                        .weight(Weight::Bold)
                                        .size(px(CHECK_SIZE))
                                        .color(theme.colors.success),
                                )
                            }),
                    )
                    .child(
                        Icon::new(IconName::CaretRight)
                            .weight(Weight::Bold)
                            .size(px(ARROW_SIZE))
                            .color(theme.typography.colors.primary),
                    ),
            )
            .into_any_element()
    }

    fn nav_item(
        &self,
        id: &'static str,
        label: &str,
        icon: IconName,
        disabled: bool,
        action: impl Fn(&mut ChatView, &mut Window, &mut Context<ChatView>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let chat = self.chat.clone();
        let primary = cx.theme().typography.colors.primary;
        Button::new(
            id,
            label,
            ButtonProps {
                variant: Variant::Plain,
                color: ButtonColor::from(Color::Primary),
                text_color: Some(mutualzz_ui_core::ColorValue::Custom(primary)),
                size: SizeValue::Size(Size::Md),
                shape: ShapeValue::Radius(ITEM_RADIUS),
                horizontal_align: HorizontalAlign::Left,
                full_width: true,
                disabled,
                ..ButtonProps::default()
            },
        )
        .start_decorator(Icon::new(icon).weight(Weight::Fill))
        .on_click(cx.listener(move |menu, _event, window, cx| {
            menu.close(cx);
            let _ = chat.update(cx, |chat, cx| action(chat, window, cx));
        }))
        .into_any_element()
    }

    fn submenu(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let status = self.hovered_status?;
        let index = STATUS_OPTIONS
            .iter()
            .position(|(option, _, _)| *option == status)?;
        let anchor = self.row_bounds[index].get()?;
        let active = self
            .chat
            .upgrade()
            .is_some_and(|chat| chat.read(cx).own_status(cx) == status);
        let primary_text = cx.theme().typography.colors.primary;
        let items: Vec<AnyElement> = STATUS_DURATION_OPTIONS
            .iter()
            .enumerate()
            .map(|(position, duration)| {
                let duration = *duration;
                Button::new(
                    SharedString::from(format!("account-status-{status}-duration-{position}")),
                    status_duration_label(duration),
                    ButtonProps {
                        variant: Variant::Plain,
                        color: ButtonColor::from(Color::Primary),
                        text_color: Some(mutualzz_ui_core::ColorValue::Custom(primary_text)),
                        size: SizeValue::Size(Size::Sm),
                        shape: ShapeValue::Radius(ITEM_RADIUS),
                        horizontal_align: HorizontalAlign::Left,
                        full_width: true,
                        ..ButtonProps::default()
                    },
                )
                .on_click(
                    cx.listener(move |menu, _event, _window, cx| menu.choose(status, duration, cx)),
                )
                .into_any_element()
            })
            .collect();
        Some(
            deferred(
                anchored()
                    .position(point(
                        anchor.right() + theme_spacing(SUBMENU_SIDE_OFFSET),
                        anchor.top() - theme_spacing(SUBMENU_TOP_OFFSET),
                    ))
                    .anchor(gpui::Anchor::TopLeft)
                    .snap_to_window()
                    .child(
                        paper(
                            PaperProps {
                                variant: PaperVariant::Plain,
                                elevation: paper::embossed(MENU_ELEVATION_EMBOSSED, MENU_ELEVATION),
                                color: if active {
                                    Color::Primary.into()
                                } else {
                                    Color::Neutral.into()
                                },
                                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Menu)),
                                ..PaperProps::default()
                            },
                            cx,
                        )
                        .id("account-status-submenu")
                        .transition_properties(
                            &[gpui::TransitionProperty::Background],
                            mutualzz_ui::QUICK_TRANSITION,
                            gpui::css_ease,
                        )
                        .on_hover(cx.listener(|menu, hovered: &bool, _window, cx| {
                            if *hovered {
                                menu.cancel_submenu_close();
                            } else {
                                menu.schedule_submenu_close(cx);
                            }
                        }))
                        .flex_col()
                        .gap(theme_spacing(1.0))
                        .p(theme_spacing(2.0))
                        .min_w(px(SUBMENU_MIN_WIDTH))
                        .rounded(px(MENU_RADIUS))
                        .occlude()
                        .child(mutualzz_ui::occluder())
                        .children(items),
                    ),
            )
            .with_priority(SUBMENU_PRIORITY)
            .into_any_element(),
        )
    }
}

impl Render for AccountMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(chat) = self.chat.upgrade() else {
            return div().into_any_element();
        };
        let (account, status, rest, banner_url) = {
            let chat = chat.read(cx);
            let Some(account) = chat.current_user(cx) else {
                return div().into_any_element();
            };
            let status = chat.own_status(cx);
            let rest = chat.rest_client();
            let banner_url = chat.own_banner_url(cx);
            (account, status, rest, banner_url)
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        let custom = custom_status_store::state(cx);
        let text = custom.effective_text(now_ms);
        let emoji = custom.effective_emoji(now_ms);
        let edit_chat = self.chat.clone();
        let clear_chat = self.chat.clone();
        let menu = cx.entity();
        let edit_menu = menu.clone();
        let header = custom_status_card(
            CardProps {
                id: SharedString::from("account-menu-status"),
                account: &account,
                status: &status,
                banner_url,
                text,
                emoji,
                show_name: true,
                show_badges: true,
                interactive: true,
                on_edit: Some(Rc::new(move |window, cx| {
                    let _ =
                        edit_chat.update(cx, |chat, cx| chat.open_custom_status_modal(window, cx));
                    edit_menu.update(cx, |menu, cx| menu.close(cx));
                })),
                on_clear: Some(Rc::new(move |_window, cx| {
                    let _ = clear_chat.update(cx, |chat, cx| chat.clear_custom_status(cx));
                })),
            },
            &rest,
            window,
            cx,
        );
        let rows: Vec<AnyElement> = (0..STATUS_OPTIONS.len())
            .map(|index| self.status_row(index, &status, cx))
            .collect();
        let username = account.username.clone();
        let nav_items = vec![
            self.nav_item(
                "account-menu-view-profile",
                &t("chat:contextMenu.viewProfile"),
                IconName::User,
                false,
                move |chat, window, cx| {
                    chat.navigate(
                        mutualzz_client::navigation::AppRoute::UserProfile(username.clone(), None),
                        window,
                        cx,
                    );
                },
                cx,
            ),
            self.nav_item(
                "account-menu-customize-profile",
                &t("settings:profile.customizeProfile"),
                IconName::Pencil,
                false,
                |chat, window, cx| {
                    chat.navigate(
                        mutualzz_client::navigation::AppRoute::ProfileEditor(None),
                        window,
                        cx,
                    );
                },
                cx,
            ),
            self.nav_item(
                "account-menu-edit-avatar",
                &t("settings:account.editAvatar"),
                IconName::Camera,
                false,
                |chat, window, cx| {
                    chat.open_avatar_studio(
                        mutualzz_client::avatar::AvatarEditorMethod::Upload,
                        window,
                        cx,
                    );
                },
                cx,
            ),
        ];
        let staff_item = mutualzz_client::staff::is_staff(&account).then(|| {
            self.nav_item(
                "account-menu-staff-panel",
                &t("settings:staffPanel"),
                IconName::Shield,
                false,
                |chat, window, cx| {
                    chat.navigate(
                        mutualzz_client::navigation::AppRoute::Staff(
                            mutualzz_client::staff::StaffPage::Home,
                        ),
                        window,
                        cx,
                    );
                },
                cx,
            )
        });
        let staff_divider = staff_item.as_ref().map(|_item| {
            div()
                .my(px(NAV_DIVIDER_MARGIN))
                .opacity(NAV_DIVIDER_OPACITY)
                .child(divider(
                    DividerProps {
                        line_color: DividerColor::Typography(TypographyColor::Muted),
                        ..DividerProps::default()
                    },
                    cx,
                ))
        });
        let submenu = self.submenu(cx);
        let close_menu = menu.clone();
        let anchor = self.anchor;
        div()
            .child(
                deferred(
                    anchored()
                        .position(point(anchor.left(), anchor.top() - px(MENU_OFFSET)))
                        .anchor(gpui::Anchor::BottomLeft)
                        .snap_to_window()
                        .child(
                            paper(
                                PaperProps {
                                    variant: PaperVariant::Outlined,
                                    elevation: paper::embossed(
                                        MENU_ELEVATION_EMBOSSED,
                                        MENU_ELEVATION,
                                    ),
                                    ..PaperProps::default()
                                },
                                cx,
                            )
                            .id("account-menu")
                            .transition_properties(
                                &[gpui::TransitionProperty::Background],
                                mutualzz_ui::QUICK_TRANSITION,
                                gpui::css_ease,
                            )
                            .flex_col()
                            .gap(theme_spacing(0.5))
                            .p(theme_spacing(2.0))
                            .w(px(MENU_WIDTH))
                            .rounded(px(MENU_RADIUS))
                            .occlude()
                            .on_mouse_down_out(move |_event, _window, cx| {
                                close_menu.update(cx, |menu, cx| menu.close(cx));
                            })
                            .child(mutualzz_ui::occluder())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .px(theme_spacing(0.5))
                                    .pt(theme_spacing(0.25))
                                    .pb(theme_spacing(1.0))
                                    .mb(theme_spacing(0.5))
                                    .child(header)
                                    .child(
                                        div()
                                            .mt(px(HEADER_DIVIDER_MARGIN))
                                            .opacity(HEADER_DIVIDER_OPACITY)
                                            .child(divider(
                                                DividerProps {
                                                    line_color: DividerColor::Typography(
                                                        TypographyColor::Muted,
                                                    ),
                                                    ..DividerProps::default()
                                                },
                                                cx,
                                            )),
                                    ),
                            )
                            .children(rows)
                            .child(
                                div()
                                    .my(px(NAV_DIVIDER_MARGIN))
                                    .opacity(NAV_DIVIDER_OPACITY)
                                    .child(divider(
                                        DividerProps {
                                            line_color: DividerColor::Typography(
                                                TypographyColor::Muted,
                                            ),
                                            ..DividerProps::default()
                                        },
                                        cx,
                                    )),
                            )
                            .children(nav_items)
                            .children(staff_divider)
                            .children(staff_item),
                        ),
                )
                .with_priority(MENU_PRIORITY),
            )
            .children(submenu)
            .into_any_element()
    }
}
