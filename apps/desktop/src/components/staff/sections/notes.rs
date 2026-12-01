use std::rc::Rc;

use gpui::{
    App, Context, Entity, IntoElement, Render, Subscription, Task, Window, div, prelude::*, px,
};
use gpui_phosphor::IconName;
use gpui_tokio::Tokio;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{DATE_TIME_FORMAT, StaffNote, StaffNotesPage, format_staff_date};
use mutualzz_i18n::t;
use mutualzz_protocol::Opcode;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, StyledTypography, Textarea,
    TextareaProps,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::staff::staff_requests::{request_staff, staff_before_fields};
use crate::components::staff::{load_more_button, muted_text, staff_card};
use crate::components::toast;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 560.0;
const NOTE_MAX_LENGTH: usize = 2000;
const TEXTAREA_ROWS: usize = 3;
const ADD_ERROR_KEY: &str = "staff:user.notes.errorAdd";
const LOAD_ERROR_KEY: &str = "staff:user.notes.empty";

type LoadNotes = Rc<dyn Fn(Option<String>, &mut App) -> Task<anyhow::Result<StaffNotesPage>>>;
type AddNote = Rc<dyn Fn(String, &mut App) -> Task<anyhow::Result<()>>>;

pub struct StaffNotes {
    key: QueryKey,
    load_page: LoadNotes,
    add_note: AddNote,
    content: Entity<InputState>,
    adding: bool,
    fetching_next: bool,
    _subscription: Subscription,
}

impl StaffNotes {
    pub fn for_user(rest: RestClient, user_id: String, cx: &mut Context<Self>) -> Self {
        let key = QueryKey::new(["staff-notes".to_owned(), user_id.clone()]);
        let load_rest = rest.clone();
        let load_user_id = user_id.clone();
        let load_page: LoadNotes = Rc::new(move |before, cx| {
            let rest = load_rest.clone();
            let user_id = load_user_id.clone();
            Tokio::spawn_result(cx, async move {
                rest.staff_notes(&user_id, before.as_deref())
                    .await
                    .map(StaffNotesPage::from_full_page)
            })
        });
        let add_note: AddNote = Rc::new(move |content, cx| {
            let rest = rest.clone();
            let user_id = user_id.clone();
            Tokio::spawn_result(cx, async move {
                rest.staff_add_note(&user_id, &content)
                    .await
                    .map(|_note| ())
            })
        });
        Self::new(
            key,
            Some(t("staff:user.notes.placeholder")),
            load_page,
            add_note,
            cx,
        )
    }

    pub fn for_space(space_id: String, cx: &mut Context<Self>) -> Self {
        let key = QueryKey::new(["staff-space-notes".to_owned(), space_id.clone()]);
        let load_space_id = space_id.clone();
        let load_page: LoadNotes = Rc::new(move |before, cx| {
            let request = request_staff::<StaffNotesPage>(
                Opcode::StaffSpaceNoteList,
                staff_before_fields(
                    serde_json::json!({ "spaceId": load_space_id }),
                    before.as_deref(),
                ),
                LOAD_ERROR_KEY,
                cx,
            );
            cx.spawn(async move |_cx| request.await.map_err(anyhow::Error::msg))
        });
        let add_note: AddNote = Rc::new(move |content, cx| {
            let request = request_staff::<serde_json::Value>(
                Opcode::StaffSpaceNoteAdd,
                serde_json::json!({ "spaceId": space_id, "content": content }),
                ADD_ERROR_KEY,
                cx,
            );
            cx.spawn(async move |_cx| request.await.map(|_note| ()).map_err(anyhow::Error::msg))
        });
        Self::new(key, None, load_page, add_note, cx)
    }

    fn new(
        key: QueryKey,
        placeholder: Option<String>,
        load_page: LoadNotes,
        add_note: AddNote,
        cx: &mut Context<Self>,
    ) -> Self {
        let content = cx.new(|cx| {
            let input = InputState::new(cx)
                .with_multiline(TEXTAREA_ROWS, None)
                .with_max_length(NOTE_MAX_LENGTH);
            match placeholder {
                Some(placeholder) => input.with_placeholder(placeholder),
                None => input,
            }
        });
        let subscription = cx
            .subscribe(&content, |_notes, _input, _event: &InputStateEvent, cx| {
                cx.notify()
            });
        let fetch_page = load_page.clone();
        query_client::ensure_task(
            &key,
            QueryOptions::default(),
            move |cx| {
                let request = fetch_page(None, cx);
                cx.spawn(async move |_cx| request.await.map(|page| vec![page]))
            },
            cx,
        );
        Self {
            key,
            load_page,
            add_note,
            content,
            adding: false,
            fetching_next: false,
            _subscription: subscription,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let content = self.content.read(cx).text().trim().to_owned();
        self.adding = true;
        cx.notify();
        let request = (self.add_note)(content, cx);
        cx.spawn(async move |notes, cx| {
            let result = request.await;
            let _ = notes.update(cx, |notes, cx| {
                notes.adding = false;
                match result {
                    Ok(()) => {
                        notes
                            .content
                            .update(cx, |input, cx| input.clear_content(cx));
                        query_client::refetch(&notes.key, cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let request = (self.load_page)(Some(before), cx);
        cx.spawn(async move |notes, cx| {
            let result = request.await;
            let _ = notes.update(cx, |notes, cx| {
                notes.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<Vec<StaffNotesPage>>(
                        &notes.key,
                        |pages| pages.push(page),
                        cx,
                    );
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for StaffNotes {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pages = query_client::data::<Vec<StaffNotesPage>>(&self.key, cx)
            .cloned()
            .unwrap_or_default();
        let state = query_client::state(&self.key, cx);
        let next_before = pages.last().and_then(StaffNotesPage::next_before);
        let notes: Vec<StaffNote> = pages.into_iter().flat_map(|page| page.notes).collect();
        let muted = cx.theme().typography.colors.muted;
        let content_empty = self.content.read(cx).text().trim().is_empty();

        let cards: Vec<_> = notes
            .iter()
            .map(|note| {
                staff_card(IconName::NotePencil, cx).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(theme_spacing(0.1))
                        .min_w_0()
                        .child(
                            div()
                                .typography(TypographyLevel::BodySm)
                                .child(note.content.clone()),
                        )
                        .child(
                            div()
                                .typography(TypographyLevel::BodyXs)
                                .text_color(muted)
                                .child(format!(
                                    "{} · {}",
                                    note.author.display_name(),
                                    format_staff_date(&note.created_at, DATE_TIME_FORMAT)
                                )),
                        ),
                )
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(theme_spacing(1.5))
            .max_w(px(CONTENT_MAX_WIDTH))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .child(Textarea::new(
                        "staff-note",
                        &self.content,
                        TextareaProps::default(),
                    ))
                    .child(
                        div().flex().child(
                            Button::new(
                                "staff-add-note",
                                if self.adding {
                                    t("staff:user.notes.adding")
                                } else {
                                    t("staff:user.notes.add")
                                },
                                ButtonProps {
                                    color: Color::Primary.into(),
                                    variant: Variant::Soft,
                                    disabled: self.adding || content_empty,
                                    ..crate::components::button::default_props()
                                },
                            )
                            .on_click(cx.listener(|notes, _event, _window, cx| notes.submit(cx))),
                        ),
                    ),
            )
            .when(!state.is_fetching && notes.is_empty(), |column| {
                column.child(muted_text(
                    state
                        .error
                        .clone()
                        .unwrap_or_else(|| t("staff:user.notes.empty")),
                    cx,
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(theme_spacing(0.75))
                    .children(cards),
            )
            .when_some(next_before, |column, before| {
                column.child(load_more_button(
                    "staff-notes-load-more",
                    self.fetching_next,
                    cx.listener(move |notes, _event, _window, cx| {
                        notes.fetch_next_page(before.clone(), cx)
                    }),
                ))
            })
    }
}
