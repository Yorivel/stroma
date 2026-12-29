//! How long each step of a piece of work takes, as one line for the log ("12.4 s: read the mods 5.1, ..."): a launch with a
//! large list takes seconds before the game's program starts, and only the steps' times say where.

use std::fmt;
use std::time::{Duration, Instant};

/// The steps of one piece of work so far, each with how long it took.
#[derive(Debug)]
pub struct Steps {
    since: Instant,
    done: Vec<(&'static str, Duration)>,
}

impl Steps {
    /// The first step begins now.
    pub fn begin() -> Self {
        Self { since: Instant::now(), done: Vec::new() }
    }

    /// Work on it goes on now: what came between isn't one of its steps.
    pub fn go_on(&mut self) {
        self.since = Instant::now();
    }

    /// The step `name` ends now, and the next one begins.
    pub fn done(&mut self, name: &'static str) {
        let now = Instant::now();
        self.done.push((name, now - self.since));
        self.since = now;
    }
}

impl fmt::Display for Steps {
    /// Their sum, then each that took long enough to show.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const SHOWN: Duration = Duration::from_millis(10);
        let all: Duration = self.done.iter().map(|(_, took)| *took).sum();
        write!(f, "{:.2} s", all.as_secs_f32())?;
        for (at, (name, took)) in self.done.iter().filter(|(_, took)| *took >= SHOWN).enumerate() {
            write!(f, "{} {name} {:.2}", if at == 0 { ":" } else { "," }, took.as_secs_f32())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sum_and_what_took_long_are_told() {
        let took = |ms| Duration::from_millis(ms);
        let done = vec![("read the mods", took(5100)), ("noted it", took(2)), ("made files", took(900))];
        let steps = Steps { since: Instant::now(), done };
        assert_eq!(steps.to_string(), "6.00 s: read the mods 5.10, made files 0.90");
    }

    #[test]
    fn quick_work_is_only_its_sum() {
        let mut steps = Steps::begin();
        steps.done("nothing much");
        assert!(steps.to_string().ends_with(" s"), "{steps}");
    }
}
