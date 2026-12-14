//! The echo bot's ear and mouth: it keeps what one player says and, once
//! they stop, says it back, a frame each 20 ms.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The longest stretch it keeps: 15 s of 20 ms frames.
pub const MAX_FRAMES: usize = 750;

#[derive(Default)]
pub struct Echo {
    /// What its player said, in their order.
    heard: Vec<(u32, Vec<u8>)>,
    last_heard: Option<Instant>,
    /// What is left to say.
    saying: VecDeque<Vec<u8>>,
}

impl Echo {
    /// Frame `seq` of what its player says. Ignored while it is talking.
    pub fn hear(&mut self, seq: u32, frame: &[u8], now: Instant) {
        if !self.saying.is_empty() || self.heard.len() >= MAX_FRAMES {
            return;
        }
        self.heard.push((seq, frame.to_vec()));
        self.last_heard = Some(now);
    }

    /// Says `frames` (its greeting) next, unless it is talking already.
    pub fn say(&mut self, frames: &[Vec<u8>]) {
        if self.saying.is_empty() {
            self.saying.extend(frames.iter().cloned());
        }
    }

    /// Called each 20 ms: the frame to say now, if any. It starts saying
    /// what it heard once the player has been quiet for `quiet`.
    pub fn tick(&mut self, now: Instant, quiet: Duration) -> Option<Vec<u8>> {
        if self.saying.is_empty()
            && !self.heard.is_empty()
            && self.last_heard.is_some_and(|at| now.duration_since(at) >= quiet)
        {
            let mut frames = std::mem::take(&mut self.heard);
            frames.sort_by_key(|(seq, _)| *seq);
            self.saying = frames.into_iter().map(|(_, f)| f).collect();
            self.last_heard = None;
        }
        self.saying.pop_front()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_back_in_order_after_silence() {
        let t = Instant::now();
        let quiet = Duration::from_millis(500);
        let mut e = Echo::default();
        e.hear(2, &[2], t);
        e.hear(1, &[1], t);
        assert_eq!(e.tick(t + Duration::from_millis(100), quiet), None);
        assert_eq!(e.tick(t + quiet, quiet), Some(vec![1]));
        e.hear(3, &[3], t + quiet);
        assert_eq!(e.tick(t + quiet, quiet), Some(vec![2]));
        assert_eq!(e.tick(t + quiet * 3, quiet), None);
    }

    #[test]
    fn greets_first_then_listens() {
        let t = Instant::now();
        let mut e = Echo::default();
        e.say(&[vec![9], vec![8]]);
        e.hear(1, &[1], t);
        assert_eq!(e.tick(t, Duration::ZERO), Some(vec![9]));
        assert_eq!(e.tick(t, Duration::ZERO), Some(vec![8]));
        assert_eq!(e.tick(t, Duration::ZERO), None, "nothing heard while it spoke");
    }
}
