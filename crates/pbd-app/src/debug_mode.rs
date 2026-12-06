//! Debug mode (`debug-mode`): a build with the `fast` profile is a debug
//! build, and in one every build cost is free. `build.rs` sets the
//! `pbd_fast` cfg when the crate is compiled into a `target/.../fast/`
//! directory (the profile inherits `release`, so `debug_assertions` and
//! `PROFILE` cannot tell the two apart). `--debug` turns it on in any build
//! and `--no-debug` off in a fast one.
//!
//! Free means the pack, a supply crate or a ship's bill is never drawn on:
//! having always succeeds and paying takes nothing, so a save never records
//! stock the player did not have.

use std::sync::atomic::{AtomicBool, Ordering};

/// What a build cost shows as held in debug mode.
pub const STOCK: u32 = 99;

/// Whether this build was compiled with the `fast` profile.
pub const COMPILED: bool = cfg!(pbd_fast);

/// Off until `init` runs in `main`, so tests (even in a fast build) are not
/// in debug mode.
static ON: AtomicBool = AtomicBool::new(false);

/// Debug mode from the command line over the build's own default: the last
/// of `--debug` and `--no-debug` wins.
pub fn resolve(args: &[String], compiled: bool) -> bool {
    args.iter().fold(compiled, |on, a| match a.as_str() {
        "--debug" => true,
        "--no-debug" => false,
        _ => on,
    })
}

/// Set debug mode for this run from its arguments. Called once at start.
pub fn init(args: &[String]) {
    ON.store(resolve(args, COMPILED), Ordering::Relaxed);
}

/// Whether build costs are free in this run.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// What a build panel shows as held: `real`, or [`STOCK`] in debug mode.
pub fn shown(real: u32) -> u32 {
    if on() { STOCK } else { real }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_build_decides_and_the_flags_override() {
        assert!(resolve(&args(&[]), true), "a fast build is debug");
        assert!(!resolve(&args(&[]), false), "a release build is not");
        assert!(resolve(&args(&["--debug"]), false));
        assert!(!resolve(&args(&["--no-debug"]), true));
        assert!(resolve(&args(&["--no-debug", "--debug"]), true));
    }
}
