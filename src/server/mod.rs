use crate::common::{ChatInput, Command, format_message, parse_input};
use rand::random;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::Lines;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::net::tcp::OwnedReadHalf;
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::{Mutex, Semaphore};

struct SocketProcessor {
    buffer_lines: Lines<BufReader<OwnedReadHalf>>,
    addr: SocketAddr,
    tx_all: Arc<Mutex<HashMap<String, Sender<Vec<u8>>>>>,
    tx_own: Sender<Vec<u8>>,
    username: String,
}

enum BroadcastMessageType {
    Chat,
    System,
}

impl SocketProcessor {
    fn new(
        socket_reader: OwnedReadHalf,
        addr: SocketAddr,
        tx_all: Arc<Mutex<HashMap<String, Sender<Vec<u8>>>>>,
        tx_own: Sender<Vec<u8>>,
    ) -> Self {
        let buffer_lines = BufReader::new(socket_reader).lines();
        SocketProcessor {
            buffer_lines,
            addr,
            tx_all,
            tx_own,
            username: String::new(),
        }
    }

    async fn broadcast(&self, message: &str, message_type: BroadcastMessageType) {
        let message = match message_type {
            BroadcastMessageType::Chat => format_message(message, Some(&self.username), true),
            BroadcastMessageType::System => format_message(message, None, false),
        };
        let data = message.into_bytes();
        let senders = {
            let mut tx_all = self.tx_all.lock().await;
            tx_all.retain(|_, tx| !tx.is_closed());
            tx_all.iter().map(|(_, tx)| tx.clone()).collect::<Vec<_>>()
        };
        for tx in senders.iter() {
            if tx.same_channel(&self.tx_own) {
                continue;
            }
            let _ = tx.send(data.clone()).await;
        }
    }

    async fn send_self(&self, message: &str) {
        self.tx_own
            .send(format_message(message, None, false).into_bytes())
            .await
            .unwrap();
    }

    async fn read_username(&mut self, mut username: Option<&str>) {
        self.username = loop {
            self.send_self("Enter your username: ").await;
            let new_username = match username {
                Some(username) => username.to_string(),
                None => match self.read_line().await {
                    Ok(line) => match line.is_empty() {
                        false => line,
                        true => format!("Anonymous{}", random::<u64>()),
                    },
                    Err(err) => {
                        println!("{err}");
                        return;
                    }
                },
            };
            if !self.tx_all.lock().await.contains_key(&new_username) {
                self.tx_all
                    .lock()
                    .await
                    .insert(new_username.clone(), self.tx_own.clone());
                break new_username;
            }
            username = None;
            self.send_self("There is already a user with this name, choose another one.")
                .await;
        };

        self.send_self(format!("Connected as {}!", self.username).as_str())
            .await;
    }

    async fn read_line(&mut self) -> Result<String, String> {
        match self.buffer_lines.next_line().await {
            Ok(None) => Err(format!("Connection closed by {}", self.addr)),
            Ok(Some(line)) => Ok(line),
            Err(e) => Err(format!(
                "Error reading from socket on addr {}; err = {:?}",
                self.addr, e
            )),
        }
    }

    async fn disconnect(&mut self) {
        let leave_message = format!("User {} left", self.username);
        self.broadcast(&leave_message, BroadcastMessageType::System)
            .await;
        self.tx_all.lock().await.remove(&self.username);
    }
}

async fn socket_read(
    socket_reader: OwnedReadHalf,
    addr: SocketAddr,
    tx_all: Arc<Mutex<HashMap<String, Sender<Vec<u8>>>>>,
    tx_own: Sender<Vec<u8>>,
) {
    let mut socket_processor = SocketProcessor::new(socket_reader, addr, tx_all, tx_own);
    socket_processor.read_username(None).await;

    let inform_message = format!("{} joined!", socket_processor.username);
    socket_processor
        .broadcast(&inform_message, BroadcastMessageType::System)
        .await;

    loop {
        match socket_processor.read_line().await {
            Ok(line) => match parse_input(&line) {
                ChatInput::Message(message) => {
                    socket_processor
                        .broadcast(&message, BroadcastMessageType::Chat)
                        .await;
                }
                ChatInput::Command(command) => match command {
                    Command::Quit => {
                        let quit_message = "Normally, quit should happen on a client side, but if your client doesn't support it, I can do what I can.";
                        socket_processor.send_self(quit_message).await;
                        socket_processor.disconnect().await;
                        return;
                    }
                    Command::Help => {
                        let help_message = "Current server implementation supports commands: [/quit; /help; /show-name; /change-name; /list]";
                        socket_processor.send_self(help_message).await;
                    }
                    Command::ShowName => {
                        let show_name_message =
                            format!("Your current name is {}", socket_processor.username);
                        socket_processor.send_self(&show_name_message).await;
                    }
                    Command::ChangeName(name) => {
                        let name = match name.is_empty() {
                            true => None,
                            false => Some(name.as_str()),
                        };
                        let old_username = socket_processor.username.clone();
                        socket_processor
                            .tx_all
                            .lock()
                            .await
                            .remove(old_username.as_str());
                        socket_processor.read_username(name).await;
                        let inform_message = format!(
                            "User \"{}\" changed name to \"{}\"",
                            old_username, socket_processor.username
                        );
                        socket_processor
                            .broadcast(&inform_message, BroadcastMessageType::System)
                            .await;
                    }
                    Command::ListUsers => {
                        let user_names = socket_processor
                            .tx_all
                            .lock()
                            .await
                            .keys()
                            .cloned()
                            .collect::<Vec<_>>();
                        let user_names_list = String::from("All users: ") + &user_names.join(", ");
                        socket_processor.send_self(&user_names_list).await;
                    }
                    Command::Unknown(command) => {
                        let unknown_command_message = format!(
                            "The current server implementation doesn't support command \"{}\"",
                            command
                        );
                        socket_processor.send_self(&unknown_command_message).await;
                    }
                },
            },
            Err(err) => {
                println!("{err}");
                break;
            }
        }
    }
    socket_processor.disconnect().await;
}

async fn socket_write(
    mut socket_writer: tokio::net::tcp::OwnedWriteHalf,
    mut rx: Receiver<Vec<u8>>,
) {
    while let Some(data) = rx.recv().await {
        socket_writer.write_all(&data).await.unwrap();
    }
}

pub async fn run_server(listener: TcpListener) {
    println!(
        "listening on port {}",
        listener.local_addr().unwrap().port()
    );
    let semaphore = Arc::new(Semaphore::new(crate::MAX_CONNECTIONS));
    let tx_all = Arc::new(Mutex::new(HashMap::new()));

    loop {
        println!("Waiting fo a new connection...");
        let (socket, addr) = listener.accept().await.unwrap();
        if let Ok(permit) = semaphore.clone().try_acquire_owned() {
            println!("accepted a connection from {:?}", addr);
            let (tx, rx) = tokio::sync::mpsc::channel(100);
            let (reader, writer) = socket.into_split();
            let tx_all = tx_all.clone();
            tokio::spawn(async move {
                let _permit = permit;
                socket_read(reader, addr, tx_all, tx).await;
            });
            tokio::spawn(async move {
                socket_write(writer, rx).await;
            });
        } else {
            println!("Too many of accepted connections. Connection from {addr} is rejected");
        }
    }
}
