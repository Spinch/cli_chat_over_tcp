#[derive(Debug, PartialEq)]
pub enum Command {
    Quit,
    Help,
    ShowName,
    ChangeName(String),
    ListUsers,
    Unknown(String),
}
#[derive(Debug, PartialEq)]
pub enum ChatInput {
    Command(Command),
    Message(String),
}

pub fn format_message(message: &str, username: Option<&str>, with_timestamp: bool) -> String {
    let timestamp = match with_timestamp {
        true => format!("[{}]", chrono::Local::now().format("%H:%M:%S")),
        false => String::new(),
    };

    let username_string = match username {
        Some(username) => format!("[{}]", username),
        None => String::new(),
    };

    let separator = match username.is_some() || with_timestamp {
        true => ": ",
        false => "",
    };

    format!("{timestamp}{username_string}{separator}{message}\n")
}

pub fn parse_input(message: &str) -> ChatInput {
    if !message.is_empty() && message.starts_with('/') {
        let parts = message[1..].splitn(2, ' ').collect::<Vec<_>>();
        match parts[0] {
            "quit" => ChatInput::Command(Command::Quit),
            "help" => ChatInput::Command(Command::Help),
            "show-name" => ChatInput::Command(Command::ShowName),
            "change-name" => ChatInput::Command(Command::ChangeName(
                parts.get(1).unwrap_or(&"").trim().to_string(),
            )),
            "list" => ChatInput::Command(Command::ListUsers),
            unknown => ChatInput::Command(Command::Unknown(unknown.to_string())),
        }
    } else {
        ChatInput::Message(message.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_message() {
        assert_eq!(
            format_message("hello world", Some("user"), false),
            "[user]: hello world\n"
        );
        assert_eq!(format_message("hello world", None, false), "hello world\n");
        assert_eq!(format_message("", Some(""), false), "[]: \n");
        assert_eq!(format_message("", None, false), "\n");

        let real = format_message("hello world", None, true);
        let re = regex::Regex::new(r"^\[\d\d:\d\d:\d\d]: hello world\n$").unwrap();
        assert!(
            re.is_match(&real),
            "expected regex {}, got {}",
            re.as_str(),
            real
        );

        let real = format_message("hello world", Some("user"), true);
        let re = regex::Regex::new(r"^\[\d\d:\d\d:\d\d]\[user]: hello world\n$").unwrap();
        assert!(
            re.is_match(&real),
            "expected regex {}, got {}",
            re.as_str(),
            real
        );
    }

    #[test]
    fn test_parse_input() {
        assert_eq!(parse_input("abc"), ChatInput::Message("abc".into()));
        assert_eq!(parse_input(" abc "), ChatInput::Message(" abc ".into()));
        assert_eq!(parse_input(""), ChatInput::Message("".into()));
        assert_eq!(parse_input("   "), ChatInput::Message("   ".into()));
        assert_eq!(parse_input("/quit"), ChatInput::Command(Command::Quit));
        assert_eq!(parse_input("/quit 123"), ChatInput::Command(Command::Quit));
        assert_eq!(parse_input("/help"), ChatInput::Command(Command::Help));
        assert_eq!(parse_input("/help "), ChatInput::Command(Command::Help));
        assert_eq!(
            parse_input("/show-name"),
            ChatInput::Command(Command::ShowName)
        );
        assert_eq!(
            parse_input("/change-name"),
            ChatInput::Command(Command::ChangeName("".into()))
        );
        assert_eq!(
            parse_input("/change-name "),
            ChatInput::Command(Command::ChangeName("".into()))
        );
        assert_eq!(
            parse_input("/change-name ab12 "),
            ChatInput::Command(Command::ChangeName("ab12".into()))
        );
        assert_eq!(parse_input("/list"), ChatInput::Command(Command::ListUsers));
        assert_eq!(
            parse_input("/abc123"),
            ChatInput::Command(Command::Unknown(String::from("abc123")))
        );
        assert_eq!(
            parse_input("/abc123 456"),
            ChatInput::Command(Command::Unknown(String::from("abc123")))
        );
        assert_eq!(
            parse_input("/listing"),
            ChatInput::Command(Command::Unknown("listing".into()))
        );
        assert_eq!(
            parse_input("/quitter"),
            ChatInput::Command(Command::Unknown("quitter".into()))
        );
    }
}
