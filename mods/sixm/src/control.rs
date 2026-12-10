//! larp's control file, read by the mod itself: the standalone loader does
//! not read it, so `mod sixm join ...` written there (by `sixm://` links or
//! a launcher) would wait for no one. Lines added after the mod loads are
//! taken: `[<id>] mod sixm <command>`. Only `join` and `disconnect` are
//! run (the file is any program's to write). Where larp reads the file too,
//! a command both see within a few seconds is run once.
//! `LARP_CONTROL` names another file; `no-control.txt` in the mod's data
//! folder turns this off.

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use larp_mod_api::Mod;

const EVERY: Duration = Duration::from_millis(500);
/// A command seen again within this long is the same one.
const SAME: Duration = Duration::from_secs(5);
/// The most of the file read at once.
const MOST: u64 = 64 << 10;

struct State {
    /// How far the file has been read; `None` until the first look.
    at: Option<u64>,
    looked: Option<Instant>,
    /// Commands run lately, and when.
    ran: Vec<(String, Instant)>,
}

static STATE: Mutex<State> = Mutex::new(State { at: None, looked: None, ran: Vec::new() });

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn file() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("LARP_CONTROL") {
        return Some(PathBuf::from(p));
    }
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("larp").join("control.txt"))
}

/// Whether `line` (a `sixm` command) should run now: not when it ran
/// within [`SAME`], from either the file or larp.
pub fn first(line: &str) -> bool {
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut s = state();
    s.ran.retain(|(_, at)| at.elapsed() < SAME);
    if s.ran.iter().any(|(l, _)| *l == line) {
        return false;
    }
    s.ran.push((line, Instant::now()));
    true
}

/// The `sixm` command in a control line, if it is one this runs.
pub fn command_in(line: &str) -> Option<String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let at = words.iter().position(|w| *w == "mod").filter(|&i| i <= 1)?;
    if words.get(at + 1) != Some(&"sixm") {
        return None;
    }
    let rest = &words[at + 2..];
    matches!(rest.first(), Some(&"join" | &"disconnect")).then(|| rest.join(" "))
}

/// The lines added since the last read.
fn new_lines(path: &PathBuf, s: &mut State) -> Vec<String> {
    let Ok(len) = std::fs::metadata(path).map(|md| md.len()) else {
        s.at.get_or_insert(0);
        return Vec::new();
    };
    // At the first look, what is there already is old.
    let at = *s.at.get_or_insert(len);
    if len < at {
        // Emptied or replaced: read it from the start.
        s.at = Some(0);
        return new_lines(path, s);
    }
    if len == at {
        return Vec::new();
    }
    let Ok(mut f) = std::fs::File::open(path) else { return Vec::new() };
    let mut text = String::new();
    if f.seek(SeekFrom::Start(at)).is_err() || f.take(MOST).read_to_string(&mut text).is_err() {
        return Vec::new();
    }
    // Only whole lines; a part written is taken at the next look.
    let Some(end) = text.rfind('\n') else { return Vec::new() };
    s.at = Some(at + end as u64 + 1);
    text[..end].lines().map(str::to_owned).collect()
}

pub fn tick(m: &Mod) {
    let lines = {
        let mut s = state();
        if s.looked.is_some_and(|t| t.elapsed() < EVERY) {
            return;
        }
        s.looked = Some(Instant::now());
        if m.data_dir().join("no-control.txt").exists() {
            return;
        }
        let Some(path) = file() else { return };
        new_lines(&path, &mut s)
    };
    for line in lines {
        let Some(cmd) = command_in(&line) else { continue };
        if !first(&cmd) {
            continue;
        }
        m.log(&format!("control: {cmd}"));
        let said = crate::command(m, &cmd).unwrap_or_else(|e| format!("error: {e}"));
        m.log(&format!("control: {said}"));
    }
}

#[cfg(test)]
mod tests {
    use super::command_in;

    #[test]
    fn only_join_and_disconnect_are_taken() {
        let fp = "ab".repeat(32);
        assert_eq!(command_in(&format!("link1 mod sixm join 127.0.0.1:30121 {fp}")), Some(format!("join 127.0.0.1:30121 {fp}")));
        assert_eq!(command_in("mod sixm disconnect"), Some("disconnect".into()));
        assert_eq!(command_in("x mod sixm spawn"), None);
        assert_eq!(command_in("x mod other join a:1 b"), None);
        assert_eq!(command_in("a b mod sixm join a:1 b"), None);
        assert_eq!(command_in(""), None);
    }
}
