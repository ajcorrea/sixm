//! The bots: one for each player who joins, standing by them. It greets its
//! player out loud, then says back what they say, and leaves with them.

use larp_net::{Client, Event, Identity, PlayerState, flags};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

const FRAME: Duration = Duration::from_millis(20);
const STATE_EVERY: Duration = Duration::from_millis(200);
/// A player this far from their bot for [`FAR_FOR`] gets it beside them again.
const FAR: f32 = 60.0;
const FAR_FOR: Duration = Duration::from_secs(20);
/// At most this many bots at once.
const MAX_BOTS: usize = 16;
/// The name of the one that watches who comes; it has no body.
pub const HOST: &str = "Echo Bot";
/// Each player's bot is "Echo for <their name>".
const FOR: &str = "Echo for ";

pub struct Options {
    /// Silence after which it says back what it heard.
    pub quiet: Duration,
    /// What it says to its player first, as voice frames.
    pub greeting: Vec<Vec<u8>>,
    /// How long after its player is first seen in the world (moving, or
    /// speaking) it greets them. A game sends where it is from the loading
    /// screen on, so the first state does not mean they can see it yet.
    pub greet_after: Duration,
    /// It greets a player who never moves nor speaks this long after it
    /// stands by them.
    pub greet_anyway: Duration,
}

/// Moving on their own: their ped is in the world, past the loading screen.
fn moving(s: &PlayerState) -> bool {
    let on = flags::WALKING | flags::RUNNING | flags::SPRINTING | flags::JUMPING | flags::IN_VEHICLE;
    s.flags & on != 0 || s.speed > 0.5
}

/// Watches server `addr` and keeps a bot by each player, until `stop`.
pub fn serve(addr: &str, o: &Options, stop: impl Fn() -> bool) -> Result<(), String> {
    let host = Client::connect_build(addr, HOST, Identity::generate().map_err(|e| e.to_string())?, None, Some(larp_net::BUILD))
        .map_err(|e| e.to_string())?;
    let mut bots: BTreeMap<u32, Bot> = BTreeMap::new();
    let mut retry: BTreeMap<u32, Instant> = BTreeMap::new();
    let mut next = Instant::now();
    while !stop() {
        for e in host.events() {
            match &e {
                Event::Refused(_) | Event::Disconnected(_) => return Err(e.to_string()),
                Event::Connected { .. } => println!("echo-bot: {e}"),
                _ => {}
            }
        }
        let now = Instant::now();
        let view = host.view();
        if let Some(me) = view.id {
            // Who left: their bot goes too.
            bots.retain(|owner, bot| {
                let here = view.players.contains_key(owner);
                if !here {
                    println!("echo-bot: {} left; their bot goes", bot.owner_name);
                }
                here
            });
            let ours: Vec<u32> = bots.values().filter_map(|b| b.id).collect();
            for (id, p) in &view.players {
                let bot_like = p.name == HOST || p.name.starts_with(FOR);
                if *id == me || ours.contains(id) || bot_like || bots.contains_key(id) || bots.len() >= MAX_BOTS {
                    continue;
                }
                if retry.get(id).is_some_and(|at| now < *at) {
                    continue;
                }
                let name: String = format!("{FOR}{}", p.name).chars().take(32).collect();
                match Identity::generate().map_err(|e| e.to_string()).and_then(|i| {
                    Client::connect_build(addr, &name, i, None, Some(larp_net::BUILD)).map_err(|e| e.to_string())
                }) {
                    Ok(client) => {
                        println!("echo-bot: {} joined: {name:?} goes to them", p.name);
                        bots.insert(*id, Bot::new(client, *id, p.name.clone()));
                    }
                    Err(e) => {
                        println!("echo-bot: no bot for {}: {e}", p.name);
                        retry.insert(*id, now + Duration::from_secs(30));
                    }
                }
            }
            retry.retain(|id, _| view.players.contains_key(id));
            let mut gone = Vec::new();
            for (owner, bot) in bots.iter_mut() {
                if let Err(e) = bot.step(now, o) {
                    println!("echo-bot: the bot of {} is out ({e}); another in 30 s", bot.owner_name);
                    gone.push(*owner);
                }
            }
            for owner in gone {
                bots.remove(&owner);
                retry.insert(owner, now + Duration::from_secs(30));
            }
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

struct Bot {
    client: Client,
    /// Its own number, once the server gave it one.
    id: Option<u32>,
    owner: u32,
    owner_name: String,
    at: Option<[f32; 3]>,
    heading: f32,
    /// A game makes no one of a model 0: it wears its player's model.
    model: u64,
    ear: crate::echo::Echo,
    joined: bool,
    state_seq: u32,
    voice_seq: u32,
    last_state: Option<Instant>,
    placed_at: Option<Instant>,
    /// When its player was first seen moving or heard.
    seen_at: Option<Instant>,
    greeted: bool,
    far_since: Option<Instant>,
    start: Instant,
}

impl Bot {
    fn new(client: Client, owner: u32, owner_name: String) -> Bot {
        Bot {
            client, id: None, owner, owner_name, at: None, heading: 0.0, model: 0, ear: Default::default(),
            joined: false, state_seq: 0, voice_seq: 0, last_state: None, placed_at: None, seen_at: None, greeted: false,
            far_since: None, start: Instant::now(),
        }
    }

    fn step(&mut self, now: Instant, o: &Options) -> Result<(), String> {
        for e in self.client.events() {
            if let Event::Refused(_) | Event::Disconnected(_) = e {
                return Err(e.to_string());
            }
        }
        let view = self.client.view();
        let Some(me) = view.id else { return Ok(()) };
        self.id = Some(me);
        if !self.joined {
            self.joined = true;
            // The full (Opus) frames, not only their older prefix.
            self.client.emit("sixm:voice:wideband", Vec::new());
        }
        if let Some((s, _)) = view.states.get(&self.owner) {
            if s.model != 0 {
                self.model = s.model;
            }
            if self.seen_at.is_none() && moving(s) {
                self.seen_at = Some(now);
            }
            let far = self.at.is_some_and(|a| ((a[0] - s.pos[0]).powi(2) + (a[1] - s.pos[1]).powi(2)).sqrt() > FAR);
            self.far_since = if far { Some(self.far_since.unwrap_or(now)) } else { None };
            if self.at.is_none() || self.far_since.is_some_and(|t| now.duration_since(t) >= FAR_FOR) {
                let spot = [s.pos[0] + 2.0, s.pos[1], s.pos[2]];
                // Facing them: GTA's heading is degrees from north, anticlockwise.
                self.heading = (-(s.pos[0] - spot[0])).atan2(s.pos[1] - spot[1]).to_degrees();
                if self.at.is_none() {
                    self.placed_at = Some(now);
                }
                println!("echo-bot: by {} at ({:.1}, {:.1}, {:.1})", self.owner_name, spot[0], spot[1], spot[2]);
                self.at = Some(spot);
                self.far_since = None;
            }
        }
        if let Some(pos) = self.at
            && self.last_state.is_none_or(|t| now.duration_since(t) >= STATE_EVERY)
        {
            self.state_seq += 1;
            let time = self.start.elapsed().as_millis() as u32;
            let state = PlayerState { seq: self.state_seq, time, pos, heading: self.heading, health: 200, model: self.model, ..PlayerState::default() };
            self.client.send_state(state);
            self.last_state = Some(now);
        }
        for (from, seq, frame, _) in self.client.take_voice() {
            if from == self.owner {
                self.seen_at.get_or_insert(now);
                self.ear.hear(seq, &frame, now);
            }
        }
        let seen = self.seen_at.is_some_and(|t| now.duration_since(t) >= o.greet_after);
        let waited = self.placed_at.is_some_and(|t| now.duration_since(t) >= o.greet_anyway);
        if !self.greeted && self.placed_at.is_some() && (seen || waited) {
            self.greeted = true;
            println!("echo-bot: greeting {}{}", self.owner_name, if seen { "" } else { " (never saw them move)" });
            self.ear.say(&o.greeting);
        }
        if let Some(frame) = self.ear.tick(now, o.quiet) {
            self.voice_seq += 1;
            self.client.send_voice(self.voice_seq, frame);
        }
        Ok(())
    }
}
