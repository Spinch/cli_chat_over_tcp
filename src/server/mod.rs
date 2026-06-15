use rand::random;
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
    tx_all: Arc<Mutex<Vec<Sender<Vec<u8>>>>>,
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
        tx_all: Arc<Mutex<Vec<Sender<Vec<u8>>>>>,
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

    async fn broadcast(&self, message: String, message_type: BroadcastMessageType) {
        let senders = {
            let mut tx_all = self.tx_all.lock().await;
            tx_all.retain(|tx| !tx.is_closed());
            tx_all.iter().cloned().collect::<Vec<_>>()
        };
        let message = match message_type {
            BroadcastMessageType::Chat => {
                crate::common::format_message(&message, Some(&self.username))
            }
            BroadcastMessageType::System => crate::common::format_message(&message, None),
        };
        let data = message.into_bytes();
        for tx in senders.iter() {
            if tx.same_channel(&self.tx_own) {
                continue;
            }
            let _ = tx.send(data.clone()).await;
        }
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
}

async fn socket_read(
    socket_reader: OwnedReadHalf,
    addr: SocketAddr,
    tx_all: Arc<Mutex<Vec<Sender<Vec<u8>>>>>,
    tx_own: Sender<Vec<u8>>,
) {
    let mut socket_processor = SocketProcessor::new(socket_reader, addr, tx_all, tx_own);
    socket_processor
        .tx_own
        .send(b"Enter your username: \n".to_vec())
        .await
        .unwrap();
    socket_processor.username = match socket_processor.read_line().await {
        Ok(line) => match line.is_empty() {
            false => line,
            true => format!("Anonymus{}", random::<u64>()),
        },
        Err(err) => {
            println!("{err}");
            return;
        }
    };
    socket_processor
        .tx_own
        .send(format!("Connected as {}!\n", socket_processor.username).into_bytes())
        .await
        .unwrap();
    let inform_message = format!("{} joined!", socket_processor.username);
    socket_processor
        .broadcast(inform_message, BroadcastMessageType::System)
        .await;

    loop {
        match socket_processor.read_line().await {
            Ok(line) => {
                socket_processor
                    .broadcast(line, BroadcastMessageType::Chat)
                    .await;
            }
            Err(err) => {
                println!("{err}");
                break;
            }
        }
    }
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
    let tx_all = Arc::new(Mutex::new(Vec::new()));

    loop {
        println!("Waiting fo a new connection...");
        let (socket, addr) = listener.accept().await.unwrap();
        if let Ok(permit) = semaphore.clone().try_acquire_owned() {
            println!("accepted a connection from {:?}", addr);
            let (tx, rx) = tokio::sync::mpsc::channel(100);
            tx_all.lock().await.push(tx.clone());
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
