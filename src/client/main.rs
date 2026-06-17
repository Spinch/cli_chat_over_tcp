use cli_chat_over_tcp::common::{ChatInput, Command, format_message, parse_input};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

#[tokio::main]
async fn main() {
    loop {
        let mut delay = 1;
        let socket = loop {
            println!(
                "Establishing connection to server {}",
                cli_chat_over_tcp::SERVER_ADDRESS
            );
            let socket = TcpStream::connect(cli_chat_over_tcp::SERVER_ADDRESS).await;
            match socket {
                Ok(socket) => break socket,
                Err(e) => {
                    println!(
                        "Failed to connect: {}. Will try again in {delay} seconds",
                        e
                    );
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                    delay = (delay * 2).min(30);
                }
            }
        };
        println!("Connected to the server!");
        let (reader, mut writer) = socket.into_split();
        let mut reader_lines = BufReader::new(reader).lines();
        let mut stdout = tokio::io::stdout();
        let mut input_line = BufReader::new(tokio::io::stdin()).lines();
        loop {
            tokio::select! {
                line = reader_lines.next_line() => {
                    match line {
                        Ok(Some(line)) => {
                            let line = format_message(&line, None, false);
                            stdout.write_all(line.as_bytes()).await.unwrap();
                            stdout.flush().await.unwrap();
                        }
                        Ok(None) => {
                            println!("Client disconnected");
                            break;
                        }
                        Err(e) => {
                            println!("Client error: {}", e);
                        }
                    }
                }
                line = input_line.next_line() => {
                    match line {
                        Ok(Some(line)) => {
                            if parse_input(&line) == ChatInput::Command(Command::Quit) {
                                println!("Quitting");
                                return;
                            }
                            let line = format_message(&line, None, false);
                            if writer.write_all(line.as_bytes()).await.is_err() {
                                println!("Failed to write to server");
                                break;
                            }
                        }
                        Ok(None) => {
                            println!("CLI closed");
                            return;
                        }
                        Err(e) => {
                            println!("CLI error: {}", e);
                        }
                    }
                }
                else => break,
            }
        }
    }
}
