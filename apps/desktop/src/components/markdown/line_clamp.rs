use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{Bounds, Pixels};

pub const ELLIPSIS: &str = "\u{2026}";
const ROUNDING_TOLERANCE: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClampCut {
    #[default]
    Unmeasured,
    Fits,
    After(usize),
}

#[derive(Default)]
pub struct ClampMeasure {
    pub pieces: Vec<Option<Bounds<Pixels>>>,
}

impl ClampMeasure {
    pub fn record(&mut self, index: usize, bounds: Bounds<Pixels>) {
        if self.pieces.len() <= index {
            self.pieces.resize(index + 1, None);
        }
        self.pieces[index] = Some(bounds);
    }
}

#[derive(Default)]
pub struct ClampState {
    pub cut: ClampCut,
    pub measure: Rc<RefCell<ClampMeasure>>,
}

pub struct ClampRun {
    pub cut: ClampCut,
    pub measure: Rc<RefCell<ClampMeasure>>,
    next_piece: Cell<usize>,
}

impl ClampRun {
    pub fn new(state: &ClampState) -> Self {
        state.measure.borrow_mut().pieces.clear();
        Self {
            cut: state.cut,
            measure: state.measure.clone(),
            next_piece: Cell::new(0),
        }
    }

    pub fn allocate(&self) -> usize {
        let index = self.next_piece.get();
        self.next_piece.set(index + 1);
        index
    }

    pub fn is_cut(&self, index: usize) -> bool {
        self.cut == ClampCut::After(index)
    }

    pub fn is_hidden(&self, index: usize) -> bool {
        matches!(self.cut, ClampCut::After(last) if index > last)
    }
}

fn same_row(first: &Bounds<Pixels>, second: &Bounds<Pixels>) -> bool {
    let tolerance = first.size.height.min(second.size.height) / 2.0;
    (first.center().y - second.center().y).abs() < tolerance
}

fn single_row_cut(
    content: Bounds<Pixels>,
    pieces: &[Option<Bounds<Pixels>>],
    clip_height: Pixels,
    ellipsis_width: Pixels,
) -> ClampCut {
    let next_row_top = content.top() + clip_height - Pixels::from(ROUNDING_TOLERANCE);
    let on_first_row = |bounds: &Bounds<Pixels>| bounds.top() < next_row_top;
    let overflows = pieces.iter().flatten().any(|bounds| {
        !on_first_row(bounds) || bounds.right() > content.right() + Pixels::from(ROUNDING_TOLERANCE)
    });
    if !overflows {
        return ClampCut::Fits;
    }
    let mut last = None;
    for (index, bounds) in pieces.iter().enumerate() {
        let Some(bounds) = bounds else {
            continue;
        };
        if !on_first_row(bounds) {
            break;
        }
        if last.is_none() || bounds.right() + ellipsis_width <= content.right() {
            last = Some(index);
        } else {
            break;
        }
    }
    last.map_or(ClampCut::Fits, ClampCut::After)
}

pub fn decide_cut(
    content: Bounds<Pixels>,
    pieces: &[Option<Bounds<Pixels>>],
    clip_height: Pixels,
    ellipsis_width: Pixels,
    lines: usize,
) -> ClampCut {
    if lines == 1 || content.size.height <= clip_height + Pixels::from(0.5) {
        return single_row_cut(content, pieces, clip_height, ellipsis_width);
    }
    let clip_bottom = content.top() + clip_height;
    let Some(mut last) = pieces
        .iter()
        .enumerate()
        .filter_map(|(index, bounds)| {
            bounds
                .filter(|bounds| bounds.center().y <= clip_bottom)
                .map(|_| index)
        })
        .max()
    else {
        return ClampCut::Fits;
    };
    while let Some(bounds) = pieces[last]
        && bounds.right() + ellipsis_width > content.right()
    {
        let previous = (0..last).rev().find(|index| pieces[*index].is_some());
        match previous {
            Some(previous)
                if pieces[previous].is_some_and(|previous| same_row(&previous, &bounds)) =>
            {
                last = previous
            }
            _ => break,
        }
    }
    ClampCut::After(last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{point, px, size};

    const LINE: f32 = 20.0;

    fn word(column: usize, row: usize) -> Option<Bounds<Pixels>> {
        Some(Bounds::new(
            point(px(column as f32 * 50.0), px(row as f32 * LINE)),
            size(px(50.0), px(LINE)),
        ))
    }

    fn content(rows: usize) -> Bounds<Pixels> {
        Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(200.0), px(rows as f32 * LINE)),
        )
    }

    #[test]
    fn one_row_that_fits_is_left_alone() {
        let pieces = vec![word(0, 0), word(1, 0), word(2, 0)];
        assert_eq!(
            decide_cut(content(1), &pieces, px(LINE), px(10.0), 1),
            ClampCut::Fits
        );
    }

    #[test]
    fn one_row_that_overflows_by_rounding_is_left_alone() {
        let last = Some(Bounds::new(
            point(px(150.0), px(0.0)),
            size(px(51.5), px(LINE)),
        ));
        let pieces = vec![word(0, 0), word(1, 0), word(2, 0), last];
        assert_eq!(
            decide_cut(content(1), &pieces, px(LINE), px(10.0), 1),
            ClampCut::Fits
        );
    }

    #[test]
    fn a_single_line_taller_than_its_clip_is_left_alone_when_it_fits() {
        let pieces = vec![word(0, 0), word(1, 0), word(2, 0)];
        let taller = Bounds::new(point(px(0.0), px(0.0)), size(px(200.0), px(LINE + 3.0)));
        assert_eq!(
            decide_cut(taller, &pieces, px(LINE), px(10.0), 1),
            ClampCut::Fits
        );
    }

    #[test]
    fn one_row_that_overflows_is_cut_with_room_for_the_ellipsis() {
        let pieces = vec![word(0, 0), word(1, 0), word(2, 0), word(3, 0), word(4, 0)];
        assert_eq!(
            decide_cut(content(1), &pieces, px(LINE), px(10.0), 1),
            ClampCut::After(2)
        );
    }

    #[test]
    fn content_within_the_clamp_is_left_alone() {
        let pieces = vec![word(0, 0), word(1, 0), word(0, 1)];
        assert_eq!(
            decide_cut(content(2), &pieces, px(LINE * 2.0), px(10.0), 2),
            ClampCut::Fits
        );
    }

    #[test]
    fn the_cut_lands_on_the_last_visible_line() {
        let pieces = vec![word(0, 0), word(1, 0), word(0, 1), word(1, 1), word(0, 2)];
        assert_eq!(
            decide_cut(content(3), &pieces, px(LINE * 2.0), px(10.0), 2),
            ClampCut::After(3)
        );
    }

    #[test]
    fn words_make_room_for_the_ellipsis() {
        let pieces = vec![word(0, 0), word(1, 0), word(2, 0), word(3, 0), word(0, 1)];
        assert_eq!(
            decide_cut(content(2), &pieces, px(LINE), px(10.0), 1),
            ClampCut::After(2)
        );
    }

    #[test]
    fn the_first_word_of_a_line_is_kept_even_without_room() {
        let wide = Some(Bounds::new(
            point(px(0.0), px(0.0)),
            size(px(200.0), px(LINE)),
        ));
        let pieces = vec![wide, word(0, 1)];
        assert_eq!(
            decide_cut(content(2), &pieces, px(LINE), px(10.0), 1),
            ClampCut::After(0)
        );
    }

    #[test]
    fn hidden_pieces_follow_the_cut() {
        let state = ClampState {
            cut: ClampCut::After(2),
            ..ClampState::default()
        };
        let run = ClampRun::new(&state);
        assert!(run.is_cut(run.allocate() + 2));
        assert!(!run.is_hidden(2));
        assert!(run.is_hidden(3));
    }
}

#[cfg(test)]
mod render_tests {
    use std::cell::Cell;
    use std::collections::HashMap;

    use gpui::{Context, TestAppContext, Window, div, prelude::*, px};
    use mutualzz_client::RestClient;
    use mutualzz_client::markdown::parse_markdown;
    use mutualzz_ui_core::TypographyLevel;

    use super::*;
    use crate::components::markdown::markdown_renderer::{MarkdownContext, markdown_renderer};

    const WIDTH: f32 = 160.0;
    const LONG_TEXT: &str = "one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen";

    struct Clamped {
        source: &'static str,
        rest: RestClient,
        height: Rc<Cell<Option<Pixels>>>,
    }

    impl Render for Clamped {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let blocks = parse_markdown(self.source);
            let users = HashMap::new();
            let height = self.height.clone();
            div()
                .w(px(WIDTH))
                .on_children_prepainted(move |bounds, _window, _cx| {
                    height.set(bounds.first().map(|bounds| bounds.size.height));
                })
                .child(markdown_renderer(
                    &blocks,
                    MarkdownContext {
                        key: "clamp-test",
                        rest: &self.rest,
                        users: &users,
                        member_names: None,
                        member_cosmetics: None,
                        roles: &[],
                        text_color: gpui::black(),
                        font_weight: None,
                        level: None,
                        emoji_only: false,
                        font_scale: 1.0,
                        on_open_profile: None,
                        block_effect: None,
                        block_fill: None,
                        line_clamp: Some(2),
                        line_height: None,
                    },
                    window,
                    cx,
                ))
        }
    }

    fn clamped_height(cx: &mut TestAppContext, source: &'static str) -> Pixels {
        cx.update(mutualzz_ui::init);
        let height = Rc::new(Cell::new(None));
        let view_height = height.clone();
        let rest = RestClient::new(
            "http://localhost".to_owned(),
            "http://localhost".to_owned(),
            "",
        )
        .expect("rest client");
        let (_view, cx) = cx.add_window_view(|_window, _cx| Clamped {
            source,
            rest,
            height: view_height,
        });
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        height.get().expect("markdown was laid out")
    }

    #[gpui::test]
    fn long_markdown_is_clipped_to_its_clamp(cx: &mut TestAppContext) {
        let line_height =
            TypographyLevel::BodyMd.style().font_size * TypographyLevel::BodyMd.style().line_height;
        let clamped = f32::from(clamped_height(cx, LONG_TEXT));
        assert!(
            (clamped - line_height * 2.0).abs() <= 0.5,
            "clipped to {clamped}px"
        );
    }

    #[gpui::test]
    fn short_markdown_keeps_its_own_height(cx: &mut TestAppContext) {
        let line_height =
            TypographyLevel::BodyMd.style().font_size * TypographyLevel::BodyMd.style().line_height;
        let short = clamped_height(cx, "one two");
        assert!(short < px(line_height * 2.0));
    }

    struct ChannelRow {
        source: &'static str,
        width: f32,
        ellipsis: bool,
        rest: RestClient,
        cut: Rc<Cell<Option<ClampCut>>>,
    }

    impl Render for ChannelRow {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let blocks = mutualzz_client::markdown::parse_markdown_with_role(
                self.source,
                mutualzz_client::markdown::MarkdownRole::Label,
            );
            let users = HashMap::new();
            let rendered = markdown_renderer(
                &blocks,
                MarkdownContext {
                    key: "channel-row-test",
                    rest: &self.rest,
                    users: &users,
                    member_names: None,
                    member_cosmetics: None,
                    roles: &[],
                    text_color: gpui::black(),
                    font_weight: None,
                    level: Some(TypographyLevel::LabelSm),
                    emoji_only: false,
                    font_scale: 1.0,
                    on_open_profile: None,
                    block_effect: None,
                    block_fill: None,
                    line_clamp: Some(1),
                    line_height: None,
                },
                window,
                cx,
            );
            let state = window.use_keyed_state(
                gpui::SharedString::from("md-clamp-channel-row-test"),
                cx,
                |_window, _cx| ClampState::default(),
            );
            self.cut.set(Some(state.read(cx).cut));
            div().w(px(self.width)).child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.0))
                    .child(div().flex_none().size(px(20.0)))
                    .child(
                        div()
                            .min_w_0()
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .when(self.ellipsis, |label| label.text_ellipsis())
                            .child(rendered),
                    ),
            )
        }
    }

    fn channel_row_cut(
        cx: &mut TestAppContext,
        source: &'static str,
        width: f32,
        ellipsis: bool,
    ) -> ClampCut {
        cx.update(mutualzz_ui::init);
        let cut = Rc::new(Cell::new(None));
        let view_cut = cut.clone();
        let rest = RestClient::new(
            "http://localhost".to_owned(),
            "http://localhost".to_owned(),
            "",
        )
        .expect("rest client");
        let (_view, cx) = cx.add_window_view(|_window, _cx| ChannelRow {
            source,
            width,
            ellipsis,
            rest,
            cut: view_cut,
        });
        for _ in 0..6 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        cut.get().expect("row was rendered")
    }

    #[gpui::test]
    fn short_channel_name_is_not_cut(cx: &mut TestAppContext) {
        for ellipsis in [false, true] {
            assert_eq!(
                channel_row_cut(cx, "📰 Welcome to the server", 240.0, ellipsis),
                ClampCut::Fits,
                "ellipsis {ellipsis}"
            );
        }
    }

    #[gpui::test]
    fn long_channel_name_keeps_the_words_that_fit(cx: &mut TestAppContext) {
        for ellipsis in [false, true] {
            let cut = channel_row_cut(cx, LONG_TEXT, 240.0, ellipsis);
            assert!(
                matches!(cut, ClampCut::After(last) if last >= 3),
                "ellipsis {ellipsis}: {cut:?}"
            );
        }
    }
}
