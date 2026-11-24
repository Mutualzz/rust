use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, Pixels, TestAppContext, Window, div, point, prelude::*, px, relative,
    size,
};
use mutualzz_ui::{
    InlineBox, InputAtoms, InputDecoration, InputLineStyle, InputState, InputTextMetrics,
    InputTextStyle,
};

const FONT_SIZE: f32 = 16.0;
const LINE_HEIGHT: f32 = 1.5;
const LINE_INSET_TOP: f32 = 7.0;
const TALL_LINE_HEIGHT: f32 = 40.0;
const BOX_PADDING: f32 = 10.0;

struct StyledLines {
    boxed: bool,
}

impl InputAtoms for StyledLines {
    fn ranges(&self, _text: &str) -> Vec<Range<usize>> {
        Vec::new()
    }

    fn render(&self, _source: &str, _window: &mut Window, _cx: &mut App) -> Option<AnyElement> {
        None
    }

    fn decorations(&self, _text: &str, _hovered: Option<usize>, _cx: &App) -> Vec<InputDecoration> {
        if !self.boxed {
            return Vec::new();
        }
        vec![(
            0..1,
            InputTextStyle {
                inline_box: Some(InlineBox {
                    padding_x: px(BOX_PADDING),
                    background: None,
                    border: None,
                    radius: px(0.0),
                }),
                ..InputTextStyle::default()
            },
        )]
    }

    fn line_styles(
        &self,
        _text: &str,
        _metrics: InputTextMetrics,
        _cx: &App,
    ) -> Vec<Option<InputLineStyle>> {
        vec![
            Some(InputLineStyle {
                padding_top: px(LINE_INSET_TOP - 1.0),
                border_top: px(1.0),
                ..InputLineStyle::default()
            }),
            Some(InputLineStyle {
                font_size: Some(px(30.0)),
                line_height: Some(px(TALL_LINE_HEIGHT)),
                ..InputLineStyle::default()
            }),
        ]
    }
}

fn layout_input(boxed: bool, content: &'static str, cx: &mut TestAppContext) -> (Pixels, Pixels) {
    let input: Entity<InputState> = cx.new(|cx| {
        InputState::new(cx)
            .with_multiline(1, None)
            .with_atoms(Rc::new(StyledLines { boxed }))
    });
    let window = cx.add_empty_window();
    window.update(|window, cx| {
        input.update(cx, |input, cx| input.set_content(content, window, cx));
    });
    let captured: Rc<Cell<Option<Pixels>>> = Rc::new(Cell::new(None));
    for _ in 0..2 {
        let captured = captured.clone();
        let input = input.clone();
        window.draw(
            point(px(0.), px(0.)),
            size(px(800.), px(800.)),
            move |_, _| {
                div()
                    .flex()
                    .flex_col()
                    .w(px(300.))
                    .text_size(px(FONT_SIZE))
                    .line_height(relative(LINE_HEIGHT))
                    .on_children_prepainted(move |bounds, _, _| {
                        captured.set(bounds.first().map(|bounds| bounds.size.height));
                    })
                    .child(input)
                    .into_any_element()
            },
        );
    }
    let height = captured.get().expect("input was laid out");
    let caret_x =
        window.update(|_window, cx| input.read(cx).caret_bounds().expect("caret").origin.x);
    (height, caret_x)
}

#[gpui::test]
fn line_styles_add_their_insets_and_heights(cx: &mut TestAppContext) {
    cx.update(mutualzz_ui::init);
    let (height, _caret_x) = layout_input(false, "ab\nc", cx);
    let expected = FONT_SIZE * LINE_HEIGHT + LINE_INSET_TOP + TALL_LINE_HEIGHT;
    assert!(
        (f32::from(height) - expected).abs() <= 1.0,
        "height {height:?}, expected about {expected}"
    );
}

#[gpui::test]
fn inline_boxes_push_the_following_text_by_both_paddings(cx: &mut TestAppContext) {
    cx.update(mutualzz_ui::init);
    let (_height, plain_caret) = layout_input(false, "ab", cx);
    let (_height, boxed_caret) = layout_input(true, "ab", cx);
    let shift = f32::from(boxed_caret - plain_caret);
    assert!(
        (shift - BOX_PADDING * 2.0).abs() < 0.5,
        "caret moved {shift}px"
    );
}
