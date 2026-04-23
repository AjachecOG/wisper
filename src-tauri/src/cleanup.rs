pub fn cleanup_text(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    trimmed.split_whitespace().collect::<Vec<&str>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trim_whitespace() {
        assert_eq!(cleanup_text("  hello world  "), "hello world");
    }

    #[test]
    fn test_normalize_spaces() {
        assert_eq!(cleanup_text("hello    world"), "hello world");
    }

    #[test]
    fn test_preserve_existing_case() {
        assert_eq!(cleanup_text("Hello world"), "Hello world");
    }

    #[test]
    fn test_preserve_existing_punctuation() {
        assert_eq!(cleanup_text("hello. world"), "hello. world");
        assert_eq!(cleanup_text("hello! world"), "hello! world");
        assert_eq!(cleanup_text("hello? world"), "hello? world");
    }

    #[test]
    fn test_empty_string() {
        assert_eq!(cleanup_text(""), "");
        assert_eq!(cleanup_text("   "), "");
    }

    #[test]
    fn test_newlines_are_collapsed_conservatively() {
        assert_eq!(cleanup_text("hello\n\nworld"), "hello world");
    }
}
