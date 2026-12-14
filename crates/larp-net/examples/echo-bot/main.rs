//! Bots with no game behind them that say back what you say, to try voice
//! (and the voice range map) alone on a server.
//!
//!     cargo run --release -p larp-net --example echo-bot -- 127.0.0.1:30120
//!
//! "Echo Bot" joins and watches (it has no body). Each player who joins gets
//! a bot of their own, "Echo for <name>": it stands 2 m from them in their ped
//! model, greets them out loud (greeting.wav) once they first move or speak
//! (a minute at most), then says back what they say
//! within their voice range once they stop. It follows them when they go far
//! and leaves with them. Option: `--quiet MS`, the silence before it answers
//! (default 500).

mod bot;
mod echo;
mod voice;

use std::time::Duration;

fn main() {
    if let Err(e) = run() {
        eprintln!("echo-bot: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut addr, mut quiet) = (None, 500u64);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--quiet" => quiet = args.next().and_then(|v| v.parse().ok()).ok_or("--quiet takes milliseconds")?,
            "-h" | "--help" => {
                println!("echo-bot ADDRESS [--quiet MS]");
                return Ok(());
            }
            _ if addr.is_none() && !a.starts_with('-') => addr = Some(a),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    let addr = addr.ok_or("give the server's address, e.g. 127.0.0.1:30120")?;
    let greeting = voice::frames(voice::GREETING)?;
    println!("echo-bot: connecting to {addr} (build {}); greeting of {:.1} s", larp_net::BUILD, greeting.len() as f32 * 0.02);
    let options = bot::Options { quiet: Duration::from_millis(quiet), greeting, greet_after: Duration::from_millis(1500), greet_anyway: Duration::from_secs(60) };
    bot::serve(&addr, &options, || false)
}
