mod invites;
mod overview;
mod permissions;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, ScrollHandle, SharedString, Subscription, Task,
    Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::channel_overwrites::{OverwriteDraftMap, build_overwrite_draft_map};
use mutualzz_client::permissions::{
    PERMISSION_CREATE_INVITES, PERMISSION_MANAGE_CHANNELS, PERMISSION_MANAGE_ROLES,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::t;
use mutualzz_protocol::{Channel, ChannelType};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, IconButton, IconButtonProps, InputState, InputStateEvent,
    PaperProps, StyledTypography,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, Variant,
    theme_spacing,
};

use crate::components::icon_button;
use crate::components::paper::{self, paper};

const MODAL_WIDTH_FRACTION: f32 = 0.6;
const MODAL_HEIGHT_FRACTION: f32 = 0.75;
const MODAL_RADIUS: f32 = 24.0;
const SIDEBAR_WIDTH: f32 = 175.0;
const HEADER_CLOSE_MARGIN: f32 = 8.0;
const SIDEBAR_BUTTON_PADDING: f32 = 5.0;
const UNSAVED_BAR_RADIUS: f32 = 12.0;
const UNSAVED_BAR_MAX_WIDTH: f32 = 960.0;
const UNSAVED_BAR_SIDE_MARGIN: f32 = 16.0;
const UNSAVED_BUTTON_GAP: f32 = 10.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ChannelSettingsPage {
    Overview,
    Permissions,
    Invites,
}

impl ChannelSettingsPage {
    fn title(self) -> String {
        match self {
            ChannelSettingsPage::Overview => t("space:channels.pages.overview"),
            ChannelSettingsPage::Permissions => t("space:channels.pages.permissions"),
            ChannelSettingsPage::Invites => t("space:channels.pages.invites"),
        }
    }

    fn icon(self) -> IconName {
        match self {
            ChannelSettingsPage::Overview => IconName::PaintBrush,
            ChannelSettingsPage::Permissions => IconName::GearSix,
            ChannelSettingsPage::Invites => IconName::PaperPlaneTilt,
        }
    }

    fn permission(self) -> u64 {
        match self {
            ChannelSettingsPage::Overview => PERMISSION_MANAGE_CHANNELS,
            ChannelSettingsPage::Permissions => PERMISSION_MANAGE_ROLES,
            ChannelSettingsPage::Invites => PERMISSION_CREATE_INVITES,
        }
    }
}

pub enum ChannelSettingsEvent {
    Close,
}

pub struct ChannelSettingsModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    channel_id: String,
    page: ChannelSettingsPage,
    name: Entity<InputState>,
    topic: Entity<InputState>,
    topic_emojis: Entity<crate::components::emoji_autocomplete::EmojiAutocomplete>,
    topic_toolbar: Entity<crate::components::markdown::hover_toolbar::HoverToolbar>,
    base_name: String,
    base_topic: String,
    saving_overview: bool,
    drafts: OverwriteDraftMap,
    bases: OverwriteDraftMap,
    overwrite_fingerprint: String,
    selected_key: Option<String>,
    permission_search: Entity<InputState>,
    permissions_scroll: ScrollHandle,
    permission_group_jump: Option<gpui::Task<()>>,
    saving_overwrite: bool,
    add_picker_search: Option<Entity<InputState>>,
    copied_invite: Option<String>,
    hovered_invite: Option<String>,
    _invite_ticker: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ChannelSettingsEvent> for ChannelSettingsModal {}

fn overwrite_fingerprint(channel: Option<&Channel>) -> String {
    channel
        .and_then(|channel| channel.overwrites.as_ref())
        .map(|overwrites| {
            overwrites
                .iter()
                .map(|overwrite| {
                    format!(
                        "{}:{}:{}",
                        mutualzz_client::channel_overwrites::overwrite_key(overwrite),
                        overwrite.allow,
                        overwrite.deny
                    )
                })
                .collect::<Vec<_>>()
                .join("|")
        })
        .unwrap_or_default()
}

impl ChannelSettingsModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        channel_id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let channel = client_state.read(cx).channels.get(&channel_id).cloned();
        let base_name = channel
            .as_ref()
            .and_then(|channel| channel.name.clone())
            .unwrap_or_default();
        let base_topic = channel
            .as_ref()
            .and_then(|channel| channel.topic.clone())
            .unwrap_or_default();
        let name = cx.new(InputState::new);
        let topic = overview::topic_input(&rest, cx);
        name.update(cx, |input, cx| {
            input.set_content(base_name.clone(), window, cx)
        });
        topic.update(cx, |input, cx| {
            input.set_content(base_topic.clone(), window, cx)
        });
        let topic_toolbar = {
            let input = topic.clone();
            cx.new(|cx| crate::components::markdown::hover_toolbar::HoverToolbar::new(input, cx))
        };
        let topic_emojis = {
            let input = topic.clone();
            let rest = rest.clone();
            let client_state = client_state.clone();
            let channel_id = channel_id.clone();
            cx.new(|cx| {
                crate::components::emoji_autocomplete::EmojiAutocomplete::new(
                    input,
                    client_state,
                    rest,
                    Some(channel_id),
                    false,
                    cx,
                )
            })
        };
        let permission_search = cx.new(|cx| {
            InputState::new(cx).with_placeholder(t("space:roles.permissions.searchPlaceholder"))
        });
        let overwrites = channel
            .as_ref()
            .and_then(|channel| channel.overwrites.clone())
            .unwrap_or_default();
        let drafts = build_overwrite_draft_map(&overwrites);
        let selected_key = drafts.first().map(|(key, _draft)| key.clone());
        let mut subscriptions = Vec::new();
        for input in [&name, &topic, &permission_search] {
            subscriptions.push(
                cx.subscribe(input, |_modal, _input, _event: &InputStateEvent, cx| {
                    cx.notify()
                }),
            );
        }
        subscriptions.push(cx.observe(&client_state, |modal, _state, cx| {
            modal.sync_overwrites(cx);
            cx.notify();
        }));
        let invite_ticker = cx.spawn(async move |modal, cx| {
            loop {
                cx.background_executor()
                    .timer(crate::components::invite_table::INVITE_TICK)
                    .await;
                let Ok(()) = modal.update(cx, |modal, cx| {
                    if modal.page == ChannelSettingsPage::Invites {
                        cx.notify();
                    }
                }) else {
                    break;
                };
            }
        });
        Self {
            rest,
            client_state,
            space_id,
            channel_id,
            page: ChannelSettingsPage::Overview,
            name,
            topic,
            topic_emojis,
            topic_toolbar,
            base_name,
            base_topic,
            saving_overview: false,
            bases: drafts.clone(),
            overwrite_fingerprint: overwrite_fingerprint(channel.as_ref()),
            drafts,
            selected_key,
            permission_search,
            permissions_scroll: ScrollHandle::new(),
            permission_group_jump: None,
            saving_overwrite: false,
            add_picker_search: None,
            copied_invite: None,
            hovered_invite: None,
            _invite_ticker: Some(invite_ticker),
            _subscriptions: subscriptions,
        }
    }

    fn channel<'state>(&self, cx: &'state App) -> Option<&'state Channel> {
        self.client_state.read(cx).channels.get(&self.channel_id)
    }

    fn visible_pages_for(
        client_state: &Entity<ClientState>,
        channel_id: &str,
        cx: &App,
    ) -> Vec<ChannelSettingsPage> {
        let state = client_state.read(cx);
        let is_category = state
            .channels
            .get(channel_id)
            .is_some_and(|channel| channel.channel_type == ChannelType::Category);
        [
            ChannelSettingsPage::Overview,
            ChannelSettingsPage::Permissions,
            ChannelSettingsPage::Invites,
        ]
        .into_iter()
        .filter(|page| !(is_category && *page == ChannelSettingsPage::Invites))
        .filter(|page| state.has_channel_permission(channel_id, page.permission()))
        .collect()
    }

    fn select_page(
        &mut self,
        page: ChannelSettingsPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.page = page;
        if page == ChannelSettingsPage::Invites {
            crate::components::invite_table::ensure_space_invites(
                &self.rest,
                &self.client_state,
                &self.space_id,
                cx,
            );
        }
        if page == ChannelSettingsPage::Permissions {
            self.permission_search
                .update(cx, |input, cx| input.set_content(String::new(), window, cx));
        }
        cx.notify();
    }

    fn sidebar(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let accent = cx.theme().typography.colors.accent;
        let (channel_name, parent_name) = {
            let state = self.client_state.read(cx);
            let channel = state.channels.get(&self.channel_id);
            let parent_name = channel
                .and_then(|channel| channel.parent_id.as_ref())
                .and_then(|parent_id| state.channels.get(parent_id))
                .and_then(|parent| parent.name.clone());
            (
                channel
                    .and_then(|channel| channel.name.clone())
                    .unwrap_or_default(),
                parent_name,
            )
        };
        let buttons: Vec<AnyElement> =
            Self::visible_pages_for(&self.client_state, &self.channel_id, cx)
                .into_iter()
                .map(|page| {
                    let active = self.page == page;
                    Button::new(
                        SharedString::from(format!("channel-settings-page-{}", page.title())),
                        page.title(),
                        ButtonProps {
                            variant: if active {
                                Variant::Soft
                            } else {
                                Variant::Plain
                            },
                            disabled: active,
                            horizontal_align: mutualzz_ui::HorizontalAlign::Left,
                            padding: Some(px(SIDEBAR_BUTTON_PADDING)),
                            ..crate::components::button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(page.icon()).weight(Weight::Fill))
                    .on_click(cx.listener(move |modal, _event, window, cx| {
                        modal.select_page(page, window, cx)
                    }))
                    .into_any_element()
                })
                .collect();
        paper(
            PaperProps {
                elevation: paper::embossed(5, 0),
                ..paper::default_props()
            },
            cx,
        )
        .border_t_0()
        .border_l_0()
        .border_b_0()
        .flex_col()
        .flex_none()
        .justify_between()
        .w(px(SIDEBAR_WIDTH))
        .h_full()
        .py(theme_spacing(5.0))
        .px(theme_spacing(2.5))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .items_baseline()
                        .typography(TypographyLevel::BodySm)
                        .child(channel_name)
                        .children(parent_name.map(|parent| {
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(accent)
                                .child(format!(" {parent}"))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .children(buttons),
                ),
        )
        .into_any_element()
    }
}

pub(crate) fn unsaved_changes_bar(
    id: &'static str,
    disabled: bool,
    on_reset: mutualzz_ui::ModalCloseHandler,
    on_save: mutualzz_ui::ModalCloseHandler,
    cx: &App,
) -> AnyElement {
    div()
        .mt_auto()
        .flex()
        .justify_center()
        .w_full()
        .child(
            paper(
                PaperProps {
                    variant: mutualzz_ui::PaperVariant::Elevation,
                    elevation: paper::embossed(5, 3),
                    ..paper::default_props()
                },
                cx,
            )
            .flex_row()
            .justify_between()
            .items_center()
            .py(theme_spacing(2.0))
            .px(theme_spacing(4.0))
            .rounded(px(UNSAVED_BAR_RADIUS))
            .w_full()
            .max_w(px(UNSAVED_BAR_MAX_WIDTH))
            .mx(px(UNSAVED_BAR_SIDE_MARGIN))
            .child(
                div()
                    .typography(TypographyLevel::BodySm)
                    .child(t("space:roles.unsavedChanges")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(UNSAVED_BUTTON_GAP))
                    .child(
                        Button::new(
                            SharedString::from(format!("{id}-reset")),
                            t("common:reset"),
                            ButtonProps {
                                color: Color::Danger.into(),
                                variant: Variant::Plain,
                                disabled,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(move |_event, window, cx| on_reset(window, cx)),
                    )
                    .child(
                        Button::new(
                            SharedString::from(format!("{id}-save")),
                            t("common:saveChanges"),
                            ButtonProps {
                                color: Color::Success.into(),
                                variant: Variant::Solid,
                                disabled,
                                ..crate::components::button::default_props()
                            },
                        )
                        .on_click(move |_event, window, cx| on_save(window, cx)),
                    ),
            ),
        )
        .into_any_element()
}

impl Render for ChannelSettingsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        if self.channel(cx).is_none() {
            cx.emit(ChannelSettingsEvent::Close);
        }
        let sidebar = self.sidebar(cx);
        let page = self.page;
        let body = match page {
            ChannelSettingsPage::Overview => self.overview_page(window, cx),
            ChannelSettingsPage::Permissions => self.permissions_page(window, cx),
            ChannelSettingsPage::Invites => self.invites_page(window, cx),
        };
        let content_padding = page != ChannelSettingsPage::Permissions;
        paper(
            PaperProps {
                elevation: paper::embossed(3, 1),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_row()
        .w(viewport.width * MODAL_WIDTH_FRACTION)
        .h(viewport.height * MODAL_HEIGHT_FRACTION)
        .rounded(px(MODAL_RADIUS))
        .overflow_hidden()
        .child(sidebar)
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .h_full()
                .min_w_0()
                .overflow_hidden()
                .child(
                    paper(
                        PaperProps {
                            elevation: paper::embossed(3, 1),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .border_l_0()
                    .border_t_0()
                    .rounded_tr(px(MODAL_RADIUS))
                    .flex_row()
                    .flex_none()
                    .justify_between()
                    .items_center()
                    .px(theme_spacing(3.0))
                    .py(theme_spacing(4.0))
                    .child(
                        div()
                            .typography(TypographyLevel::H5)
                            .font_family(
                                crate::components::markdown::markdown_renderer::MONOSPACE_FONT,
                            )
                            .child(page.title()),
                    )
                    .child(
                        div().mr(px(HEADER_CLOSE_MARGIN)).child(
                            IconButton::new(
                                "channel-settings-close",
                                Icon::new(IconName::X),
                                IconButtonProps {
                                    variant: Variant::Plain,
                                    size: SizeValue::Size(Size::Sm),
                                    ..icon_button::default_props(cx)
                                },
                            )
                            .on_click(cx.listener(
                                |_modal, _event, _window, cx| cx.emit(ChannelSettingsEvent::Close),
                            )),
                        ),
                    ),
                )
                .child(
                    paper(
                        PaperProps {
                            elevation: paper::embossed(2, 1),
                            ..paper::default_props()
                        },
                        cx,
                    )
                    .id("channel-settings-page")
                    .transition_properties(
                        &[gpui::TransitionProperty::Background],
                        mutualzz_ui::QUICK_TRANSITION,
                        gpui::css_ease,
                    )
                    .border_t_0()
                    .border_l_0()
                    .border_b_0()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .gap(theme_spacing(1.25))
                    .when(content_padding, |page_paper| {
                        page_paper.px(theme_spacing(3.0)).py(theme_spacing(1.0))
                    })
                    .overflow_hidden()
                    .child(body),
                ),
        )
        .children(self.add_overwrite_picker(window, cx))
        .child(self.topic_emojis.clone())
        .child(self.topic_toolbar.clone())
    }
}
