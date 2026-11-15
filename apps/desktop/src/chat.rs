use gpui::{Context, Entity, SharedString, Task, Window, div, prelude::*, px, rgb};
use gpui_tokio::Tokio;
use mutualzz_client::{ClientState, GatewayEvent, RestClient, run_gateway};
use mutualzz_protocol::Message;

enum LoadState {
    Loading,
    Loaded,
    Failed(SharedString),
}

struct MessagePane {
    channel_name: SharedString,
    messages: Vec<Message>,
    load_state: LoadState,
    _load_task: Task<()>,
}

impl MessagePane {
    fn new(
        channel_id: String,
        channel_name: SharedString,
        rest: RestClient,
        cx: &mut Context<Self>,
    ) -> Self {
        let fetch =
            Tokio::spawn_result(cx, async move { rest.channel_messages(&channel_id).await });

        let load_task = cx.spawn(async move |pane, cx| {
            let result = fetch.await;
            let _ = pane.update(cx, |pane, cx| {
                match result {
                    Ok(messages) => {
                        pane.messages = messages;
                        pane.load_state = LoadState::Loaded;
                    }
                    Err(error) => pane.load_state = LoadState::Failed(format!("{error:#}").into()),
                }
                cx.notify();
            });
        });

        Self {
            channel_name,
            messages: Vec::new(),
            load_state: LoadState::Loading,
            _load_task: load_task,
        }
    }
}

impl Render for MessagePane {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.load_state {
            LoadState::Loading => div().p_4().child("Loading messages…"),
            LoadState::Failed(error) => div().p_4().text_color(rgb(0xf23f43)).child(error.clone()),
            LoadState::Loaded => {
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .children(self.messages.iter().map(|message| {
                        let author_name = message
                            .author
                            .as_ref()
                            .map(|author| {
                                author
                                    .global_name
                                    .clone()
                                    .unwrap_or_else(|| author.username.clone())
                            })
                            .unwrap_or_else(|| "Unknown".to_owned());
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().text_color(rgb(0xf2f3f5)).child(author_name))
                            .child(
                                div()
                                    .text_color(rgb(0xdbdee1))
                                    .child(message.content.clone().unwrap_or_default()),
                            )
                    }))
            }
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .bg(rgb(0x313338))
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(0x26272b))
                    .child(format!("# {}", self.channel_name)),
            )
            .child(
                div()
                    .id("messages")
                    .flex_1()
                    .overflow_y_scroll()
                    .child(body),
            )
    }
}

pub struct ChatView {
    state: Entity<ClientState>,
    rest: RestClient,
    connection_status: SharedString,
    selected_space_id: Option<String>,
    selected_channel_id: Option<String>,
    message_pane: Option<Entity<MessagePane>>,
    _gateway_task: Task<anyhow::Result<()>>,
    _event_task: Task<anyhow::Result<()>>,
}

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
                let is_ready =
                    matches!(&event, GatewayEvent::Dispatch { name, .. } if name == "READY");
                event_state.update(cx, |state, cx| {
                    if let Err(error) = state.apply(event) {
                        eprintln!("failed to apply gateway event: {error:#}");
                    }
                    cx.notify();
                });
                if is_ready {
                    chat.update(cx, |chat, cx| {
                        chat.connection_status = "Connected".into();
                        cx.notify();
                    })?;
                }
            }
            chat.update(cx, |chat, cx| {
                chat.connection_status = "Disconnected".into();
                cx.notify();
            })?;
            Ok(())
        });

        Self {
            state,
            rest,
            connection_status: "Connecting…".into(),
            selected_space_id: None,
            selected_channel_id: None,
            message_pane: None,
            _gateway_task: gateway_task,
            _event_task: event_task,
        }
    }

    fn open_channel(
        &mut self,
        channel_id: String,
        channel_name: SharedString,
        cx: &mut Context<Self>,
    ) {
        if self.selected_channel_id.as_deref() == Some(channel_id.as_str()) {
            return;
        }
        let rest = self.rest.clone();
        self.selected_channel_id = Some(channel_id.clone());
        self.message_pane = Some(cx.new(|cx| MessagePane::new(channel_id, channel_name, rest, cx)));
        cx.notify();
    }
}

impl Render for ChatView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);

        let display_name = state
            .current_user
            .as_ref()
            .map(|user| {
                user.global_name
                    .clone()
                    .unwrap_or_else(|| user.username.clone())
            })
            .unwrap_or_default();

        let space_sidebar = div()
            .id("space-sidebar")
            .flex()
            .flex_col()
            .w(px(220.0))
            .h_full()
            .overflow_y_scroll()
            .p_2()
            .gap_1()
            .bg(rgb(0x1a1b1e))
            .children(state.spaces.iter().map(|space| {
                let space_id = space.id.clone();
                let is_selected = self.selected_space_id.as_deref() == Some(space.id.as_str());
                div()
                    .id(SharedString::from(format!("space-{}", space.id)))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0x2b2d31)))
                    .when(is_selected, |row| row.bg(rgb(0x35373c)))
                    .child(space.name.clone())
                    .on_click(cx.listener(move |chat, _event, _window, cx| {
                        chat.selected_space_id = Some(space_id.clone());
                        cx.notify();
                    }))
            }));

        let channels = match &self.selected_space_id {
            Some(space_id) => state.channels_in_space(space_id),
            None => Vec::new(),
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
            .children(channels.into_iter().map(|channel| {
                let channel_id = channel.id.clone();
                let channel_name = SharedString::from(channel.name.clone().unwrap_or_default());
                let is_selected = self.selected_channel_id.as_deref() == Some(channel.id.as_str());
                div()
                    .id(SharedString::from(format!("channel-{}", channel.id)))
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .text_color(rgb(0xb5bac1))
                    .hover(|style| style.bg(rgb(0x2b2d31)))
                    .when(is_selected, |row| {
                        row.bg(rgb(0x35373c)).text_color(rgb(0xffffff))
                    })
                    .child(format!("# {channel_name}"))
                    .on_click(cx.listener(move |chat, _event, _window, cx| {
                        chat.open_channel(channel_id.clone(), channel_name.clone(), cx);
                    }))
            }));

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x1e1f22))
            .text_color(rgb(0xffffff))
            .child(
                div()
                    .px_4()
                    .py_2()
                    .child(format!("{} · {}", self.connection_status, display_name)),
            )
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
