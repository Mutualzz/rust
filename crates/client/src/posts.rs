use mutualzz_protocol::{Attachment, Expression, Hashtag, MessageEmbed, Post as ApiPost, User};

pub const FEED_PAGE_LIMIT: usize = 25;
pub const MAX_POST_FILES: usize = 10;
pub const MAX_POST_FILE_SIZE: u64 = 100 * 1024 * 1024;
pub const MAX_POST_STICKERS: usize = 3;
const ACCEPTED_POST_MIME_TYPES: [&str; 7] = [
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "image/jxl",
    "video/mp4",
    "video/webm",
];

pub fn post_file_mime(path: &std::path::Path) -> Option<String> {
    mime_guess::from_path(path)
        .first()
        .map(|mime| mime.essence_str().to_owned())
}

pub fn is_accepted_post_file(mime: Option<&str>, size: u64) -> bool {
    mime.is_none_or(|mime| ACCEPTED_POST_MIME_TYPES.contains(&mime)) && size <= MAX_POST_FILE_SIZE
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    if bytes < 1024 * 1024 {
        return format!("{:.1} KB", bytes as f64 / 1024.0);
    }
    if bytes < 1024 * 1024 * 1024 {
        return format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0));
    }
    format!("{:.2} GB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FeedVariant {
    ForYou,
    Friends,
    Saved,
}

impl FeedVariant {
    pub fn key(self) -> &'static str {
        match self {
            Self::ForYou => "for-you",
            Self::Friends => "friends",
            Self::Saved => "saved",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedCursor {
    Page(u32),
    Before(String),
}

pub fn first_cursor(variant: FeedVariant) -> Option<FeedCursor> {
    match variant {
        FeedVariant::ForYou => Some(FeedCursor::Page(1)),
        FeedVariant::Friends | FeedVariant::Saved => None,
    }
}

pub fn next_cursor(
    variant: FeedVariant,
    current: Option<&FeedCursor>,
    page_ids: &[String],
) -> Option<FeedCursor> {
    if page_ids.is_empty() || page_ids.len() < FEED_PAGE_LIMIT {
        return None;
    }
    match variant {
        FeedVariant::ForYou => {
            let page = match current {
                Some(FeedCursor::Page(page)) => *page,
                _ => 1,
            };
            Some(FeedCursor::Page(page + 1))
        }
        FeedVariant::Friends | FeedVariant::Saved => {
            page_ids.last().cloned().map(FeedCursor::Before)
        }
    }
}

#[derive(Debug, Clone)]
pub struct Post {
    pub id: String,
    pub author_id: String,
    pub author: Option<User>,
    pub content: Option<String>,
    pub attachments: Vec<Attachment>,
    pub hashtags: Vec<Hashtag>,
    pub embeds: Vec<MessageEmbed>,
    pub expressions: Vec<Expression>,
    pub like_count: u32,
    pub save_count: u32,
    pub share_count: u32,
    pub comment_count: u32,
    pub liked: bool,
    pub saved: bool,
    pub shared: bool,
    pub created_at: String,
    pub updated_at: Option<String>,
    pub scheduled_for: Option<String>,
    pub nsfw: bool,
    pub nsfw_detected: bool,
}

impl Post {
    pub fn from_api(data: ApiPost) -> Self {
        Self {
            id: data.id,
            author_id: data.author_id,
            author: data.author,
            content: data.content,
            attachments: data.attachments.unwrap_or_default(),
            hashtags: data.hashtags.unwrap_or_default(),
            embeds: data.embeds.unwrap_or_default(),
            expressions: data.expressions.unwrap_or_default(),
            like_count: data.like_count.unwrap_or(0),
            save_count: data.save_count.unwrap_or(0),
            share_count: data.share_count.unwrap_or(0),
            comment_count: data.comment_count.unwrap_or(0),
            liked: data.liked.unwrap_or(false),
            saved: data.saved.unwrap_or(false),
            shared: data.shared.unwrap_or(false),
            created_at: data.created_at,
            updated_at: data.updated_at,
            scheduled_for: data.scheduled_for,
            nsfw: data.nsfw.unwrap_or(false),
            nsfw_detected: data.nsfw_detected.unwrap_or(false),
        }
    }

    pub fn update(&mut self, data: ApiPost) {
        self.content = data.content;
        if let Some(attachments) = data.attachments {
            self.attachments = attachments;
        }
        if let Some(hashtags) = data.hashtags {
            self.hashtags = hashtags;
        }
        if let Some(embeds) = data.embeds {
            self.embeds = embeds;
        }
        if let Some(expressions) = data.expressions {
            self.expressions = expressions;
        }
        if let Some(count) = data.like_count {
            self.like_count = count;
        }
        if let Some(count) = data.save_count {
            self.save_count = count;
        }
        if let Some(count) = data.share_count {
            self.share_count = count;
        }
        if let Some(count) = data.comment_count {
            self.comment_count = count;
        }
        if let Some(liked) = data.liked {
            self.liked = liked;
        }
        if let Some(saved) = data.saved {
            self.saved = saved;
        }
        if let Some(shared) = data.shared {
            self.shared = shared;
        }
        if data.author.is_some() {
            self.author = data.author;
        }
        self.updated_at = data.updated_at;
        self.scheduled_for = data.scheduled_for;
        if let Some(nsfw) = data.nsfw {
            self.nsfw = nsfw;
        }
        if let Some(nsfw_detected) = data.nsfw_detected {
            self.nsfw_detected = nsfw_detected;
        }
    }

    pub fn bump_like_count(&mut self, increase: bool) {
        self.like_count = bump(self.like_count, increase);
    }

    pub fn bump_share_count(&mut self, increase: bool) {
        self.share_count = bump(self.share_count, increase);
    }

    pub fn bump_comment_count(&mut self, increase: bool) {
        self.comment_count = bump(self.comment_count, increase);
    }

    pub fn toggle_like(&mut self) -> bool {
        let was_liked = self.liked;
        self.liked = !was_liked;
        self.like_count = bump(self.like_count, !was_liked);
        was_liked
    }

    pub fn toggle_save(&mut self) -> bool {
        let was_saved = self.saved;
        self.saved = !was_saved;
        self.save_count = bump(self.save_count, !was_saved);
        was_saved
    }

    pub fn toggle_share(&mut self) -> bool {
        let was_shared = self.shared;
        self.shared = !was_shared;
        self.share_count = bump(self.share_count, !was_shared);
        was_shared
    }
}

fn bump(count: u32, increase: bool) -> u32 {
    if increase {
        count + 1
    } else {
        count.saturating_sub(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(count: usize) -> Vec<String> {
        (0..count).map(|index| index.to_string()).collect()
    }

    #[test]
    fn feeds_page_like_the_electron_infinite_query() {
        assert_eq!(first_cursor(FeedVariant::ForYou), Some(FeedCursor::Page(1)));
        assert_eq!(first_cursor(FeedVariant::Friends), None);
        assert_eq!(
            next_cursor(FeedVariant::ForYou, Some(&FeedCursor::Page(1)), &ids(25)),
            Some(FeedCursor::Page(2))
        );
        assert_eq!(next_cursor(FeedVariant::ForYou, None, &ids(10)), None);
        assert_eq!(
            next_cursor(FeedVariant::Saved, None, &ids(25)),
            Some(FeedCursor::Before("24".to_owned()))
        );
    }

    #[test]
    fn composer_files_follow_the_electron_filter() {
        assert!(is_accepted_post_file(Some("image/png"), 10));
        assert!(is_accepted_post_file(None, 10));
        assert!(!is_accepted_post_file(Some("application/pdf"), 10));
        assert!(!is_accepted_post_file(
            Some("video/mp4"),
            MAX_POST_FILE_SIZE + 1
        ));
        assert_eq!(
            post_file_mime(std::path::Path::new("clip.webm")).as_deref(),
            Some("video/webm")
        );
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn toggles_flip_flags_and_counts() {
        let api: ApiPost = serde_json::from_value(serde_json::json!({
            "id": "1", "authorId": "2", "createdAt": "2026-11-19T10:00:00.000Z", "likeCount": 0
        }))
        .unwrap();
        let mut post = Post::from_api(api);
        assert!(!post.toggle_like());
        assert_eq!((post.liked, post.like_count), (true, 1));
        assert!(post.toggle_like());
        assert_eq!((post.liked, post.like_count), (false, 0));
    }
}
