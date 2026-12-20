use std::env;
use std::io::{self, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::process;
use std::str::FromStr;
use std::sync::mpsc::{Sender, channel};
use std::thread;
use std::time::Duration;

const MAX_PORT: u16 = 65535;
const DEFAULT_THREADS: u16 = 4;

#[derive(Debug, PartialEq, Eq)]
struct Arguments {
    ipaddr: IpAddr,
    threads: u16,
}

impl Arguments {
    fn parse(args: &[String]) -> Result<Arguments, &'static str> {
        if args.len() < 2 {
            return Err("not enough arguments");
        }
        if args.len() > 4 {
            return Err("too many arguments");
        }

        let first = &args[1];
        if first == "-h" || first == "--help" || first == "-help" {
            if args.len() == 2 {
                return Err("help");
            }
            return Err("too many arguments");
        }

        if let Ok(ipaddr) = IpAddr::from_str(first) {
            if args.len() > 2 {
                return Err("unexpected extra arguments");
            }
            return Ok(Arguments {
                ipaddr,
                threads: DEFAULT_THREADS,
            });
        }

        if first == "-j" {
            if args.len() < 4 {
                return Err("not enough arguments for -j flag");
            }
            let threads = args[2]
                .parse::<u16>()
                .map_err(|_| "failed to parse thread count")?;
            if threads == 0 {
                return Err("thread count must be at least 1");
            }
            let ipaddr = IpAddr::from_str(&args[3])
                .map_err(|_| "not a valid IP address (must be IPv4 or IPv6)")?;
            return Ok(Arguments { ipaddr, threads });
        }

        Err("invalid syntax")
    }
}

fn scan_range(
    tx: Sender<u16>,
    start_port: u16,
    end_port: u16,
    addr: IpAddr,
    step: u16,
    timeout: Duration,
) {
    let mut port = start_port;
    while port <= end_port {
        let socket_addr = SocketAddr::new(addr, port);
        if TcpStream::connect_timeout(&socket_addr, timeout).is_ok() {
            print!(".");
            let _ = io::stdout().flush();
            if tx.send(port).is_err() {
                break;
            }
        }
        if end_port - port < step {
            break;
        }
        port += step;
    }
}

fn run_scan(addr: IpAddr, threads: u16, end_port: u16, timeout: Duration) -> Vec<u16> {
    let (tx, rx) = channel();
    let mut handles = Vec::with_capacity(threads as usize);

    for i in 0..threads {
        let start_port = i.saturating_add(1);
        if start_port > end_port {
            break;
        }
        let tx = tx.clone();
        handles.push(thread::spawn(move || {
            scan_range(tx, start_port, end_port, addr, threads, timeout);
        }));
    }
    drop(tx);

    let mut open_ports: Vec<u16> = rx.into_iter().collect();
    for handle in handles {
        let _ = handle.join();
    }
    open_ports.sort_unstable();
    open_ports
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let program = args.first().map(String::as_str).unwrap_or("nerv-net-scan");

    let arguments = Arguments::parse(&args).unwrap_or_else(|err| {
        if err == "help" {
            println!("Usage: {program} [-j <threads>] <ip_addr>");
            process::exit(0);
        }
        eprintln!("{program}: {err}");
        eprintln!("Try '{program} --help' for usage.");
        process::exit(1);
    });

    println!(
        "\x1b[1;36m[MAGI-NET]\x1b[0m Scanning {} with {} threads...",
        arguments.ipaddr, arguments.threads
    );

    let open = run_scan(
        arguments.ipaddr,
        arguments.threads,
        MAX_PORT,
        Duration::from_millis(500),
    );

    println!();
    for port in open {
        println!("{port} is open");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn parses_default_and_threaded_args() {
        let args = vec!["nerv-net-scan".into(), "127.0.0.1".into()];
        assert_eq!(
            Arguments::parse(&args),
            Ok(Arguments {
                ipaddr: IpAddr::from_str("127.0.0.1").unwrap(),
                threads: 4,
            })
        );

        let args_j = vec![
            "nerv-net-scan".into(),
            "-j".into(),
            "16".into(),
            "::1".into(),
        ];
        assert_eq!(
            Arguments::parse(&args_j),
            Ok(Arguments {
                ipaddr: IpAddr::from_str("::1").unwrap(),
                threads: 16,
            })
        );
    }

    #[test]
    fn rejects_zero_threads() {
        let args = vec![
            "nerv-net-scan".into(),
            "-j".into(),
            "0".into(),
            "127.0.0.1".into(),
        ];
        assert_eq!(
            Arguments::parse(&args),
            Err("thread count must be at least 1")
        );
    }

    #[test]
    fn finds_local_ephemeral_listener() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let addr = IpAddr::from_str("127.0.0.1").unwrap();

        let (tx, rx) = channel();
        scan_range(tx, port, port, addr, 1, Duration::from_millis(200));
        let found: Vec<u16> = rx.into_iter().collect();
        assert_eq!(found, vec![port]);
    }
}
