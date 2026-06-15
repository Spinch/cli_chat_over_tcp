pub fn format_message(message: &str, username: Option<&str>) -> String {
    match username {
        Some(username) => format!("[{username}]: {message}\n"),
        None => format!("{message}\n"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_message() {
        assert_eq!(
            format_message("hello world", Some("user")),
            "[user]: hello world\n"
        );
        assert_eq!(format_message("hello world", None), "hello world\n");
        assert_eq!(format_message("", Some("")), "[]: \n");
        assert_eq!(format_message("", None), "\n");
    }
}
