//! The echo bot (examples/echo-bot): each player who joins gets a bot of their
//! own beside them, which greets them, says back what they say (theirs only),
//! and leaves with them.
#[path = "../examples/echo-bot/bot.rs"]
mod bot;
#[path = "../examples/echo-bot/echo.rs"]
mod echo;
#[path = "../examples/echo-bot/voice.rs"]
mod voice;

use larp_net::{Client, Identity, PlayerState, flags, server};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

fn eventually<T>(label: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < deadline, "timed out: {label}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A game says where it is all the time, from the loading screen on; it
/// walks once `walking` is on.
fn keep_saying_where(c: Arc<Client>, x: f32, model: u64, walking: Arc<AtomicBool>, stop: Arc<AtomicBool>) {
    std::thread::spawn(move || {
        let mut seq = 0;
        while !stop.load(Ordering::Relaxed) {
            seq += 1;
            let flags = if walking.load(Ordering::Relaxed) { flags::WALKING } else { 0 };
            c.send_state(PlayerState { seq, time: seq * 100, pos: [x, 0.0, 0.0], health: 200, model, flags, ..PlayerState::default() });
            std::thread::sleep(Duration::from_millis(100));
        }
    });
}

fn bot_of(c: &Client, name: &str) -> Option<u32> {
    c.view().players.values().find(|p| p.name == format!("Echo for {name}")).map(|p| p.id)
}

#[test]
fn a_bot_for_each_player() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let options = server::ServerOptions { bind: "127.0.0.1:0".parse().unwrap(), max_players: 8, ..Default::default() };
    let server = rt.block_on(server::start(options, |l| eprintln!("server: {l}"))).unwrap();
    server.handle().set_voice_policy(server::VoicePolicy::new(8.0, 30.0, 60.0));
    let addr = server.addr.to_string();
    let stop = Arc::new(AtomicBool::new(false));

    let me = Arc::new(Client::connect(&addr, "me", Identity::generate().unwrap()).unwrap());
    eventually("me in", || me.view().id);
    let me_moves = Arc::new(AtomicBool::new(false));
    let me_walks = Arc::new(AtomicBool::new(false));
    keep_saying_where(me.clone(), 0.0, 0x1234, me_walks.clone(), me_moves.clone());

    let greeting: Vec<Vec<u8>> = (0u8..3).map(|i| vec![200 + i; 40]).collect();
    let o = bot::Options {
        quiet: Duration::from_millis(300),
        greeting: greeting.clone(),
        greet_after: Duration::from_millis(300),
        greet_anyway: Duration::from_secs(60),
    };
    let (flag, a) = (stop.clone(), addr.clone());
    let host = std::thread::spawn(move || bot::serve(&a, &o, move || flag.load(Ordering::Relaxed)));

    let mine = eventually("my bot", || bot_of(&me, "me"));
    let at = eventually("my bot's place", || me.view().states.get(&mine).map(|s| s.0).filter(|s| s.model != 0));
    assert_eq!(at.model, 0x1234, "it wears my model: a game makes no ped of model 0");
    assert!((at.pos[0] - 2.0).abs() < 0.01 && at.pos[1] == 0.0, "2 m from me: {:?}", at.pos);

    // Still loading (standing, never moved): no greeting yet.
    std::thread::sleep(Duration::from_millis(1000));
    assert!(me.take_voice().into_iter().all(|v| v.0 != mine), "no greeting before I move");
    me_walks.store(true, Ordering::Relaxed);

    let mut heard = Vec::new();
    eventually("its greeting", || {
        heard.extend(me.take_voice().into_iter().filter(|v| v.0 == mine).map(|v| v.2.to_vec()));
        (heard.len() >= greeting.len()).then_some(())
    });
    assert_eq!(heard, greeting, "it greets me first");

    // Someone far away gets their own bot, which I don't hear.
    let you = Arc::new(Client::connect(&addr, "you", Identity::generate().unwrap()).unwrap());
    eventually("you in", || you.view().id);
    keep_saying_where(you.clone(), 500.0, 0x5678, Arc::new(AtomicBool::new(true)), stop.clone());
    let yours = eventually("your bot", || bot_of(&you, "you"));
    assert_ne!(yours, mine);
    assert!(bot_of(&me, "Echo Bot").is_none() && bot_of(&me, "Echo for me").is_none(), "no bot for a bot");

    std::thread::sleep(Duration::from_millis(300));
    me.take_voice();
    let said: Vec<Vec<u8>> = (0u8..20).map(|i| vec![i; 60]).collect();
    for (seq, frame) in said.iter().enumerate() {
        me.send_voice(seq as u32 + 1, frame.clone());
        you.send_voice(seq as u32 + 1, vec![99; 60]); // far: neither bot says it to me
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut back = Vec::new();
    eventually("all of it said back", || {
        back.extend(me.take_voice());
        (back.len() >= said.len()).then_some(())
    });
    std::thread::sleep(Duration::from_millis(600));
    back.extend(me.take_voice());
    assert!(back.iter().all(|(from, ..)| *from == mine), "only my bot speaks to me");
    assert_eq!(back.iter().map(|(_, _, f, _)| f.to_vec()).collect::<Vec<_>>(), said, "what I said, in order, once");

    // I leave: my bot goes too; yours stays.
    me_moves.store(true, Ordering::Relaxed);
    eventually("my position thread done", || {
        std::thread::sleep(Duration::from_millis(150));
        (Arc::strong_count(&me) == 1).then_some(())
    });
    Arc::into_inner(me).expect("only here").close();
    eventually("my bot gone", || bot_of(&you, "me").is_none().then_some(()));
    assert_eq!(bot_of(&you, "you"), Some(yours));

    stop.store(true, Ordering::Relaxed);
    host.join().unwrap().unwrap();
    drop(server);
}
