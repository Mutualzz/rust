use gpui::{
    App, Bounds, Context, Entity, SharedString, Task, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, rgb, size,
};
use gpui_platform::application;
use gpui_tokio::Tokio;
use mutualzz_client::{ClientState, GatewayEvent, run_gateway};

struct Root {
    state: Entity<ClientState>,
    connection_status: SharedString,
    selected_space_id: Option<String>,
    _gateway_task: Task<anyhow::Result<()>>,
    _event_task: Task<anyhow::Result<()>>,
}

impl Root {
    fn new(gateway_url: String, token: String, cx: &mut Context<Self>) -> Self {
        let state = cx.new(|_cx| ClientState::default());
        let (event_sender, mut event_receiver) = tokio::sync::mpsc::unbounded_channel();

        let gateway_task = Tokio::spawn_result(cx, run_gateway(gateway_url, token, event_sender));

        let event_state = state.clone();
        let event_task = cx.spawn(async move |root, cx| {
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
                    root.update(cx, |root, cx| {
                        root.connection_status = "Connected".into();
                        cx.notify();
                    })?;
                }
            }
            root.update(cx, |root, cx| {
                root.connection_status = "Disconnected".into();
                cx.notify();
            })?;
            Ok(())
        });

        Self {
            state,
            connection_status: "Connecting…".into(),
            selected_space_id: None,
            _gateway_task: gateway_task,
            _event_task: event_task,
        }
    }
}

impl Render for Root {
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
                    .on_click(cx.listener(move |root, _event, _window, cx| {
                        root.selected_space_id = Some(space_id.clone());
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
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .p_2()
            .gap_1()
            .children(channels.into_iter().map(|channel| {
                div().px_2().py_1().text_color(rgb(0xb5bac1)).child(format!(
                    "# {}",
                    channel.name.as_deref().unwrap_or("unnamed")
                ))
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
                    .child(channel_list),
            )
    }
}

fn main() {
    let token = std::env::var("MUTUALZZ_TOKEN").expect("set MUTUALZZ_TOKEN");
    let gateway_url =
        std::env::var("MUTUALZZ_GATEWAY_URL").unwrap_or_else(|_| "ws://localhost:4000".to_owned());

    application().run(move |cx: &mut App| {
        gpui_tokio::init(cx);

        let bounds = Bounds::centered(None, size(px(1100.0), px(700.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_window, cx| cx.new(|cx| Root::new(gateway_url, token, cx)),
        )
        .unwrap();
        cx.activate(true);
    });
}
