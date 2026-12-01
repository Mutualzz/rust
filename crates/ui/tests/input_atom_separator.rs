use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Entity, Pixels, TestAppContext, VisualTestContext, Window, div, point,
    prelude::*, px, size,
};
use mutualzz_ui::{InputAtoms, InputState};

const LINK: &str = "https://link/1";
const FIELD_WIDTH: f32 = 160.0;
const WIDE_ATOM_WIDTH: f32 = 400.0;

#[derive(Default)]
struct LinkAtoms {
    last_render_width: Rc<Cell<Pixels>>,
}

impl InputAtoms for LinkAtoms {
    fn ranges(&self, text: &str) -> Vec<Range<usize>> {
        text.match_indices(LINK)
            .map(|(start, link)| start..start + link.len())
            .collect()
    }

    fn render(&self, _source: &str, _window: &mut Window, _cx: &mut App) -> Option<AnyElement> {
        let last_render_width = self.last_render_width.clone();
        Some(
            div()
                .flex()
                .overflow_hidden()
                .child(
                    div()
                        .min_w_0()
                        .w(px(WIDE_ATOM_WIDTH))
                        .h(px(16.0))
                        .on_children_prepainted(move |bounds, _window, _cx| {
                            if let Some(bounds) = bounds.first() {
                                last_render_width.set(bounds.size.width);
                            }
                        })
                        .child(div().w_full().h(px(16.0))),
                )
                .into_any_element(),
        )
    }

    fn needs_separator(&self, _source: &str, following: &str) -> bool {
        following
            .chars()
            .next()
            .is_some_and(|character| !character.is_whitespace())
    }
}

fn input_with(
    content: &'static str,
    atoms: LinkAtoms,
    cx: &mut TestAppContext,
) -> Entity<InputState> {
    cx.update(mutualzz_ui::init);
    let input = cx.new(|cx| {
        InputState::new(cx)
            .with_multiline(1, None)
            .with_atoms(Rc::new(atoms))
    });
    let window = cx.add_empty_window();
    window.update(|window, cx| {
        input.update(cx, |input, cx| input.set_content(content, window, cx));
    });
    input
}

fn edit(
    input: &Entity<InputState>,
    range: Range<usize>,
    text: &str,
    cx: &mut VisualTestContext,
) -> (String, usize) {
    cx.update(|window, cx| {
        input.update(cx, |input, cx| {
            input.replace_range(range, text, window, cx);
            (input.text().to_owned(), input.selected_range().end)
        })
    })
}

#[gpui::test]
fn text_typed_after_a_link_gets_a_space(cx: &mut TestAppContext) {
    let input = input_with(LINK, LinkAtoms::default(), cx);
    let window = cx.add_empty_window();
    let end = LINK.len();
    let (text, caret) = edit(&input, end..end, "a", window);
    assert_eq!(text, format!("{LINK} a"));
    assert_eq!(caret, text.len());
}

#[gpui::test]
fn erasing_the_space_after_a_link_keeps_it(cx: &mut TestAppContext) {
    let input = input_with("https://link/1 next", LinkAtoms::default(), cx);
    let window = cx.add_empty_window();
    let end = LINK.len();
    let (text, caret) = edit(&input, end..end + 1, "", window);
    assert_eq!(text, format!("{LINK} next"));
    assert_eq!(caret, end);
    let (text, _caret) = edit(&input, end..end + 5, "", window);
    assert_eq!(text, LINK);
}

#[gpui::test]
fn atoms_wider_than_the_field_shrink_to_it(cx: &mut TestAppContext) {
    let atoms = LinkAtoms::default();
    let last_render_width = atoms.last_render_width.clone();
    let input = input_with(LINK, atoms, cx);
    let window = cx.add_empty_window();
    for _ in 0..2 {
        let input = input.clone();
        window.draw(
            point(px(0.), px(0.)),
            size(px(800.), px(800.)),
            move |_, _| {
                div()
                    .flex()
                    .w(px(FIELD_WIDTH))
                    .child(input)
                    .into_any_element()
            },
        );
    }
    assert!(last_render_width.get() > px(0.0));
    assert!(last_render_width.get() <= px(FIELD_WIDTH));
}
