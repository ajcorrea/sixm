//! The echo bot's ear and mouth: it keeps what one player says and, once
//! they stop, says it back, a frame each 20 ms.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The longest stretch it keeps: 15 s of 20 ms frames.
pub const MAX_FRAMES: usize = 750;

#[derive(Default)]
pub struct Echo {
    /// Who it is listening to, and what they said, in their order.
    heard: Option<(u32, Vec<(u32, Vec<u8>)>)>,
    last_heard: Option<Instant>,
    /// What is left to say back.
    saying: VecDeque<Vec<u8>>,
}

impl Echo {
    /// A frame `seq` of player `from`. Ignored while it is talking, or
    /// from another player than the one it listens to.
    pub fn hear(&mut self, from: u32, seq: u32, frame: &[u8], now: Instant) {
        if !self.saying.is_empty() {
            return;
        }
        let (who, frames) = self.heard.get_or_insert_with(|| (from, Vec::new()));
        if *who != from || frames.len() >= MAX_FRAMES {
            return;
        }
        frames.push((seq, frame.to_vec()));
        self.last_heard = Some(now);
    }

    /// Called each 20 ms: the frame to say now, if any. It starts saying
    /// what it heard once the player has been quiet for `quiet`.
    pub fn tick(&mut self, now: Instant, quiet: Duration) -> Option<Vec<u8>> {
        if self.saying.is_empty()
            && self.last_heard.is_some_and(|at| now.duration_since(at) >= quiet)
            && let Some((_, mut frames)) = self.heard.take()
        {
            frames.sort_by_key(|(seq, _)| *seq);
            self.saying = frames.into_iter().map(|(_, f)| f).collect();
            self.last_heard = None;
        }
        self.saying.pop_front()
    }

    /// Whom it heard last, while it keeps what they said.
    pub fn listening_to(&self) -> Option<u32> {
        self.heard.as_ref().map(|(who, _)| *who)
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
        e.hear(7, 2, &[2], t);
        e.hear(7, 1, &[1], t);
        e.hear(9, 1, &[9], t);
        assert_eq!(e.tick(t + Duration::from_millis(100), quiet), None);
        assert_eq!(e.tick(t + quiet, quiet), Some(vec![1]));
        e.hear(7, 3, &[3], t + quiet);
        assert_eq!(e.tick(t + quiet, quiet), Some(vec![2]));
        assert_eq!(e.tick(t + quiet * 3, quiet), None);
    }
}
