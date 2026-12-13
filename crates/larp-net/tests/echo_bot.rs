//! The echo bot (examples/echo-bot) says back, in order, what a player near
//! it says, and nothing to one out of range.
#[path = "../examples/echo-bot/bot.rs"]
mod bot;
#[path = "../examples/echo-bot/echo.rs"]
mod echo;

use larp_net::{Client, Identity, PlayerState, server};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn eventually<T>(label: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out: {label}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn says_back_what_it_hears() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let options = server::ServerOptions { bind: "127.0.0.1:0".parse().unwrap(), max_players: 8, ..Default::default() };
    let server = rt.block_on(server::start(options, |l| eprintln!("server: {l}"))).unwrap();
    server.handle().set_voice_policy(server::VoicePolicy::new(8.0, 30.0, 60.0));
    let addr = server.addr.to_string();
    let join = |name: &str, x: f32| {
        let c = Client::connect(&addr, name, Identity::generate().unwrap()).unwrap();
        eventually(name, || c.view().id);
        c.send_state(PlayerState { seq: 1, pos: [x, 0.0, 0.0], health: 200, ..PlayerState::default() });
        c
    };
    let me = join("me", 0.0);
    let far = join("far", 500.0);
    far.emit("sixm:voice:wideband", Vec::new());

    let stop = Arc::new(AtomicBool::new(false));
    let bot_client = Client::connect_build(&addr, "Eco Bot", Identity::generate().unwrap(), None, Some(larp_net::BUILD)).unwrap();
    let flag = stop.clone();
    let bot = std::thread::spawn(move || {
        // No --at: it finds where "me" is (the first player it sees).
        bot::serve(&bot_client, None, Duration::from_millis(300), move || flag.load(Ordering::Relaxed))
    });
    let bot_id = eventually("the bot", || me.view().players.values().find(|p| p.name == "Eco Bot").map(|p| p.id));
    // A game says where it is all the time; the bot stands by the first it hears of.
    let mut seq = 1;
    let spot = eventually("the bot's place", || {
        seq += 1;
        me.send_state(PlayerState { seq, pos: [0.0; 3], health: 200, model: 0x1234, ..PlayerState::default() });
        me.view().states.get(&bot_id).map(|s| s.0).filter(|s| s.model != 0)
    });
    assert_eq!(spot.model, 0x1234, "it wears my model: a game makes no ped of model 0");
    let spot = spot.pos;
    assert!((spot[0] - 2.0).abs() < 0.01 && spot[1] == 0.0, "2 m from me: {spot:?}");
    std::thread::sleep(Duration::from_millis(300));

    let said: Vec<Vec<u8>> = (0u8..20).map(|i| vec![i; 60]).collect();
    for (seq, frame) in said.iter().enumerate() {
        me.send_voice(seq as u32 + 1, frame.clone());
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut back = Vec::new();
    eventually("all of it said back", || {
        back.extend(me.take_voice());
        (back.len() >= said.len()).then_some(())
    });
    assert!(back.iter().all(|(from, ..)| *from == bot_id), "it is the bot that speaks");
    assert_eq!(back.iter().map(|(_, _, f, _)| f.to_vec()).collect::<Vec<_>>(), said, "in order, unchanged");
    std::thread::sleep(Duration::from_millis(500));
    assert!(me.take_voice().is_empty(), "said once");
    assert!(far.take_voice().is_empty(), "nothing reaches one 500 m away");

    stop.store(true, Ordering::Relaxed);
    bot.join().unwrap().unwrap();
    drop(server);
}
