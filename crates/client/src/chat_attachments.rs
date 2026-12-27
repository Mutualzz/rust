pub const MAX_CHAT_FILES: usize = 10;
pub const MAX_CHAT_FILE_SIZE: u64 = 100 * 1024 * 1024;

const CHAT_ACCEPTED_MIME_TYPES: [&str; 12] = [
    "image/jpeg",
    "image/png",
    "image/gif",
    "image/webp",
    "image/jxl",
    "video/mp4",
    "video/webm",
    "audio/mpeg",
    "audio/ogg",
    "audio/wav",
    "application/pdf",
    "text/plain",
];

pub fn is_accepted_chat_file_type(mime: Option<&str>) -> bool {
    mime.is_none_or(|mime| CHAT_ACCEPTED_MIME_TYPES.contains(&mime))
}

pub fn combine_chat_files<File: Clone>(
    existing: &[File],
    incoming: &[File],
    size_of: impl Fn(&File) -> u64,
) -> Option<Vec<File>> {
    let combined: Vec<File> = existing
        .iter()
        .chain(incoming.iter())
        .take(MAX_CHAT_FILES)
        .cloned()
        .collect();
    if combined
        .iter()
        .any(|file| size_of(file) > MAX_CHAT_FILE_SIZE)
    {
        return None;
    }
    Some(combined)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_composer_file_rules() {
        assert!(is_accepted_chat_file_type(Some("image/png")));
        assert!(is_accepted_chat_file_type(Some("image/jxl")));
        assert!(is_accepted_chat_file_type(None));
        assert!(!is_accepted_chat_file_type(Some("application/zip")));
        let existing = vec![1_u64; 8];
        let combined = combine_chat_files(&existing, &[2, 3, 4], |size| *size).unwrap();
        assert_eq!(combined.len(), MAX_CHAT_FILES);
        assert_eq!(combined[9], 3);
        assert_eq!(
            combine_chat_files(&existing, &[MAX_CHAT_FILE_SIZE + 1], |size| *size),
            None
        );
    }
}
