//! locale: dev
//! The bot's thinking, live, in the run's console (`step-videos`, "The bot's
//! thinking, live"). Written to the console itself, so the log a run
//! redirects to a file is untouched. A developer tool, not the game's text.

use std::collections::VecDeque;
use std::io::Write;
use std::sync::Mutex;

static DECISIONS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Note a decision for the readout's scrolling list (the last ten kept).
pub fn note(line: impl Into<String>) {
    if let Ok(mut d) = DECISIONS.lock() {
        d.push_back(line.into());
        while d.len() > 10 {
            d.pop_front();
        }
    }
}

/// Clear the console and draw `lines`, then the decisions.
pub fn draw(lines: &[String]) {
    let Ok(mut con) = std::fs::OpenOptions::new().write(true).open(console_path()) else {
        return;
    };
    let mut s = String::from("\x1b[2J\x1b[H\x1b[1mBOT\x1b[0m\n");
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str("\x1b[1mdecisions\x1b[0m\n");
    if let Ok(d) = DECISIONS.lock() {
        for l in d.iter() {
            s.push_str("  ");
            s.push_str(l);
            s.push('\n');
        }
    }
    let _ = con.write_all(s.as_bytes());
}

fn console_path() -> &'static str {
    if cfg!(windows) { "CONOUT$" } else { "/dev/tty" }
}
