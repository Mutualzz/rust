use std::time::Duration;

use gpui::{
    AnyElement, App, Context, CursorStyle, Entity, IntoElement, Render, SharedString, WeakEntity,
    Window, div, img, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName};
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{
    ANY_FLAG, StaffPage, USER_SEARCH_DEBOUNCE_MS, UserSearchKey, next_page_after,
    search_flag_options, user_display_name,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_protocol::User;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, Input, InputProps, InputState, InputStateEvent, PaperProps,
    PaperVariant, Select, SelectOption, SelectProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, Size, SizeValue, TypographyLevel, Variant, breakpoint_for_width, theme_spacing,
};

use super::{navigate_staff, staff_scroll_paper};
use crate::components::paper;
use crate::components::staff::shadowless_paper;
use crate::components::staff::staff_panel_header::{StaffPanelHeaderProps, staff_panel_header};
use crate::routes::authenticated::ChatView;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 520.0;
const ROW_AVATAR_SIZE: f32 = 36.0;
const ROW_ICON_SIZE: f32 = 16.0;
const ROW_RADIUS: f32 = 10.0;
const CARD_RADIUS: f32 = 12.0;
const LOAD_MORE_MARGIN: f32 = 8.0;
const DESCRIPTION_OPACITY: f32 = 0.75;

type UserPages = Vec<Vec<User>>;

fn search_key(key: &UserSearchKey) -> QueryKey {
    QueryKey::new([
        "staff-user-search".to_owned(),
        key.query.clone(),
        key.flag.clone().unwrap_or_default(),
    ])
}

pub struct StaffHome {
    chat: WeakEntity<ChatView>,
    rest: RestClient,
    query_input: Entity<InputState>,
    flag: SharedString,
    debounced: String,
    generation: u64,
    fetching_next: bool,
    hovered_row: Option<SharedString>,
}

impl StaffHome {
    pub fn new(chat: WeakEntity<ChatView>, rest: RestClient, cx: &mut Context<Self>) -> Self {
        let query_input =
            cx.new(|cx| InputState::new(cx).with_placeholder(t("staff:home.searchPlaceholder")));
        cx.subscribe(&query_input, |home, input, event: &InputStateEvent, cx| {
            if *event != InputStateEvent::Edited {
                return;
            }
            let query = input.read(cx).text().to_owned();
            home.query_changed(query, cx);
        })
        .detach();
        Self {
            chat,
            rest,
            query_input,
            flag: SharedString::new_static(ANY_FLAG),
            debounced: String::new(),
            generation: 0,
            fetching_next: false,
            hovered_row: None,
        }
    }

    fn key(&self) -> UserSearchKey {
        UserSearchKey::new(&self.debounced, &self.flag)
    }

    fn query_changed(&mut self, query: String, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        cx.spawn(async move |home, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(USER_SEARCH_DEBOUNCE_MS))
                .await;
            let _ = home.update(cx, |home, cx| {
                if home.generation != generation {
                    return;
                }
                home.debounced = query;
                home.ensure_search(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn set_flag(&mut self, flag: SharedString, cx: &mut Context<Self>) {
        self.flag = flag;
        self.ensure_search(cx);
        cx.notify();
    }

    fn ensure_search(&self, cx: &mut App) {
        let key = self.key();
        if !key.enabled() {
            return;
        }
        let rest = self.rest.clone();
        let fetch_key = key.clone();
        query_client::ensure_finished(
            &search_key(&key),
            QueryOptions::default(),
            move || {
                let rest = rest.clone();
                let key = fetch_key.clone();
                async move { rest.staff_users(&key, None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
    }

    fn fetch_next_page(&mut self, after: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        let key = self.key();
        let query_key = search_key(&key);
        let rest = self.rest.clone();
        let request = gpui_tokio::Tokio::spawn_result(cx, async move {
            rest.staff_users(&key, Some(&after)).await
        });
        cx.spawn(async move |home, cx| {
            let result = request.await;
            let _ = home.update(cx, |home, cx| {
                home.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<UserPages>(
                        &query_key,
                        |pages| pages.push(page),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn go_to_user(&self, user_id: String, window: &mut Window, cx: &mut App) {
        navigate_staff(&self.chat, StaffPage::User(user_id), window, cx);
    }

    fn nav_buttons(&self, is_developer: bool) -> AnyElement {
        let button = |id: &'static str, label_key: &str, icon: IconName, page: StaffPage| {
            let chat = self.chat.clone();
            Button::new(
                id,
                t(label_key),
                ButtonProps {
                    variant: Variant::Soft,
                    size: SizeValue::Size(Size::Sm),
                    ..crate::components::button::default_props()
                },
            )
            .start_decorator(Icon::new(icon))
            .on_click(move |_event, window, cx| {
                navigate_staff(&chat, page.clone(), window, cx);
            })
            .into_any_element()
        };
        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap(theme_spacing(1.0))
            .child(button(
                "staff-nav-reports",
                "staff:nav.reports",
                IconName::Warning,
                StaffPage::Reports,
            ))
            .child(button(
                "staff-nav-activity",
                "staff:nav.activity",
                IconName::ClockCounterClockwise,
                StaffPage::Activity,
            ))
            .child(button(
                "staff-nav-appeals",
                "staff:nav.appeals",
                IconName::Gavel,
                StaffPage::Appeals,
            ))
            .child(button(
                "staff-nav-support",
                "staff:nav.support",
                IconName::Lifebuoy,
                StaffPage::Support,
            ))
            .when(is_developer, |row| {
                row.child(button(
                    "staff-nav-changelogs",
                    "staff:nav.changelogs",
                    IconName::Newspaper,
                    StaffPage::Changelogs,
                ))
            })
            .child(button(
                "staff-nav-playground",
                "staff:nav.playground",
                IconName::Flask,
                StaffPage::Playground,
            ))
            .into_any_element()
    }

    fn user_row(
        &self,
        id: SharedString,
        avatar_url: Option<String>,
        primary_text: String,
        secondary_text: String,
        user_id: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hovered = self.hovered_row.as_ref() == Some(&id);
        let theme = cx.theme();
        let muted = theme.typography.colors.muted;
        let primary_color = theme.colors.primary;
        let hover_id = id.clone();
        let avatar = match avatar_url {
            Some(url) => img(url)
                .size(px(ROW_AVATAR_SIZE))
                .rounded_full()
                .flex_none()
                .into_any_element(),
            None => paper::paper(
                PaperProps {
                    variant: PaperVariant::Soft,
                    color: primary_color.into(),
                    ..PaperProps::default()
                },
                cx,
            )
            .size(px(ROW_AVATAR_SIZE))
            .flex_none()
            .rounded_full()
            .justify_center()
            .items_center()
            .child(Icon::new(IconName::MagnifyingGlass).size(px(ROW_ICON_SIZE)))
            .into_any_element(),
        };
        shadowless_paper(
            PaperProps {
                variant: PaperVariant::Elevation,
                elevation: if hovered { paper::embossed(3, 1) } else { 0 },
                ..PaperProps::default()
            },
            cx,
        )
        .id(id)
        .transition_properties(
            &[gpui::TransitionProperty::Background],
            Duration::from_millis(150),
            gpui::css_ease,
        )
        .p(theme_spacing(1.5))
        .rounded(px(ROW_RADIUS))
        .cursor(CursorStyle::PointingHand)
        .on_hover(cx.listener(move |home, hovering: &bool, _window, cx| {
            if *hovering {
                home.hovered_row = Some(hover_id.clone());
            } else if home.hovered_row.as_ref() == Some(&hover_id) {
                home.hovered_row = None;
            }
            cx.notify();
        }))
        .on_click(cx.listener(move |home, _event, window, cx| {
            home.go_to_user(user_id.clone(), window, cx);
        }))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme_spacing(1.5))
                .child(avatar)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.1))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodyMd)
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .child(primary_text),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(secondary_text),
                        ),
                ),
        )
        .into_any_element()
    }
}

impl Render for StaffHome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let is_developer = self
            .chat
            .upgrade()
            .and_then(|chat| chat.read(cx).current_user(cx))
            .is_some_and(|user| mutualzz_client::staff::is_developer(&user));
        let key = self.key();
        let query_key = search_key(&key);
        let pages = key
            .enabled()
            .then(|| query_client::data::<UserPages>(&query_key, cx).cloned())
            .flatten()
            .unwrap_or_default();
        let is_fetching = key.enabled() && query_client::state(&query_key, cx).is_fetching;
        let results: Vec<User> = pages.iter().flatten().cloned().collect();
        let next_after = pages.last().and_then(|page| next_page_after(page));
        let is_snowflake = key.is_snowflake();
        let muted = cx.theme().typography.colors.muted;
        let status_text = |text: String| {
            div()
                .typography(TypographyLevel::BodySm)
                .text_color(muted)
                .text_center()
                .child(text)
        };

        let back_chat = self.chat.clone();
        let header = staff_panel_header(
            StaffPanelHeaderProps {
                title: t("staff:title").into(),
                icon: IconName::Shield,
                back_label: t("staff:exit").into(),
                on_back: std::rc::Rc::new(move |window, cx| {
                    let _ =
                        back_chat.update(cx, |chat, cx| chat.navigate_to_resume_route(window, cx));
                }),
                trailing: Some(self.nav_buttons(is_developer)),
            },
            window,
            cx,
        );

        let flag_options: Vec<SelectOption> = std::iter::once(SelectOption {
            value: SharedString::new_static(ANY_FLAG),
            label: t("staff:home.anyFlag").into(),
            variant: None,
            content: None,
        })
        .chain(search_flag_options().into_iter().map(|flag| SelectOption {
            value: SharedString::new_static(flag),
            label: SharedString::new_static(flag),
            variant: None,
            content: None,
        }))
        .collect();
        let flag_home = cx.weak_entity();
        let enter_home = cx.weak_entity();

        let search_card = mutualzz_ui::paper(
            PaperProps {
                variant: PaperVariant::Soft,
                elevation: paper::embossed(2, 0),
                ..PaperProps::default()
            },
            cx,
        )
        .rounded(px(CARD_RADIUS))
        .p(theme_spacing(2.0))
        .flex_col()
        .gap(theme_spacing(1.25))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(0.5))
                .child(
                    div()
                        .typography(TypographyLevel::TitleSm)
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(t("staff:home.findUser")),
                )
                .child(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .opacity(DESCRIPTION_OPACITY)
                        .child(t("staff:home.findUserDescription")),
                ),
        )
        .child(
            div()
                .on_key_down(move |event, window, cx| {
                    if event.keystroke.key != "enter" {
                        return;
                    }
                    let _ = enter_home.update(cx, |home, cx| {
                        let debounced = home.debounced.trim().to_owned();
                        if mutualzz_client::staff::is_snowflake_query(&debounced) {
                            home.go_to_user(debounced, window, cx);
                        }
                    });
                })
                .child(
                    Input::new(
                        "staff-user-search",
                        &self.query_input,
                        InputProps::default(),
                    )
                    .start_decorator(Icon::new(IconName::MagnifyingGlass)),
                ),
        )
        .child(
            Select::new(
                "staff-user-flag",
                SelectProps::default(),
                flag_options,
                Some(self.flag.clone()),
            )
            .on_change(move |flag, _window, cx| {
                let _ = flag_home.update(cx, |home, cx| home.set_flag(flag, cx));
            }),
        );

        let mut list: Vec<AnyElement> = Vec::new();
        if is_snowflake {
            list.push(self.user_row(
                SharedString::from("staff-user-exact-id"),
                None,
                t_args("staff:home.goToUserId", &[("id", &key.query)]),
                t("staff:home.exactIdLookup"),
                key.query.clone(),
                cx,
            ));
        }
        for user in &results {
            let avatar_url = self.rest.user_avatar_url(
                user,
                mutualzz_client::DefaultAvatarVersion::Light,
                256,
                true,
            );
            list.push(self.user_row(
                SharedString::from(format!("staff-user-row-{}", user.id)),
                Some(avatar_url),
                user_display_name(user).to_owned(),
                format!("@{}", user.username),
                user.id.clone(),
                cx,
            ));
        }
        if let Some(after) = next_after.clone() {
            let fetching_next = self.fetching_next;
            list.push(
                div()
                    .flex()
                    .justify_center()
                    .mt(px(LOAD_MORE_MARGIN))
                    .child(
                        Button::new(
                            "staff-user-load-more",
                            if fetching_next {
                                t("staff:home.loading")
                            } else {
                                t("staff:home.loadMore")
                            },
                            ButtonProps {
                                color: Color::Neutral.into(),
                                variant: Variant::Soft,
                                disabled: fetching_next,
                                ..ButtonProps::default()
                            },
                        )
                        .on_click(cx.listener(
                            move |home, _event, _window, cx| {
                                home.fetch_next_page(after.clone(), cx);
                            },
                        )),
                    )
                    .into_any_element(),
            );
        }

        let content = div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .w_full()
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(search_card)
            .when(is_fetching && !self.fetching_next, |column| {
                column.child(status_text(t("staff:home.searching")))
            })
            .when(
                !is_fetching && key.enabled() && results.is_empty() && !is_snowflake,
                |column| column.child(status_text(t("staff:home.noUsers"))),
            )
            .when(!list.is_empty(), |column| {
                column.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.5))
                        .children(list),
                )
            });

        div()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_w_0()
            .child(header)
            .child(
                staff_scroll_paper("staff-home-scroll", breakpoint, true, cx)
                    .items_center()
                    .gap(theme_spacing(1.25))
                    .child(content),
            )
    }
}
