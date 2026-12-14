use mutualzz_i18n::t;
use std::rc::Rc;

use gpui::{App, ClipboardItem, Window};
use mutualzz_client::RestClient;
use mutualzz_client::posts::Post;

use crate::components::modals::delete_confirm::{DeleteRequest, confirm_delete};
use crate::components::post::post_card::PostAction;
use crate::stores::post_store;

#[derive(Clone)]
pub struct PostActions {
    pub post_id: String,
    pub content: Option<String>,
    pub can_delete: bool,
    pub can_report: bool,
    pub can_toggle_nsfw: bool,
    pub is_nsfw: bool,
    pub rest: RestClient,
    pub report: PostAction,
}

impl PostActions {
    pub fn new(
        post: &Post,
        account_id: Option<&str>,
        nsfw_enabled: bool,
        rest: &RestClient,
        report: PostAction,
    ) -> Self {
        let is_own_post = account_id == Some(post.author_id.as_str());
        Self {
            post_id: post.id.clone(),
            content: post.content.clone().filter(|content| !content.is_empty()),
            can_delete: is_own_post,
            can_report: !is_own_post,
            can_toggle_nsfw: is_own_post && !post.nsfw_detected && (post.nsfw || nsfw_enabled),
            is_nsfw: post.nsfw,
            rest: rest.clone(),
            report,
        }
    }

    pub fn can_copy_content(&self) -> bool {
        self.content.is_some()
    }

    pub fn copy_link(&self, cx: &mut App) {
        let url = mutualzz_client::app_url::build_post_url(&self.post_id);
        crate::components::copy_link::copy_link(&url, cx);
    }

    pub fn copy_content(&self, cx: &mut App) {
        if let Some(content) = &self.content {
            cx.write_to_clipboard(ClipboardItem::new_string(content.clone()));
        }
    }

    pub fn confirm_delete(&self, window: &mut Window, cx: &mut App) {
        let post_id = self.post_id.clone();
        let rest = self.rest.clone();
        confirm_delete(
            DeleteRequest {
                modal_id: format!("delete-post-{}", self.post_id),
                title: t("chat:feed.actions.deletePost").into(),
                description: t("chat:feed.deletePostConfirm").into(),
                on_confirm: Rc::new(move |_window, cx| post_store::delete(&post_id, &rest, cx)),
            },
            window,
            cx,
        );
    }

    pub fn toggle_nsfw(&self, cx: &mut App) {
        post_store::set_nsfw(&self.post_id, !self.is_nsfw, &self.rest, cx);
    }

    pub fn report(&self, window: &mut Window, cx: &mut App) {
        (self.report)(self.post_id.clone(), window, cx);
    }
}
