use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, EventEmitter, FontWeight, Pixels, Point, SharedString,
    Window, div, prelude::*, px,
};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::space_events::{
    SpaceEvent, can_create_events, can_manage_event, event_channel, visible_events,
};
use mutualzz_client::{ClientState, RestClient};
use mutualzz_i18n::{t, t_args, t_count};
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, CircularProgress, CircularProgressProps, IconButton,
    PaperProps, StyledTypography, Tooltip, TooltipPlacement, TooltipProps,
};
use mutualzz_ui_core::{
    Color, OverlaySurfaceRole, Size, SizeValue, SurfaceRole, TypographyLevel, theme_spacing,
};

use super::space_event_actions::{
    SpaceEventActionsProps, SpaceEventMenuProps, space_event_actions, space_event_menu_entries,
};
use super::space_event_card::{SpaceEventCardProps, event_channel_name, space_event_card};
use crate::components::context_menu::ContextMenu;
use crate::components::context_menu::message_context_menu::message_menu_elevation;
use crate::components::paper::{self, paper};
use crate::components::space::space_banner::url_resource;
use crate::components::user::user_avatar::{AvatarCosmetics, user_avatar_with_cosmetics};
use crate::components::{button, icon_button, tooltip};
use crate::stores::space_event_queries;

const MODAL_WIDTH: f32 = 560.0;
const MODAL_MAX_HEIGHT: f32 = 720.0;
const MODAL_VIEWPORT_FRACTION: f32 = 0.9;
const MODAL_HEIGHT_FRACTION: f32 = 0.85;
const MODAL_RADIUS: f32 = 12.0;
const AVATAR_SIZE: f32 = 28.0;

pub enum SpaceEventsModalEvent {
    Close,
    Create,
    Edit(Box<SpaceEvent>),
    Cancel(Box<SpaceEvent>),
}

pub struct SpaceEventsModal {
    rest: RestClient,
    client_state: Entity<ClientState>,
    space_id: String,
    selected_id: Option<String>,
    context_menu: Entity<ContextMenu>,
}

impl EventEmitter<SpaceEventsModalEvent> for SpaceEventsModal {}

impl SpaceEventsModal {
    pub fn new(
        rest: RestClient,
        client_state: Entity<ClientState>,
        space_id: String,
        initial_event_id: Option<String>,
        cx: &mut Context<Self>,
    ) -> Self {
        space_event_queries::ensure_space_events(&rest, &space_id, cx);
        Self {
            rest,
            client_state,
            space_id,
            selected_id: initial_event_id,
            context_menu: ContextMenu::entity(cx),
        }
    }

    pub fn space_id(&self) -> &str {
        &self.space_id
    }

    pub fn select(&mut self, event_id: Option<String>, cx: &mut Context<Self>) {
        self.selected_id = event_id;
        cx.notify();
    }

    fn open_menu(
        &mut self,
        event: SpaceEvent,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let can_manage = can_manage_event(self.client_state.read(cx), &event);
        let edit_modal = cx.weak_entity();
        let cancel_modal = cx.weak_entity();
        let entries = space_event_menu_entries(SpaceEventMenuProps {
            rest: self.rest.clone(),
            event,
            can_manage,
            on_edit: Rc::new(move |event, _window, cx| {
                let event = Box::new(event.clone());
                let _ =
                    edit_modal.update(cx, |_modal, cx| cx.emit(SpaceEventsModalEvent::Edit(event)));
            }),
            on_cancel: Rc::new(move |event, _window, cx| {
                let event = Box::new(event.clone());
                let _ = cancel_modal.update(cx, |_modal, cx| {
                    cx.emit(SpaceEventsModalEvent::Cancel(event))
                });
            }),
        });
        self.context_menu.update(cx, |menu, cx| {
            menu.show(position, message_menu_elevation(), entries, window, cx);
        });
    }

    fn event_card(
        &self,
        event: &SpaceEvent,
        detail: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let state = self.client_state.read(cx);
        let raw_channel_name = event_channel(state, event).and_then(|channel| channel.name.clone());
        let can_manage = can_manage_event(state, event);
        let channel_name = raw_channel_name.map(|name| {
            event_channel_name(
                &format!("space-event-channel-{}-{detail}", event.id),
                &name,
                window,
                cx,
            )
        });
        let menu_modal = cx.weak_entity();
        let menu_event = event.clone();
        let actions = space_event_actions(
            SpaceEventActionsProps {
                id: SharedString::from(format!("space-event-{}", event.id)),
                rest: self.rest.clone(),
                event: event.clone(),
                can_manage,
                on_more: Rc::new(move |position, window, cx| {
                    let event = menu_event.clone();
                    let _ = menu_modal
                        .update(cx, |modal, cx| modal.open_menu(event, position, window, cx));
                }),
            },
            cx,
        );
        let on_open = (!detail).then(|| {
            let open_modal = cx.weak_entity();
            let event_id = event.id.clone();
            Rc::new(move |_window: &mut Window, cx: &mut App| {
                let event_id = event_id.clone();
                let _ = open_modal.update(cx, |modal, cx| modal.select(Some(event_id), cx));
            }) as super::space_event_card::OpenEvent
        });
        let cover = event
            .image
            .as_deref()
            .and_then(|hash| self.rest.space_event_cover_url(&self.space_id, hash))
            .map(|url| url_resource(&url));
        space_event_card(
            SpaceEventCardProps {
                id: SharedString::from(format!("space-event-card-{}", event.id)),
                event: event.clone(),
                channel_name,
                cover,
                full_description: detail,
                show_interested: true,
                actions,
                on_open,
            },
            cx,
        )
    }

    fn interested_list(&self, event: &SpaceEvent, cx: &mut Context<Self>) -> AnyElement {
        space_event_queries::ensure_interested(&self.rest, &self.space_id, &event.id, cx);
        let text_colors = cx.theme().typography.colors;
        let loading = space_event_queries::interested_loading(&self.space_id, &event.id, cx);
        let entries =
            space_event_queries::interested(&self.space_id, &event.id, cx).unwrap_or_default();
        let known_members = self
            .client_state
            .read(cx)
            .known_space_members(&self.space_id);
        let content: Vec<AnyElement> = if loading {
            vec![
                div()
                    .flex()
                    .justify_center()
                    .py(theme_spacing(2.0))
                    .child(CircularProgress::new(
                        "space-event-interested-loading",
                        CircularProgressProps {
                            size: SizeValue::Size(Size::Sm),
                            ..CircularProgressProps::default()
                        },
                    ))
                    .into_any_element(),
            ]
        } else if entries.is_empty() {
            vec![
                div()
                    .typography(TypographyLevel::BodySm)
                    .text_color(text_colors.muted)
                    .child(t("space:events.interestedEmpty"))
                    .into_any_element(),
            ]
        } else {
            entries
                .iter()
                .map(|entry| {
                    let member = known_members
                        .iter()
                        .find(|member| member.user_id == entry.user_id);
                    let name = member
                        .map(|member| member.display_name())
                        .or_else(|| {
                            entry.user.as_ref().map(|user| {
                                user.global_name
                                    .clone()
                                    .unwrap_or_else(|| user.username.clone())
                            })
                        })
                        .unwrap_or_else(|| t("space:events.unknownUser"));
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(theme_spacing(2.0))
                        .child(user_avatar_with_cosmetics(
                            entry.user.as_ref(),
                            &self.rest,
                            AVATAR_SIZE,
                            false,
                            AvatarCosmetics {
                                member: member
                                    .and_then(|member| member.equipped_cosmetics.as_ref()),
                                ..AvatarCosmetics::default()
                            },
                            cx,
                        ))
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name),
                        )
                        .into_any_element()
                })
                .collect()
        };
        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .child(
                div()
                    .typography(TypographyLevel::BodyXs)
                    .font_weight(FontWeight::BOLD)
                    .text_color(text_colors.secondary)
                    .child(
                        t_count("space:events.interestedTitle", event.interested_count, &[])
                            .to_uppercase(),
                    ),
            )
            .children(content)
            .into_any_element()
    }

    fn header_icon_button(
        id: &'static str,
        icon: Icon,
        label: String,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        Tooltip::new(
            SharedString::from(format!("{id}-tooltip")),
            TooltipProps {
                placement: TooltipPlacement::Top,
                ..tooltip::props(label.clone())
            },
        )
        .child(
            IconButton::new(id, icon, icon_button::default_props(cx))
                .aria_label(label)
                .on_click(cx.listener(move |modal, _click, _window, cx| on_click(modal, cx))),
        )
        .into_any_element()
    }
}

impl Render for SpaceEventsModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        space_event_queries::ensure_space_events(&self.rest, &self.space_id, cx);
        let text_colors = cx.theme().typography.colors;
        let viewport = window.viewport_size();
        let width = (f32::from(viewport.width) * MODAL_VIEWPORT_FRACTION).min(MODAL_WIDTH);
        let height = (f32::from(viewport.height) * MODAL_HEIGHT_FRACTION).min(MODAL_MAX_HEIGHT);
        let loading = space_event_queries::space_events_loading(&self.space_id, cx);
        let all_events = space_event_queries::space_events(&self.space_id, cx).unwrap_or_default();
        let (events, can_create, creator_name) = {
            let state = self.client_state.read(cx);
            let events = visible_events(state, &all_events);
            let can_create = can_create_events(state, &self.space_id);
            let selected = self
                .selected_id
                .as_deref()
                .and_then(|selected_id| events.iter().find(|event| event.id == selected_id));
            let creator_name = selected
                .and_then(|event| event.creator_id.as_deref())
                .and_then(|creator_id| {
                    state
                        .known_space_members(&self.space_id)
                        .into_iter()
                        .find(|member| member.user_id == creator_id)
                })
                .map(|member| member.display_name());
            (events, can_create, creator_name)
        };
        let selected = self
            .selected_id
            .as_deref()
            .and_then(|selected_id| events.iter().find(|event| event.id == selected_id))
            .cloned();

        let mut header = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme_spacing(2.0));
        if selected.is_some() {
            header = header.child(Self::header_icon_button(
                "space-events-back",
                Icon::new(IconName::ArrowLeft).weight(Weight::Bold),
                t("space:events.back"),
                |modal, cx| modal.select(None, cx),
                cx,
            ));
        }
        header = header.child(
            div()
                .flex_1()
                .min_w_0()
                .typography(TypographyLevel::H5)
                .font_weight(FontWeight::BOLD)
                .child(if selected.is_some() {
                    t("space:events.details")
                } else {
                    t_count("space:events.count", events.len() as i64, &[])
                }),
        );
        if selected.is_none() && can_create {
            header =
                header.child(
                    Button::new(
                        "space-events-create",
                        t("space:events.create"),
                        ButtonProps {
                            color: Color::Primary.into(),
                            size: SizeValue::Size(Size::Sm),
                            ..button::default_props()
                        },
                    )
                    .start_decorator(Icon::new(IconName::CalendarPlus).weight(Weight::Fill))
                    .on_click(cx.listener(|_modal, _click, _window, cx| {
                        cx.emit(SpaceEventsModalEvent::Create)
                    })),
                );
        }
        header = header.child(Self::header_icon_button(
            "space-events-close",
            Icon::new(IconName::X).weight(Weight::Bold),
            t("common:close"),
            |_modal, cx| cx.emit(SpaceEventsModalEvent::Close),
            cx,
        ));

        let body: Vec<AnyElement> = if loading {
            vec![
                div()
                    .flex()
                    .justify_center()
                    .py(theme_spacing(6.0))
                    .child(CircularProgress::new(
                        "space-events-loading",
                        CircularProgressProps {
                            size: SizeValue::Size(Size::Sm),
                            ..CircularProgressProps::default()
                        },
                    ))
                    .into_any_element(),
            ]
        } else if let Some(event) = selected.as_ref() {
            let mut children = vec![self.event_card(event, true, window, cx)];
            if let Some(name) = creator_name {
                children.push(
                    div()
                        .typography(TypographyLevel::BodySm)
                        .text_color(text_colors.muted)
                        .child(t_args("space:events.createdBy", &[("name", &name)]))
                        .into_any_element(),
                );
            }
            children.push(self.interested_list(event, cx));
            children
        } else if events.is_empty() {
            vec![
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(theme_spacing(1.5))
                    .flex_1()
                    .py(theme_spacing(6.0))
                    .text_center()
                    .child(
                        div()
                            .typography(TypographyLevel::H6)
                            .font_weight(FontWeight::BOLD)
                            .child(t("space:events.empty")),
                    )
                    .child(
                        div()
                            .typography(TypographyLevel::BodySm)
                            .text_color(text_colors.secondary)
                            .child(if can_create {
                                t("space:events.emptyBody")
                            } else {
                                t("space:events.emptyBodyMember")
                            }),
                    )
                    .into_any_element(),
            ]
        } else {
            events
                .iter()
                .map(|event| self.event_card(event, false, window, cx))
                .collect()
        };

        paper(
            PaperProps {
                elevation: paper::embossed(5, 1),
                surface_role: Some(SurfaceRole::Overlay(OverlaySurfaceRole::Modal)),
                ..paper::default_props()
            },
            cx,
        )
        .flex_col()
        .gap(theme_spacing(4.0))
        .p(theme_spacing(5.0))
        .rounded(px(MODAL_RADIUS))
        .w(px(width))
        .h(px(height))
        .child(header)
        .child(
            div()
                .id("space-events-body")
                .flex()
                .flex_col()
                .gap(theme_spacing(2.5))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(body),
        )
        .child(self.context_menu.clone())
    }
}
