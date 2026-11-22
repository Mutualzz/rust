use std::ops::Range;
use std::rc::Rc;

use gpui::{AnyElement, App, ObjectFit, Pixels, Window, div, img, prelude::*};
use mutualzz_client::RestClient;
use mutualzz_client::markdown::{ComposerAtomKind, composer_atoms};
use mutualzz_protocol::{Role, User};
use mutualzz_ui::InputAtoms;

use crate::components::markdown::mention::{default_mention, role_mention, user_mention};
use crate::stores::expression_store::{self, ExpressionLookup};

const EMOJI_SIZE_EM: f32 = 1.2;

pub type UserLookup = Rc<dyn Fn(&str, &App) -> Option<User>>;
pub type RoleLookup = Rc<dyn Fn(&str, &App) -> Option<Role>>;

pub struct MarkdownInputElements {
    rest: RestClient,
    lookup_user: UserLookup,
    lookup_role: RoleLookup,
}

impl MarkdownInputElements {
    pub fn new(rest: RestClient, lookup_user: UserLookup, lookup_role: RoleLookup) -> Self {
        Self {
            rest,
            lookup_user,
            lookup_role,
        }
    }
}

fn emoji_box(url: Option<String>, size: Pixels) -> AnyElement {
    div()
        .flex()
        .flex_none()
        .size(size)
        .children(url.map(|url| img(url).size_full().object_fit(ObjectFit::Contain)))
        .into_any_element()
}

impl InputAtoms for MarkdownInputElements {
    fn ranges(&self, text: &str) -> Vec<Range<usize>> {
        composer_atoms(text)
            .into_iter()
            .map(|atom| atom.range)
            .collect()
    }

    fn render(&self, source: &str, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let atom = composer_atoms(source).into_iter().next()?;
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let emoji_size = font_size * EMOJI_SIZE_EM;
        match atom.kind {
            ComposerAtomKind::Emoji { url, .. } => Some(emoji_box(Some(url), emoji_size)),
            ComposerAtomKind::CustomEmoji { id, .. } => {
                match expression_store::lookup(&id, &self.rest, cx) {
                    ExpressionLookup::Found(expression) => Some(emoji_box(
                        Some(self.rest.expression_url(&expression)),
                        emoji_size,
                    )),
                    ExpressionLookup::Pending => Some(emoji_box(None, emoji_size)),
                    ExpressionLookup::Missing => None,
                }
            }
            ComposerAtomKind::UserMention(user_id) => {
                let user = (self.lookup_user)(&user_id, cx)?;
                Some(user_mention(
                    gpui::SharedString::from(format!("composer-mention-{user_id}")),
                    &user,
                    user.display_name(),
                    &self.rest,
                    window,
                    cx,
                ))
            }
            ComposerAtomKind::Everyone => Some(default_mention("everyone", cx)),
            ComposerAtomKind::Here => Some(default_mention("here", cx)),
            ComposerAtomKind::RoleMention(role_id) => {
                let role = (self.lookup_role)(&role_id, cx)?;
                Some(role_mention(&role, cx))
            }
        }
    }
}
