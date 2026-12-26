//! Protection against recorded sound packets being sent again.
//!
//! The packet counter is part of the VBAN header, which the encryption
//! authenticates, so it cannot be changed. A sender marks its counter with
//! [`MARK`] and starts it from the clock, so it keeps rising across restarts;
//! the receiver then takes every number only once. Senders up to 0.8.11 count
//! from 0 without the mark and are still played.

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Set in every counter of a sender whose numbers only ever rise.
const MARK: u32 = 1 << 31;
/// How far a packet may arrive behind the newest one.
const WINDOW: u32 = 64;

/// The counter for the first packet of a stream: the clock in steps of 4 ms,
/// which runs ahead of the about 190 packets a second.
pub fn first_counter() -> u32 {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    MARK | (millis / 4) as u32
}

/// The counter after `counter`; it wraps around below the mark.
pub fn next_counter(counter: u32) -> u32 {
    MARK | counter.wrapping_add(1)
}

struct Seen {
    newest: u32,
    /// Bit `n` is set when `newest - n` was taken.
    taken: u64,
}

/// What has been played, per stream name (the pairing token).
#[derive(Default)]
pub struct Replay(HashMap<String, Seen>);

impl Replay {
    /// Whether the packet with this counter may be played. Only call it for
    /// packets that opened with the stream's key.
    pub fn accept(&mut self, stream: &str, counter: u32) -> bool {
        if counter & MARK == 0 {
            // An old sender, unless this stream has already sent marked numbers.
            return !self.0.contains_key(stream);
        }
        let Some(seen) = self.0.get_mut(stream) else {
            let first = Seen {
                newest: counter,
                taken: 1,
            };
            self.0.insert(stream.to_string(), first);
            return true;
        };
        // Distance on the ring of 2^31 numbers.
        let ahead = counter.wrapping_sub(seen.newest) & !MARK;
        if ahead != 0 && ahead < MARK / 2 {
            seen.taken = if ahead < WINDOW {
                (seen.taken << ahead) | 1
            } else {
                1
            };
            seen.newest = counter;
            return true;
        }
        let behind = seen.newest.wrapping_sub(counter) & !MARK;
        if behind >= WINDOW || seen.taken & (1 << behind) != 0 {
            return false;
        }
        seen.taken |= 1 << behind;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_is_played_once_also_out_of_order() {
        let mut r = Replay::default();
        let n = MARK | 1000;
        assert!(r.accept("a", n));
        assert!(!r.accept("a", n));
        assert!(r.accept("a", n + 2));
        assert!(r.accept("a", n + 1));
        assert!(!r.accept("a", n + 1));
        assert!(r.accept("a", n + 500));
        assert!(!r.accept("a", n + 2), "older than the window");
        assert!(r.accept("b", n), "each stream has its own numbers");
    }

    #[test]
    fn a_restarted_sender_is_heard_and_old_recordings_are_not() {
        let mut r = Replay::default();
        let old = first_counter();
        assert!(r.accept("a", old));
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!(r.accept("a", first_counter()));
        assert!(!r.accept("a", old.wrapping_sub(100) | MARK));
        assert!(!r.accept("a", 5), "unmarked after marked");
    }

    #[test]
    fn old_senders_are_still_played_and_numbers_wrap() {
        let mut r = Replay::default();
        assert!(r.accept("old", 0));
        assert!(r.accept("old", 1));
        assert!(r.accept("old", 0), "it restarted");
        let last = u32::MAX;
        assert!(r.accept("a", last));
        assert_eq!(next_counter(last), MARK);
        assert!(r.accept("a", next_counter(last)));
        assert!(!r.accept("a", last));
    }
}
