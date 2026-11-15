use gpui::{
    AnyElement, App, Context, Entity, Focusable, FollowMode, KeyBinding, ListAlignment,
    ListScrollEvent, ListState, SharedString, Task, Window, actions, div, list, prelude::*, px,
};
use gpui_tokio::Tokio;
use mutualzz_client::{ChannelMessages, MessageChange, MessageEvent, RestClient};
use mutualzz_ui::{ActiveTheme, TextInput};

actions!(message_pane, [SendMessage]);

const COMPOSER_KEY_CONTEXT: &str = "MessageComposer";
const LOAD_OLDER_THRESHOLD: usize = 5;

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new(
        "enter",
        SendMessage,
        Some(COMPOSER_KEY_CONTEXT),
    )]);
}

enum LoadState {
    Loading,
    Loaded,
    Failed(SharedString),
}

pub struct MessagePane {
    channel_id: String,
    channel_label: SharedString,
    rest: RestClient,
    messages: ChannelMessages,
    list_state: ListState,
    load_state: LoadState,
    is_loading_older: bool,
    composer_input: Entity<TextInput>,
    send_error: Option<SharedString>,
    _load_task: Task<()>,
    _older_task: Task<()>,
}

impl MessagePane {
    pub fn new(
        channel_id: String,
        channel_label: SharedString,
        rest: RestClient,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let list_state = ListState::new(0, ListAlignment::Bottom, px(600.0));
        list_state.set_follow_mode(FollowMode::Tail);
        let weak_pane = cx.weak_entity();
        list_state.set_scroll_handler(move |event: &ListScrollEvent, _window, cx| {
            if event.visible_range.start <= LOAD_OLDER_THRESHOLD {
                let _ = weak_pane.update(cx, |pane, cx| pane.load_older(cx));
            }
        });

        let composer_input =
            cx.new(|cx| TextInput::new(format!("Message {channel_label}"), false, cx));
        window.focus(&composer_input.focus_handle(cx), cx);

        let mut pane = Self {
            messages: ChannelMessages::new(channel_id.clone()),
            channel_id,
            channel_label,
            rest,
            list_state,
            load_state: LoadState::Loading,
            is_loading_older: false,
            composer_input,
            send_error: None,
            _load_task: Task::ready(()),
            _older_task: Task::ready(()),
        };
        pane.start_loading(cx);
        pane
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.messages = ChannelMessages::new(self.channel_id.clone());
        self.list_state.reset(0);
        self.load_state = LoadState::Loading;
        self.is_loading_older = false;
        self._older_task = Task::ready(());
        self.start_loading(cx);
        cx.notify();
    }

    fn start_loading(&mut self, cx: &mut Context<Self>) {
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let fetch =
            Tokio::spawn_result(
                cx,
                async move { rest.channel_messages(&channel_id, None).await },
            );

        self._load_task = cx.spawn(async move |pane, cx| {
            let result = fetch.await;
            let _ = pane.update(cx, |pane, cx| {
                match result {
                    Ok(history) => {
                        pane.messages.load_history(history);
                        pane.list_state.reset(pane.messages.messages().len());
                        pane.list_state.scroll_to_end();
                        pane.load_state = LoadState::Loaded;
                    }
                    Err(error) => pane.load_state = LoadState::Failed(format!("{error:#}").into()),
                }
                cx.notify();
            });
        });
    }

    fn load_older(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.load_state, LoadState::Loaded)
            || self.is_loading_older
            || !self.messages.has_more_history()
        {
            return;
        }
        let Some(before_message_id) = self.messages.oldest_message_id().map(str::to_owned) else {
            return;
        };

        self.is_loading_older = true;
        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let fetch = Tokio::spawn_result(cx, async move {
            rest.channel_messages(&channel_id, Some(&before_message_id))
                .await
        });

        self._older_task = cx.spawn(async move |pane, cx| {
            let result = fetch.await;
            let _ = pane.update(cx, |pane, cx| {
                pane.is_loading_older = false;
                match result {
                    Ok(older) => {
                        let inserted_count = pane.messages.prepend_history(older);
                        pane.list_state.splice(0..0, inserted_count);
                    }
                    Err(error) => eprintln!("failed to load older messages: {error:#}"),
                }
                cx.notify();
            });
        });
    }

    pub fn apply_event(&mut self, event: MessageEvent, cx: &mut Context<Self>) {
        let Some(change) = self.messages.apply(event) else {
            return;
        };
        match change {
            MessageChange::Inserted(index) => self.list_state.splice(index..index, 1),
            MessageChange::Updated(index) => self.list_state.splice(index..index + 1, 1),
            MessageChange::Removed(index) => self.list_state.splice(index..index + 1, 0),
        }
        cx.notify();
    }

    fn send_message(&mut self, _: &SendMessage, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.composer_input.read(cx).text().trim().to_owned();
        if content.is_empty() {
            return;
        }
        self.composer_input
            .update(cx, |input, cx| input.clear(window, cx));
        self.send_error = None;

        let rest = self.rest.clone();
        let channel_id = self.channel_id.clone();
        let request =
            Tokio::spawn_result(
                cx,
                async move { rest.send_message(&channel_id, &content).await },
            );

        cx.spawn(async move |pane, cx| {
            let result = request.await;
            let _ = pane.update(cx, |pane, cx| match result {
                Ok(message) => pane.apply_event(MessageEvent::Created(message), cx),
                Err(error) => {
                    pane.send_error = Some(format!("Failed to send: {error:#}").into());
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn render_message(
        &mut self,
        index: usize,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = cx.theme().colors;
        let Some(message) = self.messages.messages().get(index) else {
            return div().into_any_element();
        };
        let author_name = message
            .author
            .as_ref()
            .map(|author| author.display_name().to_owned())
            .unwrap_or_else(|| "Unknown".to_owned());

        div()
            .px_4()
            .py_1()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_sm()
                    .text_color(colors.text_primary)
                    .child(author_name),
            )
            .child(
                div()
                    .text_color(colors.text_secondary)
                    .child(message.content.clone().unwrap_or_default()),
            )
            .into_any_element()
    }
}

impl Render for MessagePane {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let body = match &self.load_state {
            LoadState::Loading => div()
                .p_4()
                .text_color(colors.text_muted)
                .child("Loading messages…")
                .into_any_element(),
            LoadState::Failed(error) => div()
                .p_4()
                .text_color(colors.danger)
                .child(error.clone())
                .into_any_element(),
            LoadState::Loaded => list(self.list_state.clone(), cx.processor(Self::render_message))
                .size_full()
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .flex_1()
            .h_full()
            .bg(colors.surface_raised)
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(colors.border)
                    .child(self.channel_label.clone()),
            )
            .when(self.is_loading_older, |pane| {
                pane.child(
                    div()
                        .px_4()
                        .pt_1()
                        .text_xs()
                        .text_color(colors.text_muted)
                        .child("Loading older messages…"),
                )
            })
            .child(div().flex_1().overflow_hidden().py_2().child(body))
            .child(
                div()
                    .key_context(COMPOSER_KEY_CONTEXT)
                    .on_action(cx.listener(Self::send_message))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .px_4()
                    .pb_4()
                    .children(
                        self.send_error
                            .clone()
                            .map(|error| div().text_sm().text_color(colors.danger).child(error)),
                    )
                    .child(self.composer_input.clone()),
            )
    }
}
