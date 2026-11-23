use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};
use gpui_phosphor::IconName;
use mutualzz_client::RestClient;
use mutualzz_client::query::{QueryKey, QueryOptions};
use mutualzz_client::staff::{DATE_TIME_FORMAT, StaffNote, format_staff_date, next_page_before};
use mutualzz_i18n::t;
use mutualzz_ui::{
    ActiveTheme, Button, ButtonProps, InputState, InputStateEvent, StyledTypography, Textarea,
    TextareaProps,
};
use mutualzz_ui_core::{Color, TypographyLevel, Variant, theme_spacing};

use crate::components::staff::{load_more_button, muted_text, spawn_staff_request, staff_card};
use crate::components::toast;
use crate::stores::query_client;

const CONTENT_MAX_WIDTH: f32 = 560.0;
const TEXTAREA_ROWS: usize = 3;

type NotePages = Vec<Vec<StaffNote>>;

fn notes_key(user_id: &str) -> QueryKey {
    QueryKey::new(["staff-notes".to_owned(), user_id.to_owned()])
}

pub struct StaffUserNotesSection {
    rest: RestClient,
    user_id: String,
    content: Entity<InputState>,
    adding: bool,
    fetching_next: bool,
    _subscription: Subscription,
}

impl StaffUserNotesSection {
    pub fn new(rest: RestClient, user_id: String, cx: &mut Context<Self>) -> Self {
        let content = cx.new(|cx| {
            InputState::new(cx)
                .with_multiline(TEXTAREA_ROWS, None)
                .with_placeholder(t("staff:user.notes.placeholder"))
        });
        let subscription = cx.subscribe(
            &content,
            |_section, _input, _event: &InputStateEvent, cx| cx.notify(),
        );
        let fetch_rest = rest.clone();
        let fetch_user_id = user_id.clone();
        query_client::ensure_finished(
            &notes_key(&user_id),
            QueryOptions::default(),
            move || {
                let rest = fetch_rest.clone();
                let user_id = fetch_user_id.clone();
                async move { rest.staff_notes(&user_id, None).await }
            },
            |page, _cx| vec![page],
            cx,
        );
        Self {
            rest,
            user_id,
            content,
            adding: false,
            fetching_next: false,
            _subscription: subscription,
        }
    }

    fn add_note(&mut self, cx: &mut Context<Self>) {
        let content = self.content.read(cx).text().trim().to_owned();
        self.adding = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user_id.clone();
        spawn_staff_request(
            async move { rest.staff_add_note(&user_id, &content).await },
            |section: &mut Self, result, cx| {
                section.adding = false;
                match result {
                    Ok(_note) => {
                        section
                            .content
                            .update(cx, |input, cx| input.clear_content(cx));
                        query_client::invalidate(&["staff-notes", &section.user_id], cx);
                    }
                    Err(error) => toast::show_error(mutualzz_client::rest_message(&error), cx),
                }
            },
            cx,
        );
    }

    fn fetch_next_page(&mut self, before: String, cx: &mut Context<Self>) {
        if self.fetching_next {
            return;
        }
        self.fetching_next = true;
        cx.notify();
        let rest = self.rest.clone();
        let user_id = self.user_id.clone();
        spawn_staff_request(
            async move { rest.staff_notes(&user_id, Some(&before)).await },
            |section: &mut Self, result, cx| {
                section.fetching_next = false;
                if let Ok(page) = result {
                    query_client::update_data::<NotePages>(
                        &notes_key(&section.user_id),
                        |pages| pages.push(page),
                        cx,
                    );
                }
            },
            cx,
        );
    }
}

impl Render for StaffUserNotesSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let key = notes_key(&self.user_id);
        let pages = query_client::data::<NotePages>(&key, cx)
            .cloned()
            .unwrap_or_default();
        let is_fetching = query_client::state(&key, cx).is_fetching;
        let next_before = pages
            .last()
            .and_then(|page| next_page_before(page, |note| &note.id));
        let notes: Vec<StaffNote> = pages.into_iter().flatten().collect();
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
                        "staff-user-note",
                        &self.content,
                        TextareaProps::default(),
                    ))
                    .child(
                        div().flex().child(
                            Button::new(
                                "staff-user-add-note",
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
                            .on_click(
                                cx.listener(|section, _event, _window, cx| section.add_note(cx)),
                            ),
                        ),
                    ),
            )
            .when(!is_fetching && notes.is_empty(), |column| {
                column.child(muted_text(t("staff:user.notes.empty"), cx))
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
                    "staff-user-notes-load-more",
                    self.fetching_next,
                    cx.listener(move |section, _event, _window, cx| {
                        section.fetch_next_page(before.clone(), cx)
                    }),
                ))
            })
    }
}
