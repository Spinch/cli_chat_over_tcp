use std::net::SocketAddr;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::mpsc::{Receiver, Sender};
use tokio::sync::{Mutex, Semaphore};

async fn socket_read(
    socket_reader: tokio::net::tcp::OwnedReadHalf,
    addr: SocketAddr,
    tx_all: Arc<Mutex<Vec<Sender<Vec<u8>>>>>,
    tx_own: Sender<Vec<u8>>,
) {
    let mut buffer_lines = BufReader::new(socket_reader).lines();
    loop {
        match buffer_lines.next_line().await {
            Ok(None) => {
                println!("Connection closed by {addr}");
                break;
            }
            Ok(Some(line)) => {
                let data = crate::common::format_message(&line).into_bytes();
                let senders = {
                    let mut tx_all = tx_all.lock().await;
                    tx_all.retain(|tx| !tx.is_closed());
                    tx_all.iter().cloned().collect::<Vec<_>>()
                };
                for tx in senders.iter() {
                    if tx.same_channel(&tx_own) {
                        continue;
                    }
                    let _ = tx.send(data.clone()).await;
                }
            }
            Err(e) => {
                println!("Error reading from socket on addr {addr}; err = {:?}", e);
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
