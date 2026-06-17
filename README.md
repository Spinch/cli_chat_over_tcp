# CLI Chat over TCP

A simple multi-client chat server and CLI client built with Rust and Tokio, written as a hands-on exercise in async programming.

The code is written by hand (only README.md is partially generated)

## Features

- Multi-client broadcast — messages sent by one client are delivered to all others
- Self-echo prevention — clients do not receive their own messages
- Bounded connections — server limits the number of simultaneous clients
- Line-based protocol — messages are newline-delimited UTF-8 strings
- Graceful disconnect — remaining clients continue working when one disconnects
- Username - on connection start each user can enter username or use random one
- Command interface - server support some commands, for example name change and list users 

## Project Structure

```
src/
  lib.rs              # shared exports and constants
  common/
    mod.rs            # shared utilities (message formatting etc.)
  server/
    mod.rs            # server code
    main.rs           # server entry point
  client/
    main.rs           # client entry point
tests/
  integration.rs      # integration tests
```

## Running

Start the server:
```bash
cargo run --bin server
```

Connect a client (in a separate terminal):
```bash
cargo run --bin client
```

Open multiple client terminals to chat between them.

## Commands

- `/quit` - quit
- `/help` - show help message
- `/show-name` - show current username
- `/change-name` - change current username
- `/list` - show all connected users

## Configuration

`MAX_CONNECTIONS` in `src/lib.rs` controls how many clients can connect simultaneously (default: 4).

`SERVER_ADDRESS` in `src/lib.rs` is the server address (default: "127.0.0.1:8080")

## Running Tests

```bash
cargo test
```

## Tech Stack

- [Tokio](https://tokio.rs) — async runtime
- `tokio::net` — async TCP networking
- `tokio::sync::mpsc` — message passing between tasks
- `tokio::sync::Semaphore` — connection limiting

## Concepts Practiced

- `async`/`await` and the Tokio runtime
- Task spawning with `tokio::spawn`
- Splitting TCP streams with `into_split()`
- Broadcasting with shared `Arc<Mutex<Vec<Sender>>>`
- Multiplexing event sources with `tokio::select!`
- Integration testing of async networked code
