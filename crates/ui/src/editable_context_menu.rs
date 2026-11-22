use std::rc::Rc;

use gpui::{App, Global, Pixels, Point, WeakEntity, Window};

use crate::input_base::InputState;

#[derive(Clone)]
pub struct EditableContextMenuRequest {
    pub misspelled: Option<(std::ops::Range<usize>, String)>,
    pub position: Point<Pixels>,
    pub selection_text: String,
    pub can_cut: bool,
    pub can_copy: bool,
    pub can_paste: bool,
    pub input: WeakEntity<InputState>,
}

type Handler = Rc<dyn Fn(EditableContextMenuRequest, &mut Window, &mut App)>;

struct EditableContextMenuHandler(Handler);

impl Global for EditableContextMenuHandler {}

pub fn set_editable_context_menu_handler(
    cx: &mut App,
    handler: impl Fn(EditableContextMenuRequest, &mut Window, &mut App) + 'static,
) {
    cx.set_global(EditableContextMenuHandler(Rc::new(handler)));
}

pub(crate) fn request_editable_context_menu(
    request: EditableContextMenuRequest,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(handler) = cx
        .try_global::<EditableContextMenuHandler>()
        .map(|handler| handler.0.clone())
    else {
        return;
    };
    handler(request, window, cx);
}
