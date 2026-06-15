pub fn format_message(line: &str) -> String {
    format!("{line}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_message() {
        assert_eq!(format_message("hello world"), "hello world\n");
        assert_eq!(format_message(""), "\n");
    }
}
