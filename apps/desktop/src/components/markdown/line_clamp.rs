use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{Bounds, Pixels};

pub const ELLIPSIS: &str = "\u{2026}";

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

pub fn decide_cut(
    content: Bounds<Pixels>,
    pieces: &[Option<Bounds<Pixels>>],
    clip_height: Pixels,
    ellipsis_width: Pixels,
) -> ClampCut {
    if content.size.height <= clip_height + Pixels::from(0.5) {
        return ClampCut::Fits;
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
    fn content_within_the_clamp_is_left_alone() {
        let pieces = vec![word(0, 0), word(1, 0), word(0, 1)];
        assert_eq!(
            decide_cut(content(2), &pieces, px(LINE * 2.0), px(10.0)),
            ClampCut::Fits
        );
    }

    #[test]
    fn the_cut_lands_on_the_last_visible_line() {
        let pieces = vec![word(0, 0), word(1, 0), word(0, 1), word(1, 1), word(0, 2)];
        assert_eq!(
            decide_cut(content(3), &pieces, px(LINE * 2.0), px(10.0)),
            ClampCut::After(3)
        );
    }

    #[test]
    fn words_make_room_for_the_ellipsis() {
        let pieces = vec![word(0, 0), word(1, 0), word(2, 0), word(3, 0), word(0, 1)];
        assert_eq!(
            decide_cut(content(2), &pieces, px(LINE), px(10.0)),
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
            decide_cut(content(2), &pieces, px(LINE), px(10.0)),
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
                        roles: &[],
                        text_color: gpui::black(),
                        level: None,
                        emoji_only: false,
                        font_scale: 1.0,
                        on_open_profile: None,
                        block_effect: None,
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
}
