use mutualzz_protocol::{
    EXPRESSION_TYPE_STICKER, Expression, MessageEmbed, PostComment as ApiPostComment, User,
};

pub const REPLY_PREVIEW_COUNT: usize = 2;
pub const COMMENTS_PAGE_SIZE: usize = 50;
pub const MAX_COMMENT_STICKERS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CommentSort {
    #[default]
    Newest,
    Oldest,
}

#[derive(Debug, Clone)]
pub struct PostComment {
    pub id: String,
    pub post_id: String,
    pub author_id: String,
    pub author: Option<User>,
    pub content: String,
    pub embeds: Vec<MessageEmbed>,
    pub expression_ids: Vec<String>,
    pub expressions: Vec<Expression>,
    pub replied_to_id: Option<String>,
    pub edited: bool,
    pub created_at: String,
    pub updated_at: Option<String>,
}

impl PostComment {
    pub fn from_api(data: ApiPostComment) -> Self {
        Self {
            id: data.id,
            post_id: data.post_id,
            author_id: data.author_id,
            author: data.author,
            content: data.content.unwrap_or_default(),
            embeds: data.embeds.unwrap_or_default(),
            expression_ids: data.expression_ids.unwrap_or_default(),
            expressions: data.expressions.unwrap_or_default(),
            replied_to_id: data.replied_to_id,
            edited: data.edited,
            created_at: data.created_at,
            updated_at: data.updated_at,
        }
    }

    pub fn update(&mut self, data: ApiPostComment) {
        self.content = data.content.unwrap_or_default();
        if let Some(embeds) = data.embeds {
            self.embeds = embeds;
        }
        self.expression_ids = data.expression_ids.unwrap_or_default();
        self.expressions = data.expressions.unwrap_or_default();
        self.edited = data.edited;
        self.updated_at = data.updated_at;
    }

    pub fn plain_text(&self) -> &str {
        self.content.trim()
    }

    pub fn stickers(&self) -> impl Iterator<Item = &Expression> {
        self.expressions
            .iter()
            .filter(|expression| expression.expression_type == EXPRESSION_TYPE_STICKER)
    }

    pub fn is_gif_primary(&self) -> bool {
        let has_gif_embed = self.embeds.iter().any(|embed| embed.embed_type == "gifv");
        if !has_gif_embed {
            return false;
        }
        if self.stickers().next().is_some() {
            return false;
        }
        if self.plain_text().is_empty() {
            return true;
        }
        self.embeds.len() == 1 && self.expressions.is_empty()
    }

    fn created_at_millis(&self) -> i64 {
        chrono::DateTime::parse_from_rfc3339(&self.created_at)
            .map(|date| date.timestamp_millis())
            .unwrap_or(0)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PostCommentList {
    comments: Vec<PostComment>,
}

impl PostCommentList {
    pub fn all(&self) -> &[PostComment] {
        &self.comments
    }

    pub fn count(&self) -> usize {
        self.comments.len()
    }

    pub fn get(&self, comment_id: &str) -> Option<&PostComment> {
        self.comments
            .iter()
            .find(|comment| comment.id == comment_id)
    }

    pub fn has(&self, comment_id: &str) -> bool {
        self.get(comment_id).is_some()
    }

    pub fn add(&mut self, data: ApiPostComment) {
        if self.has(&data.id) {
            return;
        }
        self.comments.push(PostComment::from_api(data));
    }

    pub fn add_all(&mut self, data: Vec<ApiPostComment>) {
        for comment in data {
            self.add(comment);
        }
    }

    pub fn update(&mut self, data: ApiPostComment) {
        if let Some(comment) = self
            .comments
            .iter_mut()
            .find(|comment| comment.id == data.id)
        {
            comment.update(data);
        }
    }

    pub fn remove(&mut self, comment_id: &str) {
        self.comments.retain(|comment| comment.id != comment_id);
    }

    pub fn delete(&mut self, comment_id: &str) {
        for comment in &mut self.comments {
            if comment.replied_to_id.as_deref() == Some(comment_id) {
                comment.replied_to_id = None;
            }
        }
        self.remove(comment_id);
    }
}

pub struct CommentThread<'a> {
    pub comment: &'a PostComment,
    pub replies: Vec<&'a PostComment>,
}

fn sort_comments(comments: &mut [&PostComment], sort: CommentSort) {
    comments.sort_by(|left, right| {
        let delta = right.created_at_millis().cmp(&left.created_at_millis());
        match sort {
            CommentSort::Newest => delta,
            CommentSort::Oldest => delta.reverse(),
        }
    });
}

pub fn build_comment_threads(
    comments: &[PostComment],
    sort: CommentSort,
) -> Vec<CommentThread<'_>> {
    let mut top_level: Vec<&PostComment> = comments
        .iter()
        .filter(|comment| comment.replied_to_id.is_none())
        .collect();
    sort_comments(&mut top_level, sort);
    top_level
        .into_iter()
        .map(|comment| {
            let mut replies: Vec<&PostComment> = comments
                .iter()
                .filter(|reply| reply.replied_to_id.as_deref() == Some(comment.id.as_str()))
                .collect();
            sort_comments(&mut replies, sort);
            CommentThread { comment, replies }
        })
        .collect()
}

pub fn oldest_comment_id(comments: &[PostComment]) -> Option<String> {
    comments
        .iter()
        .min_by_key(|comment| comment.id.parse::<u64>().unwrap_or(u64::MAX))
        .map(|comment| comment.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(id: &str, created_at: &str, replied_to_id: Option<&str>) -> ApiPostComment {
        serde_json::from_value(serde_json::json!({
            "id": id,
            "postId": "1",
            "authorId": "2",
            "content": "hello",
            "repliedToId": replied_to_id,
            "edited": false,
            "createdAt": created_at,
        }))
        .unwrap()
    }

    fn list() -> PostCommentList {
        let mut list = PostCommentList::default();
        list.add_all(vec![
            comment("10", "2026-11-19T10:00:00.000Z", None),
            comment("11", "2026-11-19T11:00:00.000Z", None),
            comment("12", "2026-11-19T12:00:00.000Z", Some("10")),
            comment("9", "2026-11-19T13:00:00.000Z", Some("10")),
        ]);
        list
    }

    #[test]
    fn threads_sort_top_level_and_replies_by_date() {
        let list = list();
        let newest = build_comment_threads(list.all(), CommentSort::Newest);
        let ids: Vec<&str> = newest
            .iter()
            .map(|thread| thread.comment.id.as_str())
            .collect();
        assert_eq!(ids, ["11", "10"]);
        let reply_ids: Vec<&str> = newest[1]
            .replies
            .iter()
            .map(|reply| reply.id.as_str())
            .collect();
        assert_eq!(reply_ids, ["9", "12"]);
        let oldest = build_comment_threads(list.all(), CommentSort::Oldest);
        assert_eq!(oldest[0].comment.id, "10");
        let reply_ids: Vec<&str> = oldest[0]
            .replies
            .iter()
            .map(|reply| reply.id.as_str())
            .collect();
        assert_eq!(reply_ids, ["12", "9"]);
    }

    #[test]
    fn oldest_id_compares_snowflakes_numerically() {
        assert_eq!(oldest_comment_id(list().all()), Some("9".to_owned()));
        assert_eq!(oldest_comment_id(&[]), None);
    }

    #[test]
    fn add_keeps_existing_and_delete_detaches_replies() {
        let mut list = list();
        let mut duplicate = comment("10", "2026-11-19T10:00:00.000Z", None);
        duplicate.content = Some("changed".to_owned());
        list.add(duplicate);
        assert_eq!(list.count(), 4);
        assert_eq!(list.get("10").unwrap().content, "hello");
        list.delete("10");
        assert!(!list.has("10"));
        assert_eq!(list.get("12").unwrap().replied_to_id, None);
    }
}
