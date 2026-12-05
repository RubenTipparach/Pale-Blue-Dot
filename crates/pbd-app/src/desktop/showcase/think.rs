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

/// Let the console read the clear-and-home codes rather than print them
/// (the owner saw them raw, and the readout scrolled).
#[cfg(windows)]
fn vt_on(con: &std::fs::File) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Console::{
        ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, SetConsoleMode,
    };
    let h = con.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE;
    let mut mode = 0u32;
    // SAFETY: a console handle we opened, alive for the call.
    unsafe {
        if GetConsoleMode(h, &mut mode) != 0 {
            SetConsoleMode(
                h,
                mode | ENABLE_PROCESSED_OUTPUT | ENABLE_VIRTUAL_TERMINAL_PROCESSING,
            );
        }
    }
}

#[cfg(not(windows))]
fn vt_on(_con: &std::fs::File) {}

/// An act in plain words: its name split into words, without its numbers.
pub fn plain(act: &impl std::fmt::Debug) -> String {
    let raw = format!("{act:?}");
    let name = raw.split(['(', ' ', '{']).next().unwrap_or("");
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push(' ');
        }
        out.push(c.to_ascii_lowercase());
    }
    match out.as_str() {
        "site" => "building the site's pieces".into(),
        "basin" => "digging out the basin".into(),
        "fell" => "chopping down a tree".into(),
        "deposit" => "putting goods in the supply crate".into(),
        "wait" => "waiting".into(),
        _ => out,
    }
}

/// Note a piece built at a site.
pub fn built(class: &impl std::fmt::Debug) {
    note(format!("built a {} piece", plain(class)));
}
