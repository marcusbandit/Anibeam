//! `anibeam-relay`: the native watch together relay, for self-hosting and local
//! development. Completion for zsh and bash lives in `relay/server/completions/`.

use std::net::SocketAddr;
use std::process::ExitCode;

use clap::Parser;
use tokio::net::TcpListener;

/// The watch together relay: rooms in memory, over WebSocket.
#[derive(Parser)]
#[command(name = "anibeam-relay", version)]
struct Args {
    /// The address and port to listen on.
    #[arg(long, value_name = "ADDR", default_value = "127.0.0.1:8795")]
    listen: SocketAddr,
    /// The most connections one address may hold at a time. 0 for no limit:
    /// behind a proxy every client has the proxy's address.
    #[arg(long, value_name = "N", default_value_t = anibeam_relay::PER_ADDRESS)]
    per_address: usize,
    /// The most connections in all, kept under the open file limit. 0 for no
    /// limit.
    #[arg(long, value_name = "N", default_value_t = anibeam_relay::CONNECTIONS)]
    connections: usize,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = Args::parse();
    let listener = match TcpListener::bind(args.listen).await {
        Ok(listener) => listener,
        Err(err) => {
            eprintln!("anibeam-relay: cannot listen on {}: {err}", args.listen);
            return ExitCode::FAILURE;
        }
    };
    match listener.local_addr() {
        Ok(addr) => eprintln!("anibeam-relay: listening on http://{addr}"),
        Err(_) => eprintln!("anibeam-relay: listening on {}", args.listen),
    }
    let options = anibeam_relay::Options {
        per_address: args.per_address,
        connections: args.connections,
        ..Default::default()
    };
    match anibeam_relay::serve_with(listener, options).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("anibeam-relay: {err}");
            ExitCode::FAILURE
        }
    }
}
