//! A player with no game behind it that says back what you say to it, to
//! try voice (and the voice range map) alone on a server.
//!
//!     cargo run --release -p larp-net --example echo-bot -- 127.0.0.1:30120
//!
//! It joins as "Eco Bot", stands 2 m from the first player it sees, facing
//! them, in that player's ped model, and stays there. Speak within your voice range; when you stop, it
//! says it back, from where it stands. Options: `--name NAME`, `--quiet MS`
//! (silence before it answers, default 500), `--at X,Y,Z` (where to stand).

mod bot;
mod echo;

use larp_net::{Client, Identity};
use std::time::Duration;

fn main() {
    if let Err(e) = run() {
        eprintln!("echo-bot: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let (mut addr, mut name, mut quiet, mut at) = (None, "Eco Bot".to_owned(), 500u64, None);
    while let Some(a) = args.next() {
        let mut value = || args.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--name" => name = value()?,
            "--quiet" => quiet = value()?.parse().map_err(|_| "--quiet takes milliseconds")?,
            "--at" => at = Some(parse_at(&value()?)?),
            "-h" | "--help" => {
                println!("echo-bot ADDRESS [--name NAME] [--quiet MS] [--at X,Y,Z]");
                return Ok(());
            }
            _ if addr.is_none() && !a.starts_with('-') => addr = Some(a),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    let addr = addr.ok_or("give the server's address, e.g. 127.0.0.1:30120")?;
    let identity = Identity::generate().map_err(|e| e.to_string())?;
    let client = Client::connect_build(&addr, &name, identity, None, Some(larp_net::BUILD)).map_err(|e| e.to_string())?;
    println!("echo-bot: connecting to {addr} as {name:?} (build {})", larp_net::BUILD);
    bot::serve(&client, at, Duration::from_millis(quiet), || false)
}

fn parse_at(s: &str) -> Result<[f32; 3], String> {
    let p: Vec<f32> = s.split(',').map(|v| v.trim().parse::<f32>()).collect::<Result<_, _>>().map_err(|_| "--at takes X,Y,Z")?;
    <[f32; 3]>::try_from(p).map_err(|_| "--at takes X,Y,Z".to_owned())
}
