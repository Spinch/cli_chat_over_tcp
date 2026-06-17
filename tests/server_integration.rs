use std::collections::HashSet;
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Duration;

struct TestServer {
    addr: SocketAddr,
}

struct TestClients {
    clients: Vec<TcpStream>,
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

    async fn connect_n_clients(&self, n: usize) -> TestClients {
        let mut clients = TestClients {
            clients: Vec::with_capacity(n),
        };
        for i in 0..n {
            let username = format!("client{i}");
            let client = self.connect_as(username.as_str()).await;
            clients.clients.push(client);
        }
        clients.flush_all().await;
        clients
    }

    async fn send_and_receive(&self, client: &mut TcpStream, message: &str) -> String {
        let mut buf = vec![0u8; 1024];
        let wait_delay = Duration::from_millis(500);
        client.write_all(message.as_bytes()).await.unwrap();
        let n = tokio::time::timeout(wait_delay, client.read(&mut buf))
            .await
            .expect("timeout")
            .unwrap();
        String::from_utf8_lossy(&buf[..n]).to_string()
    }
}

impl TestClients {
    async fn flush_all(&mut self) {
        let mut buf = vec![0u8; 1024];
        let wait_delay = Duration::from_millis(50);
        for client in self.clients.iter_mut() {
            while tokio::time::timeout(wait_delay, client.read(&mut buf))
                .await
                .is_ok()
            {}
        }
    }
}

#[tokio::test]
async fn test_message_broadcast() {
    // 0. Init
    let server = TestServer::new().await;
    let mut clients = server.connect_n_clients(3).await;

    // 1. Client 0 sends a message
    clients.clients[0].write_all(b"hello\n").await.unwrap();

    // 2. Other clients receive the message
    for client in clients.clients[1..].iter_mut() {
        let mut buf = vec![0u8; 64];
        let wait = Duration::from_millis(500);
        let n = tokio::time::timeout(wait, client.read(&mut buf))
            .await
            .expect("timeout")
            .unwrap();
        let real = String::from_utf8_lossy(&buf[..n]).to_string();
        let re = regex::Regex::new(r"^\[\d\d:\d\d:\d\d]\[client0]: hello\n$").unwrap();
        assert!(
            re.is_match(&real),
            "expected regex {}, got {}",
            re.as_str(),
            real
        );
    }
}

#[tokio::test]
async fn test_self_echo_prevention() {
    // 0. Init
    let server = TestServer::new().await;
    let mut client = server.connect_n_clients(1).await.clients.pop().unwrap();

    // 1. Client sends a message
    client.write_all(b"hello\n").await.unwrap();

    // 2. Client wait half a second and checks that it received nothing
    let mut buf = vec![0u8; 8];
    let wait_delay = Duration::from_millis(500);
    let ans = tokio::time::timeout(wait_delay, client.read(&mut buf)).await;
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
    clients.clients.pop();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut buf = vec![0u8; 32];
    let wait_delay = Duration::from_millis(500);
    let n = tokio::time::timeout(wait_delay, clients.clients[1].read(&mut buf))
        .await
        .expect("timeout")
        .unwrap();
    assert_eq!(&buf[..n], b"User client2 left\n");
    clients.flush_all().await;

    // 2. client 0 sends a message
    clients.clients[0].write_all(b"hello\n").await.unwrap();

    // 3. assert second client receives it
    let n = tokio::time::timeout(wait_delay, clients.clients[1].read(&mut buf))
        .await
        .expect("timeout")
        .unwrap();
    let real = String::from_utf8_lossy(&buf[..n]).to_string();
    let re = regex::Regex::new(r"^\[\d\d:\d\d:\d\d]\[client0]: hello\n$").unwrap();
    assert!(
        re.is_match(&real),
        "expected regex {}, got {}",
        re.as_str(),
        real
    );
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

#[tokio::test]
async fn test_show_and_change_name() {
    let server = TestServer::new().await;
    let mut clients = server.connect_n_clients(2).await;

    let ans = server
        .send_and_receive(&mut clients.clients[0], "/show-name\n")
        .await;
    assert_eq!("Your current name is client0\n", ans);

    clients.flush_all().await;
    // step 1: send /change-name, server responds with username prompt
    let _ = server
        .send_and_receive(&mut clients.clients[0], "/change-name\n")
        .await;
    // step 2: send new username, server confirms
    let ans = server
        .send_and_receive(&mut clients.clients[0], "Demogorgon\n")
        .await;
    assert!(ans.contains("Demogorgon"));
    let mut buf = vec![0u8; 1024];
    let wait_delay = Duration::from_millis(500);
    let n = tokio::time::timeout(wait_delay, clients.clients[1].read(&mut buf))
        .await
        .expect("timeout")
        .unwrap();
    assert_eq!(
        &buf[..n],
        b"User \"client0\" changed name to \"Demogorgon\"\n"
    );
}

#[tokio::test]
async fn test_list_name() {
    let server = TestServer::new().await;
    let mut clients = server.connect_n_clients(4).await;
    clients.flush_all().await;

    let ans = server
        .send_and_receive(&mut clients.clients[0], "/list\n")
        .await;
    let name_list = ans
        .strip_prefix("All users: ")
        .expect("Responce to user list request doesn't start with 'All users: '");
    let name_set = name_list.trim().split(", ").collect::<HashSet<_>>();
    let expected_name_set = HashSet::from(["client0", "client1", "client2", "client3"]);
    assert_eq!(name_set, expected_name_set);
}

#[tokio::test]
async fn test_help() {
    let server = TestServer::new().await;
    let mut client = server.connect_n_clients(2).await.clients.pop().unwrap();

    let ans = server.send_and_receive(&mut client, "/help\n").await;
    //As the help message may be changed, let's check that it comes and contains some valuable information
    assert!(ans.contains("commands"));
    assert!(ans.contains("/help"));
    assert!(ans.contains("/show-name"));
}

#[tokio::test]
async fn test_quit() {
    let server = TestServer::new().await;
    let mut client = server.connect_n_clients(2).await.clients.pop().unwrap();

    let _ = server.send_and_receive(&mut client, "/quit\n").await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    let mut buf = vec![0u8; 1024];
    let wait_delay = Duration::from_millis(500);
    let ans = tokio::time::timeout(wait_delay, client.read(&mut buf)).await;
    match ans {
        Err(_) => panic!("connection timeout"),
        Ok(Ok(0)) => {} // server closed connection immediately — rejected as expected
        Ok(Ok(n)) => panic!("received unexpected data: {:?}", &buf[..n]),
        Ok(Err(e)) => panic!("read error: {e}"),
    }
}

#[tokio::test]
async fn test_unknown_command() {
    let server = TestServer::new().await;
    let mut client = server.connect_n_clients(2).await.clients.pop().unwrap();

    let ans = server
        .send_and_receive(&mut client, "/wrong_command\n")
        .await;
    assert!(ans.contains("wrong_command"));
}
