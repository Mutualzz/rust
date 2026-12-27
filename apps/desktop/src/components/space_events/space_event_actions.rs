use std::rc::Rc;

use gpui::{AnyElement, App, ClipboardItem, Pixels, Point, SharedString, Window, prelude::*};
use gpui_phosphor::{Icon, IconName, Weight};
use mutualzz_client::RestClient;
use mutualzz_client::app_url::build_space_event_url;
use mutualzz_client::space_events::{
    SPACE_EVENT_STATUS_ACTIVE, SPACE_EVENT_STATUS_COMPLETED, SPACE_EVENT_STATUS_SCHEDULED,
    SpaceEvent, can_start_by_hand, is_live,
};
use mutualzz_i18n::{t, t_args};
use mutualzz_ui::{Button, ButtonProps, IconButton, IconButtonProps, Tooltip, TooltipPlacement};
use mutualzz_ui_core::{Color, Size, SizeValue, Variant};

use crate::components::context_item::ContextItem;
use crate::components::context_menu::ContextMenuEntry;
use crate::components::modals::delete_confirm::{DeleteRequest, confirm_delete};
use crate::components::{button, icon_button, toast, tooltip};
use crate::stores::space_event_queries;

pub type EventMenuOpen = Rc<dyn Fn(Point<Pixels>, &mut Window, &mut App)>;
pub type EventAction = Rc<dyn Fn(&SpaceEvent, &mut Window, &mut App)>;

pub struct SpaceEventActionsProps {
    pub id: SharedString,
    pub rest: RestClient,
    pub event: SpaceEvent,
    pub can_manage: bool,
    pub on_more: EventMenuOpen,
}

fn small_button(color: Color, variant: Variant, loading: bool, disabled: bool) -> ButtonProps {
    ButtonProps {
        color: color.into(),
        variant,
        size: SizeValue::Size(Size::Sm),
        loading,
        disabled,
        ..button::default_props()
    }
}

fn set_status(rest: &RestClient, event: &SpaceEvent, status: u8, cx: &mut App) {
    space_event_queries::set_status(rest, &event.space_id, &event.id, status, cx).detach();
}

pub fn space_event_actions(props: SpaceEventActionsProps, cx: &App) -> Vec<AnyElement> {
    let SpaceEventActionsProps {
        id,
        rest,
        event,
        can_manage,
        on_more,
    } = props;
    let status_pending = space_event_queries::is_status_pending(&event.id, cx);
    let mut actions = Vec::new();
    if can_manage && can_start_by_hand(&event) {
        let start_rest = rest.clone();
        let start_event = event.clone();
        actions.push(
            Button::new(
                SharedString::from(format!("{id}-start")),
                t("space:events.start"),
                small_button(Color::Success, Variant::Soft, status_pending, false),
            )
            .start_decorator(Icon::new(IconName::Play).weight(Weight::Fill))
            .on_click(move |_click, _window, cx| {
                set_status(&start_rest, &start_event, SPACE_EVENT_STATUS_ACTIVE, cx)
            })
            .into_any_element(),
        );
    }
    if can_manage && is_live(&event) {
        let end_rest = rest.clone();
        let end_event = event.clone();
        actions.push(
            Button::new(
                SharedString::from(format!("{id}-end")),
                t("space:events.end"),
                small_button(Color::Danger, Variant::Soft, status_pending, false),
            )
            .start_decorator(Icon::new(IconName::Stop).weight(Weight::Fill))
            .on_click(move |_click, _window, cx| {
                set_status(&end_rest, &end_event, SPACE_EVENT_STATUS_COMPLETED, cx)
            })
            .into_any_element(),
        );
    }
    let interested = event.interested;
    let interest_rest = rest.clone();
    let interest_event = event.clone();
    actions.push(
        Button::new(
            SharedString::from(format!("{id}-interested")),
            t("space:events.interested"),
            small_button(
                if interested {
                    Color::Primary
                } else {
                    Color::Neutral
                },
                if interested {
                    Variant::Solid
                } else {
                    Variant::Soft
                },
                false,
                space_event_queries::is_interest_pending(&event.id, cx),
            ),
        )
        .start_decorator(if interested {
            Icon::new(IconName::Check).weight(Weight::Bold)
        } else {
            Icon::new(IconName::Star).weight(Weight::Fill)
        })
        .on_click(move |_click, _window, cx| {
            space_event_queries::toggle_interest(
                &interest_rest,
                &interest_event.space_id,
                &interest_event.id,
                !interested,
                cx,
            )
        })
        .into_any_element(),
    );
    actions.push(
        Tooltip::new(
            SharedString::from(format!("{id}-more-tooltip")),
            mutualzz_ui::TooltipProps {
                placement: TooltipPlacement::Top,
                ..tooltip::props(t("space:events.more"))
            },
        )
        .child(
            IconButton::new(
                SharedString::from(format!("{id}-more")),
                Icon::new(IconName::DotsThree).weight(Weight::Bold),
                IconButtonProps {
                    size: SizeValue::Size(Size::Sm),
                    ..icon_button::default_props(cx)
                },
            )
            .aria_label(t("space:events.more"))
            .on_click(move |click, window, cx| on_more(click.position(), window, cx)),
        )
        .into_any_element(),
    );
    actions
}

pub struct SpaceEventMenuProps {
    pub rest: RestClient,
    pub event: SpaceEvent,
    pub can_manage: bool,
    pub on_edit: EventAction,
    pub on_cancel: EventAction,
}

pub fn space_event_menu_entries(props: SpaceEventMenuProps) -> Vec<ContextMenuEntry> {
    let SpaceEventMenuProps {
        rest,
        event,
        can_manage,
        on_edit,
        on_cancel,
    } = props;
    let mut entries = Vec::new();
    if can_manage {
        let edit_event = event.clone();
        entries.push(ContextMenuEntry::Item(
            ContextItem::new(t("space:events.edit"), move |window, cx| {
                on_edit(&edit_event, window, cx)
            })
            .end_icon(IconName::PencilSimple, Weight::Fill),
        ));
    }
    if can_manage && can_start_by_hand(&event) {
        let start_rest = rest.clone();
        let start_event = event.clone();
        entries.push(ContextMenuEntry::Item(
            ContextItem::new(t("space:events.start"), move |_window, cx| {
                set_status(&start_rest, &start_event, SPACE_EVENT_STATUS_ACTIVE, cx)
            })
            .end_icon(IconName::Play, Weight::Fill),
        ));
    }
    if can_manage && is_live(&event) {
        let end_rest = rest.clone();
        let end_event = event.clone();
        entries.push(ContextMenuEntry::Item(
            ContextItem::new(t("space:events.end"), move |_window, cx| {
                set_status(&end_rest, &end_event, SPACE_EVENT_STATUS_COMPLETED, cx)
            })
            .end_icon(IconName::Stop, Weight::Fill),
        ));
    }
    let link = build_space_event_url(&event.space_id, &event.id);
    entries.push(ContextMenuEntry::Item(
        ContextItem::new(t("space:events.copyLink"), move |_window, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(link.clone()));
            toast::show_success(t("space:events.linkCopied"), cx);
        })
        .end_icon(IconName::Link, Weight::Bold),
    ));
    if can_manage {
        entries.push(ContextMenuEntry::MutedDivider);
        if event.status == SPACE_EVENT_STATUS_SCHEDULED {
            let cancel_event = event.clone();
            entries.push(ContextMenuEntry::Item(
                ContextItem::new(t("space:events.cancel"), move |window, cx| {
                    on_cancel(&cancel_event, window, cx)
                })
                .color(Color::Danger)
                .end_icon(IconName::XCircle, Weight::Fill),
            ));
        }
        let delete_rest = rest;
        let delete_event = event;
        entries.push(ContextMenuEntry::Item(
            ContextItem::new(t("space:events.delete"), move |window, cx| {
                let confirm_rest = delete_rest.clone();
                let space_id = delete_event.space_id.clone();
                let event_id = delete_event.id.clone();
                confirm_delete(
                    DeleteRequest {
                        modal_id: format!("space-event-delete-{event_id}"),
                        title: t("space:events.delete").into(),
                        description: t_args(
                            "space:events.deleteBody",
                            &[("name", &delete_event.name)],
                        )
                        .into(),
                        on_confirm: Rc::new(move |_window, cx| {
                            space_event_queries::delete_event(
                                &confirm_rest,
                                &space_id,
                                &event_id,
                                cx,
                            )
                        }),
                    },
                    window,
                    cx,
                );
            })
            .color(Color::Danger)
            .end_icon(IconName::Trash, Weight::Fill),
        ));
    }
    entries
}
