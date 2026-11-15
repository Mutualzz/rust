use gpui::{Context, Entity, EventEmitter, SharedString, Task, Window, div, prelude::*, px};
use gpui_tokio::Tokio;
use mutualzz_client::{
    ClientState, ConnectionStatus, GatewayEvent, MessageEvent, RestClient, run_gateway,
};
use mutualzz_ui::ActiveTheme;

use crate::message_pane::MessagePane;

#[derive(Clone, PartialEq, Eq)]
enum Section {
    DirectMessages,
    Space(String),
}

pub enum ChatEvent {
    LoggedOut,
    SessionExpired,
}

pub struct ChatView {
    state: Entity<ClientState>,
    rest: RestClient,
    connection_status: ConnectionStatus,
    selected_section: Section,
    selected_channel_id: Option<String>,
    message_pane: Option<Entity<MessagePane>>,
    _gateway_task: Task<anyhow::Result<()>>,
    _event_task: Task<anyhow::Result<()>>,
}

impl EventEmitter<ChatEvent> for ChatView {}

impl ChatView {
    pub fn new(
        gateway_url: String,
        token: String,
        rest: RestClient,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = cx.new(|_cx| ClientState::default());
        let (event_sender, mut event_receiver) = tokio::sync::mpsc::unbounded_channel();

        let gateway_task = Tokio::spawn_result(cx, run_gateway(gateway_url, token, event_sender));

        let event_state = state.clone();
        let event_task = cx.spawn(async move |chat, cx| {
            while let Some(event) = event_receiver.recv().await {
                match event {
                    GatewayEvent::Status(status) => {
                        chat.update(cx, |chat, cx| {
                            chat.connection_status = status;
                            cx.notify();
                        })?;
                    }
                    GatewayEvent::AuthenticationFailed => {
                        chat.update(cx, |_chat, cx| cx.emit(ChatEvent::SessionExpired))?;
                    }
                    GatewayEvent::Dispatch {
                        ref name, ref data, ..
                    } => {
                        let is_ready = name == "READY";
                        match MessageEvent::parse(name, data) {
                            Ok(Some(message_event)) => {
                                chat.update(cx, |chat, cx| {
                                    chat.apply_message_event(message_event, cx)
                                })?;
                            }
                            Ok(None) => {}
                            Err(error) => eprintln!("failed to parse {name}: {error:#}"),
                        }
                        event_state.update(cx, |state, cx| {
                            if let Err(error) = state.apply(event) {
                                eprintln!("failed to apply gateway event: {error:#}");
                            }
                            mutualzz_ui::set_theme(state.current_theme_id.as_deref(), cx);
                            cx.notify();
                        });
                        if is_ready {
                            chat.update(cx, |chat, cx| chat.reload_open_channel(cx))?;
                        }
                    }
                }
            }
            Ok(())
        });

        Self {
            state,
            rest,
            connection_status: ConnectionStatus::Connecting,
            selected_section: Section::DirectMessages,
            selected_channel_id: None,
            message_pane: None,
            _gateway_task: gateway_task,
            _event_task: event_task,
        }
    }

    fn apply_message_event(&mut self, event: MessageEvent, cx: &mut Context<Self>) {
        let Some(pane) = &self.message_pane else {
            return;
        };
        pane.update(cx, |pane, cx| pane.apply_event(event, cx));
    }

    fn reload_open_channel(&mut self, cx: &mut Context<Self>) {
        let Some(pane) = &self.message_pane else {
            return;
        };
        pane.update(cx, |pane, cx| pane.reload(cx));
    }

    fn open_channel(
        &mut self,
        channel_id: String,
        channel_label: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.selected_channel_id.as_deref() == Some(channel_id.as_str()) {
            return;
        }
        let rest = self.rest.clone();
        self.selected_channel_id = Some(channel_id.clone());
        self.message_pane =
            Some(cx.new(|cx| MessagePane::new(channel_id, channel_label, rest, window, cx)));
        cx.notify();
    }

    fn log_out(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        Tokio::spawn_result(cx, async move { rest.logout().await }).detach();
        cx.emit(ChatEvent::LoggedOut);
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let state = self.state.read(cx);

        let display_name = state
            .current_user
            .as_ref()
            .map(|user| user.display_name().to_owned())
            .unwrap_or_default();

        let (status_label, status_color) = match self.connection_status {
            ConnectionStatus::Connecting => ("Connecting…", colors.text_muted),
            ConnectionStatus::Connected => ("Connected", colors.success),
            ConnectionStatus::Reconnecting => ("Reconnecting…", colors.warning),
        };

        let space_sidebar = div()
            .id("space-sidebar")
            .flex()
            .flex_col()
            .w(px(220.0))
            .h_full()
            .overflow_y_scroll()
            .p_2()
            .gap_1()
            .bg(colors.background)
            .child({
                let is_selected = self.selected_section == Section::DirectMessages;
                div()
                    .id("direct-messages")
                    .px_2()
                    .py_1()
                    .mb_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(colors.text_secondary)
                    .hover(|style| style.bg(colors.hover))
                    .when(is_selected, |row| {
                        row.bg(colors.selected).text_color(colors.text_primary)
                    })
                    .child("Direct Messages")
                    .on_click(cx.listener(|chat, _event, _window, cx| {
                        chat.selected_section = Section::DirectMessages;
                        cx.notify();
                    }))
            })
            .children(state.spaces.iter().map(|space| {
                let space_id = space.id.clone();
                let is_selected =
                    matches!(&self.selected_section, Section::Space(selected) if *selected == space.id);
                div()
                    .id(SharedString::from(format!("space-{}", space.id)))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(colors.text_secondary)
                    .hover(|style| style.bg(colors.hover))
                    .when(is_selected, |row| {
                        row.bg(colors.selected).text_color(colors.text_primary)
                    })
                    .child(space.name.clone())
                    .on_click(cx.listener(move |chat, _event, _window, cx| {
                        chat.selected_section = Section::Space(space_id.clone());
                        cx.notify();
                    }))
            }));

        let channels = match &self.selected_section {
            Section::DirectMessages => state.direct_message_channels(),
            Section::Space(space_id) => state.channels_in_space(space_id),
        };

        let channel_list = div()
            .id("channel-list")
            .flex()
            .flex_col()
            .w(px(240.0))
            .h_full()
            .overflow_y_scroll()
            .p_2()
            .gap_1()
            .bg(colors.surface)
            .children(channels.into_iter().map(|channel| {
                let channel_id = channel.id.clone();
                let channel_label = SharedString::from(state.channel_label(channel));
                let is_selected = self.selected_channel_id.as_deref() == Some(channel.id.as_str());
                div()
                    .id(SharedString::from(format!("channel-{}", channel.id)))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(colors.text_muted)
                    .hover(|style| style.bg(colors.hover))
                    .when(is_selected, |row| {
                        row.bg(colors.selected).text_color(colors.text_primary)
                    })
                    .child(channel_label.clone())
                    .on_click(cx.listener(move |chat, _event, window, cx| {
                        chat.open_channel(channel_id.clone(), channel_label.clone(), window, cx);
                    }))
            }));

        let header = div()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_2()
            .border_b_1()
            .border_color(colors.border)
            .child(div().text_color(status_color).child(status_label))
            .child(
                div()
                    .flex_1()
                    .text_color(colors.text_secondary)
                    .child(display_name),
            )
            .child(
                div()
                    .id("logout-button")
                    .px_3()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(colors.text_secondary)
                    .hover(|style| style.bg(colors.hover).text_color(colors.danger))
                    .child("Log out")
                    .on_click(cx.listener(|chat, _event, _window, cx| chat.log_out(cx))),
            );

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(colors.background)
            .text_color(colors.text_primary)
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(space_sidebar)
                    .child(channel_list)
                    .children(self.message_pane.clone()),
            )
    }
}
