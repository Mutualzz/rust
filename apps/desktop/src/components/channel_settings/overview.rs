use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{AnyElement, App, Context, Entity, FontWeight, Window, div, prelude::*};
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_protocol::ChannelType;
use mutualzz_ui::{ActiveTheme, DividerProps, Input, InputProps, InputState, StyledTypography};
use mutualzz_ui_core::{Breakpoint, TypographyLevel, breakpoint_for_width, theme_spacing};

use super::{ChannelSettingsModal, unsaved_changes_bar};
use crate::components::input_with_label::{InputWithLabelProps, input_with_label};
use crate::components::markdown::markdown_input::element::MarkdownInputElements;

const DIVIDER_OPACITY: f32 = 0.5;

pub(super) fn topic_input(
    rest: &RestClient,
    cx: &mut Context<ChannelSettingsModal>,
) -> Entity<InputState> {
    let atoms: Rc<dyn mutualzz_ui::InputAtoms> = Rc::new(MarkdownInputElements::new(
        rest.clone(),
        Rc::new(|_user_id: &str, _cx: &App| None),
        Rc::new(|_role_id: &str, _cx: &App| None),
    ));
    cx.new(|cx| {
        InputState::new(cx)
            .with_atoms(atoms)
            .with_multiline(1, None)
    })
}

impl ChannelSettingsModal {
    fn overview_dirty(&self, cx: &App) -> bool {
        self.name.read(cx).text() != self.base_name || self.topic.read(cx).text() != self.base_topic
    }

    fn reset_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.base_name.clone();
        let topic = self.base_topic.clone();
        self.name
            .update(cx, |input, cx| input.set_content(name, window, cx));
        self.topic
            .update(cx, |input, cx| input.set_content(topic, window, cx));
        cx.notify();
    }

    fn save_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving_overview {
            return;
        }
        let name = self.name.read(cx).text().to_owned();
        let topic = self.topic.read(cx).text().to_owned();
        let mut patch = serde_json::Map::new();
        if name != self.base_name {
            patch.insert("name".to_owned(), serde_json::Value::String(name));
        }
        if topic != self.base_topic {
            patch.insert("topic".to_owned(), serde_json::Value::String(topic));
        }
        if patch.is_empty() {
            return;
        }
        self.saving_overview = true;
        cx.notify();
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request = Tokio::spawn_result(cx, async move {
            rest.update_channel(&channel_id, &serde_json::Value::Object(patch))
                .await
        });
        let window_handle = window.window_handle();
        cx.spawn(async move |modal, cx| {
            let result = request.await;
            let _ = window_handle.update(cx, |_root, window, cx| {
                let _ = modal.update(cx, |modal, cx| {
                    modal.saving_overview = false;
                    match result {
                        Ok(channel) => {
                            modal.base_name = channel.name.clone().unwrap_or_default();
                            modal.base_topic = channel.topic.clone().unwrap_or_default();
                            modal.client_state.update(cx, |state, cx| {
                                state.upsert_channel(channel);
                                cx.notify();
                            });
                            modal.reset_overview(window, cx);
                        }
                        Err(error) => eprintln!("failed to update channel: {error:#}"),
                    }
                    cx.notify();
                });
            });
        })
        .detach();
    }

    pub(super) fn overview_page(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_category = self
            .channel(cx)
            .is_some_and(|channel| channel.channel_type == ChannelType::Category);
        let breakpoint = breakpoint_for_width(f32::from(window.viewport_size().width));
        let label_level = if breakpoint == Breakpoint::Xs {
            TypographyLevel::BodySm
        } else {
            TypographyLevel::BodyMd
        };
        let muted = cx.theme().typography.colors.muted;
        let dirty = self.overview_dirty(cx);
        let name_field = input_with_label(
            InputWithLabelProps {
                id: "channel-settings-name".into(),
                label: if is_category {
                    t("space:channels.createCategory.name").into()
                } else {
                    t("space:channels.create.name").into()
                },
                description: None,
                required: true,
                api_error: None,
                disabled: false,
                end_decorator: None,
            },
            &self.name,
            window,
            cx,
        );
        let topic_section = (!is_category).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(theme_spacing(5.0))
                .child(mutualzz_ui::divider(DividerProps::default(), cx).opacity(DIVIDER_OPACITY))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(1.25))
                        .child(
                            div()
                                .typography(label_level)
                                .font_weight(FontWeight::MEDIUM)
                                .child(t("space:channels.topic")),
                        )
                        .child(Input::new(
                            "channel-settings-topic",
                            &self.topic,
                            InputProps {
                                full_width: true,
                                ..InputProps::default()
                            },
                        ))
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(t("space:channels.topicHint")),
                        ),
                )
        });
        let unsaved = dirty.then(|| {
            let reset = cx.weak_entity();
            let save = cx.weak_entity();
            unsaved_changes_bar(
                "channel-overview",
                self.saving_overview,
                Rc::new(move |window, cx| {
                    let _ = reset.update(cx, |modal, cx| modal.reset_overview(window, cx));
                }),
                Rc::new(move |window, cx| {
                    let _ = save.update(cx, |modal, cx| modal.save_overview(window, cx));
                }),
                cx,
            )
        });
        div()
            .id("channel-settings-overview")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(theme_spacing(5.0))
            .pt(theme_spacing(2.5))
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap(theme_spacing(5.0))
                    .child(name_field)
                    .children(topic_section),
            )
            .children(unsaved)
            .into_any_element()
    }
}
