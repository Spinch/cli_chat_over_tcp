use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::Duration;

#[tokio::test]
async fn test_message_broadcast() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    // 1. start the server as a background task
    tokio::spawn(async move {
        cli_chat_over_tcp::server::run_server(listener).await;
    });
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 2. connect three TcpStream clients
    let mut clients = Vec::new();
    for _ in 0..3 {
        clients.push(TcpStream::connect(local_addr).await.unwrap());
    }

    // 3. client 1 sends a message
    clients[0].write_all(b"hello\n").await.unwrap();

    // 4. assert other clients receives it
    for client in clients[1..].iter_mut() {
        let mut buf = vec![0u8; 10];
        let wait = Duration::from_millis(500);
        let n = tokio::time::timeout(wait, client.read(&mut buf))
            .await
            .expect("timeout")
            .unwrap();
        assert_eq!(&buf[..n], b"hello\n");
    }
}

#[tokio::test]
async fn test_self_echo_prevention() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    // 1. start the server as a background task
    tokio::spawn(async move {
        cli_chat_over_tcp::server::run_server(listener).await;
    });
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 2. Connect a client
    let mut client =  TcpStream::connect(local_addr).await.unwrap();

    // 3. Client sends a message
    client.write_all(b"hello\n").await.unwrap();

    // 4. Client wait half a second and checks that it recieved nothing
    let mut buf = vec![0u8; 10];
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
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    // 1. start the server as a background task
    tokio::spawn(async move {
        cli_chat_over_tcp::server::run_server(listener).await;
    });
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 2. connect three TcpStream clients
    let mut clients = Vec::new();
    for _ in 0..3 {
        clients.push(TcpStream::connect(local_addr).await.unwrap());
    }

    // 3. close the last client
    clients.pop();
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 4. client 0 sends a message
    clients[0].write_all(b"hello\n").await.unwrap();

    // 6. assert second client receives it
    let mut buf = vec![0u8; 10];
    let wait = Duration::from_millis(500);
    let n = tokio::time::timeout(wait, clients[1].read(&mut buf))
        .await
        .expect("timeout")
        .unwrap();
    assert_eq!(&buf[..n], b"hello\n");
}

#[tokio::test]
async fn test_connection_limit() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let local_addr = listener.local_addr().unwrap();

    // 1. start the server as a background task
    tokio::spawn(async move {
        cli_chat_over_tcp::server::run_server(listener).await;
    });
    tokio::time::sleep(Duration::from_millis(50)).await;

    // 2. connect three TcpStream clients
    let mut clients = Vec::new();
    for _ in 0..cli_chat_over_tcp::MAX_CONNECTIONS {
        clients.push(TcpStream::connect(local_addr).await.unwrap());
    }

    // 3. Try to connect another clien a few times
    let wait = Duration::from_millis(500);
    for _ in 0..5 {
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut client = TcpStream::connect(local_addr).await.unwrap();
        let mut buf = vec![0u8; 10];
        let ans = tokio::time::timeout(wait, client.read(&mut buf)).await;
        match ans {
            Err(_) => panic!("connection timeout"),
            Ok(Ok(0)) => {},  // server closed connection immediately — rejected as expected
            Ok(Ok(n)) => panic!("received unexpected data: {:?}", &buf[..n]),
            Ok(Err(e)) => panic!("read error: {e}"),
        }
    }
}