use tokio::net::TcpListener;

#[tokio::main]
async fn main() {
    let listener = TcpListener::bind(cli_chat_over_tcp::SERVER_ADDRESS)
        .await
        .unwrap();
    cli_chat_over_tcp::server::run_server(listener).await
}
