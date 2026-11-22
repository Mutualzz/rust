pub fn mask_email(email: &str) -> String {
    let Some(at_index) = email.find('@') else {
        return "****".to_owned();
    };
    let domain = &email[at_index + 1..];
    if domain.is_empty() {
        return "****".to_owned();
    }
    let local_length = email[..at_index].encode_utf16().count();
    format!("{}@{domain}", "*".repeat(local_length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_the_local_part_like_electron() {
        assert_eq!(mask_email("azrael@example.com"), "******@example.com");
        assert_eq!(mask_email("@example.com"), "@example.com");
        assert_eq!(mask_email("no-at-sign"), "****");
        assert_eq!(mask_email("name@"), "****");
    }
}
