# nerv-net-scan

Multi-threaded TCP port scanner written in Rust (`std::net::TcpStream` + `std::sync::mpsc`).

## Usage

```bash
cargo test
cargo run --release -- 127.0.0.1
cargo run --release -- -j 64 127.0.0.1
```

## Build

```bash
git clone https://github.com/XcrusoX/nerv-net-scan.git
cd nerv-net-scan
cargo build --release
```

## How It Works

- Partitions ports `1..=65535` across worker threads with a 500 ms `connect_timeout`.
- Collects open ports over an `mpsc::channel`, sorts them, and prints results to `stdout`.
