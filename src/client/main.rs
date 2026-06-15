use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;

#[tokio::main]
async fn main() {
    let socket = TcpStream::connect(cli_chat_over_tcp::SERVER_ADDRESS)
        .await
        .unwrap();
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
                        let line = cli_chat_over_tcp::common::format_message(&line, None);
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
                        let line = cli_chat_over_tcp::common::format_message(&line, None);
                        writer.write_all(line.as_bytes()).await.unwrap();
                    }
                    Ok(None) => {
                        println!("CLI closed");
                        break;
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
