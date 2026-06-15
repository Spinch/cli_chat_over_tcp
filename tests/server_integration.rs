use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Duration;

struct TestServer {
    addr: SocketAddr,
}

impl TestServer {
    async fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        // 1. start the server as a background task
        tokio::spawn(async move {
            cli_chat_over_tcp::server::run_server(listener).await;
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        Self { addr }
    }

    async fn connect_as(&self, username: &str) -> TcpStream {
        let mut buf = vec![0u8; 1024];
        let wait_delay = Duration::from_millis(500);
        let mut client = TcpStream::connect(self.addr).await.unwrap();

        let n = tokio::time::timeout(wait_delay, client.read(&mut buf))
            .await
            .expect("timeout")
            .unwrap();
        assert_eq!(&buf[..n], b"Enter your username: \n");

        client
            .write_all(format!("{username}\n").as_bytes())
            .await
            .unwrap();

        let n = tokio::time::timeout(wait_delay, client.read(&mut buf))
            .await
            .expect("timeout")
            .unwrap();
        assert_eq!(
            &buf[..n],
            format!("Connected as {}!\n", username).as_bytes()
        );
        client
    }

    async fn connect_n_clients(&self, n: usize) -> Vec<TcpStream> {
        let mut buf = vec![0u8; 1024];
        let wait_delay = Duration::from_millis(500);

        let mut clients = Vec::with_capacity(n);
        for i in 0..n {
            let username = format!("client{i}");
            let client = self.connect_as(username.as_str()).await;
            clients.push(client);
        }

        // Flush all messages about new users
        for client in clients.iter_mut() {
            while tokio::time::timeout(wait_delay, client.read(&mut buf))
                .await
                .is_ok()
            {}
        }

        clients
    }
}

#[tokio::test]
async fn test_message_broadcast() {
    // 0. Init
    let server = TestServer::new().await;
    let mut clients = server.connect_n_clients(3).await;

    // 1. Client 0 sends a message
    clients[0].write_all(b"hello\n").await.unwrap();

    // 2. Other clients receive the message
    for client in clients[1..].iter_mut() {
        let mut buf = vec![0u8; 64];
        let wait = Duration::from_millis(500);
        let n = tokio::time::timeout(wait, client.read(&mut buf))
            .await
            .expect("timeout")
            .unwrap();
        assert_eq!(&buf[..n], b"[client0]: hello\n");
    }
}

#[tokio::test]
async fn test_self_echo_prevention() {
    // 0. Init
    let server = TestServer::new().await;
    let mut client = server.connect_n_clients(1).await.pop().unwrap();

    // 1. Client sends a message
    client.write_all(b"hello\n").await.unwrap();

    // 2. Client wait half a second and checks that it received nothing
    let mut buf = vec![0u8; 8];
    let wait = Duration::from_millis(500);
    let ans = tokio::time::timeout(wait, client.read(&mut buf)).await;
    match ans {
        Err(_) => {} // timeout — no data received, correct
        Ok(Ok(0)) => panic!("server closed the connection"),
        Ok(Ok(n)) => panic!("received unexpected data: {:?}", &buf[..n]),
        Ok(Err(e)) => panic!("read error: {e}"),
    }
}

#[tokio::test]
async fn test_client_disconnects() {
    // 0. Init
    let server = TestServer::new().await;
    let mut clients = server.connect_n_clients(3).await;

    // 1. close the last client
    clients.pop();
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 2. client 0 sends a message
    clients[0].write_all(b"hello\n").await.unwrap();

    // 3. assert second client receives it
    let mut buf = vec![0u8; 32];
    let wait = Duration::from_millis(500);
    let n = tokio::time::timeout(wait, clients[1].read(&mut buf))
        .await
        .expect("timeout")
        .unwrap();
    assert_eq!(&buf[..n], b"[client0]: hello\n");
}

#[tokio::test]
async fn test_connection_limit() {
    // 0. Init
    let server = TestServer::new().await;
    let _clients = server
        .connect_n_clients(cli_chat_over_tcp::MAX_CONNECTIONS)
        .await;

    // 1. Try to connect another clien a few times
    let wait = Duration::from_millis(500);
    for _ in 0..5 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut client = TcpStream::connect(server.addr).await.unwrap();
        let mut buf = vec![0u8; 10];
        let ans = tokio::time::timeout(wait, client.read(&mut buf)).await;
        match ans {
            Err(_) => panic!("connection timeout"),
            Ok(Ok(0)) => {} // server closed connection immediately — rejected as expected
            Ok(Ok(n)) => panic!("received unexpected data: {:?}", &buf[..n]),
            Ok(Err(e)) => panic!("read error: {e}"),
        }
    }
}
