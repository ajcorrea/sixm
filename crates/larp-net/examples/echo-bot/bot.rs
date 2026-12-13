//! The bot's loop: be there, listen, say it back.

use larp_net::{Client, Event, PlayerState};
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(20);
const STATE_EVERY: Duration = Duration::from_millis(200);

/// Runs the bot on `client` until it is let go or `stop` says so.
pub fn serve(client: &Client, mut at: Option<[f32; 3]>, quiet: Duration, stop: impl Fn() -> bool) -> Result<(), String> {
    let start = Instant::now();
    let mut ear = crate::echo::Echo::default();
    let (mut joined, mut state_seq, mut voice_seq) = (false, 0u32, 0u32);
    let (mut heading, mut last_state, mut talking) = (0.0f32, None::<Instant>, false);
    // A game makes no one of a model 0: it wears the first player's model.
    let mut model = 0u64;
    let mut next = Instant::now();
    while !stop() {
        for e in client.events() {
            match &e {
                Event::Refused(_) | Event::Disconnected(_) => return Err(e.to_string()),
                Event::Connected { .. } | Event::Joined(_) | Event::Left(_) | Event::Notice(_) => println!("echo-bot: {e}"),
                _ => {}
            }
        }
        let now = Instant::now();
        let view = client.view();
        let Some(me) = view.id else {
            next = now + FRAME;
            std::thread::sleep(FRAME);
            continue;
        };
        if !joined {
            joined = true;
            // The full (Opus) frames, not only their older prefix.
            client.emit("sixm:voice:wideband", Vec::new());
        }
        if model == 0
            && let Some((s, _)) = view.states.iter().filter(|(id, _)| **id != me).map(|(_, s)| s).find(|(s, _)| s.model != 0)
        {
            model = s.model;
            println!("echo-bot: wearing model {model:016x}");
        }
        if at.is_none()
            && let Some((&who, (s, _))) = view.states.iter().find(|(id, _)| **id != me)
        {
            let spot = [s.pos[0] + 2.0, s.pos[1], s.pos[2]];
            // Facing them: GTA's heading is degrees from north, anticlockwise.
            heading = (-(s.pos[0] - spot[0])).atan2(s.pos[1] - spot[1]).to_degrees();
            let whom = view.players.get(&who).map_or("?", |p| p.name.as_str());
            println!("echo-bot: standing 2 m from {whom} at ({:.1}, {:.1}, {:.1}); talk to me", spot[0], spot[1], spot[2]);
            at = Some(spot);
        }
        if let Some(pos) = at
            && last_state.is_none_or(|t| now.duration_since(t) >= STATE_EVERY)
        {
            state_seq += 1;
            let time = start.elapsed().as_millis() as u32;
            client.send_state(PlayerState { seq: state_seq, time, pos, heading, health: 200, model, ..PlayerState::default() });
            last_state = Some(now);
        }
        for (from, seq, frame, _) in client.take_voice() {
            if ear.listening_to().is_none() {
                let whom = view.players.get(&from).map_or("?", |p| p.name.as_str());
                println!("echo-bot: hearing {whom}");
            }
            ear.hear(from, seq, &frame, now);
        }
        match ear.tick(now, quiet) {
            Some(frame) => {
                if !talking {
                    println!("echo-bot: saying it back");
                }
                talking = true;
                voice_seq += 1;
                client.send_voice(voice_seq, frame);
            }
            None => talking = false,
        }
        next += FRAME;
        let now = Instant::now();
        if next > now {
            std::thread::sleep(next - now);
        } else {
            next = now;
        }
    }
    Ok(())
}
