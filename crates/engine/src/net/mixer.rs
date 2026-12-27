//! The mixer from the phone: a paired sender asks for the faders and mutes of
//! Faderust, or moves one.
//!
//! The request is `FDR1 MIX <token> <hex>`, the answer `FDR1 MIXED <token>
//! <hex>`, both sealed with the audio key of the pairing. A request carries
//! its time and is refused when old or not newer than the last one, so a
//! recorded message cannot be played again; the answer carries the same time,
//! so it can only answer that request.

use std::time::{SystemTime, UNIX_EPOCH};

use super::pair::MAGIC;
use super::secure;

const REQUEST_AAD: &[u8] = b"mixer request";
const REPLY_AAD: &[u8] = b"mixer reply";
/// How far a request's time may be from ours.
const WINDOW_MS: u64 = 10_000;

/// The time to put into a request.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn seal(word: &str, aad: &[u8], token: &str, key: &[u8; 32], plain: &str) -> Option<String> {
    let sealed = secure::seal(key, aad, plain.as_bytes())?;
    Some(format!(
        "{MAGIC} {word} {token} {}",
        secure::to_hex(&sealed)
    ))
}

fn open(aad: &[u8], key: &[u8; 32], hex: &str) -> Option<String> {
    let plain = secure::open(key, aad, &secure::from_hex(hex.trim())?)?;
    String::from_utf8(plain).ok()
}

/// Asks for `command` (see `faderust_core::phone`) at time `at`.
pub fn request(token: &str, key: &[u8; 32], command: &str, at: u64) -> Option<String> {
    seal("MIX", REQUEST_AAD, token, key, &format!("{at} {command}"))
}

/// The command of a request and its time. `last` is the time of the newest
/// request accepted for this pairing and is moved forward.
pub fn open_request(key: &[u8; 32], hex: &str, last: &mut u64, now: u64) -> Option<(u64, String)> {
    let plain = open(REQUEST_AAD, key, hex)?;
    let (at, command) = plain.split_once(' ')?;
    let at: u64 = at.parse().ok()?;
    if at.abs_diff(now) > WINDOW_MS || at <= *last {
        return None;
    }
    *last = at;
    Some((at, command.to_string()))
}

/// The answer to the request made at `at`.
pub fn reply(token: &str, key: &[u8; 32], at: u64, state: &str) -> Option<String> {
    seal("MIXED", REPLY_AAD, token, key, &format!("{at}\n{state}"))
}

/// The mixer state from the answer to the request made at `at`.
pub fn open_reply(key: &[u8; 32], msg: &str, at: u64) -> Option<String> {
    let rest = msg
        .trim_end()
        .strip_prefix(MAGIC)?
        .strip_prefix(" MIXED ")?;
    let (_, hex) = rest.split_once(' ')?;
    let plain = open(REPLY_AAD, key, hex)?;
    let (answered, state) = plain.split_once('\n').unwrap_or((&plain, ""));
    (answered.parse() == Ok(at)).then(|| state.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh key for each test: none is written down here.
    fn key() -> [u8; 32] {
        use std::hash::{BuildHasher, RandomState};
        let random = RandomState::new();
        std::array::from_fn(|i| random.hash_one(i) as u8)
    }

    #[test]
    fn a_request_counts_once_and_its_answer_fits_only_it() {
        let key = key();
        let msg = request("tok", &key, "OUT 0 -6", 1_000_000).unwrap();
        let hex = msg.rsplit(' ').next().unwrap();
        let mut last = 0;
        assert_eq!(
            open_request(&key, hex, &mut last, 1_000_100),
            Some((1_000_000, "OUT 0 -6".into()))
        );
        assert_eq!(open_request(&key, hex, &mut last, 1_000_200), None);
        assert_eq!(open_request(&key, hex, &mut 0, 2_000_000), None);
        assert_eq!(open_request(&key.map(|b| !b), hex, &mut 0, 1_000_100), None);

        let answer = reply("tok", &key, 1_000_000, "O\t0").unwrap();
        assert_eq!(open_reply(&key, &answer, 1_000_000), Some("O\t0".into()));
        assert_eq!(open_reply(&key, &answer, 1_000_001), None);
        assert_eq!(open_reply(&key, &msg, 1_000_000), None);
    }
}
