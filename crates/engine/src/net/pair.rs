//! Pairing the network input with senders on other computers.
//!
//! A control socket on [`CONTROL_PORT`] answers two requests (plain text, UDP):
//! `FDR1 HELLO` (who is there? answered with `FDR1 HERE <computer name>`, so a
//! sender finds the computer without an address) and `FDR1 PAIR <code>
//! <sender name>`. The code is six digits, shown by Faderust for two minutes
//! after "start pairing"; a match answers `FDR1 OK <token> <computer name>` and
//! remembers the sender. The token is the stream name the sender puts into its
//! VBAN packets, and the network input plays nothing else. It is a guard
//! against strangers on the network, not encryption: the sound itself goes
//! over the wire as it is.

use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

/// UDP port of the control socket (the audio uses [`super::PORT`]).
pub const CONTROL_PORT: u16 = 6981;
/// How long a pairing code works.
pub const CODE_SECS: u64 = 120;
/// Wrong codes tried before the code is withdrawn.
const MAX_TRIES: u32 = 5;
const MAGIC: &str = "FDR1";

struct State {
    /// (token, sender name)
    paired: Vec<(String, String)>,
    code: Option<(String, Instant)>,
    tries: u32,
    computer: String,
    error: Option<String>,
}

static STATE: Mutex<State> = Mutex::new(State {
    paired: Vec::new(),
    code: None,
    tries: 0,
    computer: String::new(),
    error: None,
});
/// Counts changes of the paired list, so a window knows when to save it.
static VERSION: AtomicU64 = AtomicU64::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The name senders see for this computer.
pub fn set_computer(name: &str) {
    state().computer = name.chars().filter(|c| !c.is_control()).take(40).collect();
}

/// Restores the paired senders saved earlier.
pub fn load(list: Vec<(String, String)>) {
    state().paired = list;
}

/// The paired senders as (token, name).
pub fn paired() -> Vec<(String, String)> {
    state().paired.clone()
}

pub fn unpair(token: &str) {
    state().paired.retain(|(t, _)| t != token);
    VERSION.fetch_add(1, SeqCst);
}

/// Changes whenever a sender is paired or removed.
pub fn version() -> u64 {
    VERSION.load(SeqCst)
}

/// Whether sound with this stream name may be played.
pub fn allowed(stream: &str) -> bool {
    state().paired.iter().any(|(t, _)| t == stream)
}

/// Why the control socket could not be opened, if it could not.
pub fn error() -> Option<String> {
    state().error.clone()
}

/// The code and the seconds it still works; `None` without a running pairing.
pub fn pairing() -> Option<(String, u64)> {
    let s = state();
    let (code, since) = s.code.as_ref()?;
    let left = CODE_SECS.checked_sub(since.elapsed().as_secs())?;
    (left > 0).then(|| (code.clone(), left))
}

/// Starts pairing: opens the control socket if needed and returns the new code.
pub fn start_pairing() -> Result<String, String> {
    ensure_control()?;
    let code = random_code();
    let mut s = state();
    s.code = Some((code.clone(), Instant::now()));
    s.tries = 0;
    Ok(code)
}

pub fn stop_pairing() {
    state().code = None;
}

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    // Without a random source a fixed value would be guessable: refuse to pair.
    if getrandom::fill(&mut b).is_err() {
        b = [0; N];
    }
    b
}

fn random_code() -> String {
    format!("{:06}", u32::from_le_bytes(random_bytes()) % 1_000_000)
}

fn random_token() -> Option<String> {
    let b: [u8; 6] = random_bytes();
    (b != [0; 6]).then(|| b.iter().map(|x| format!("{x:02x}")).collect())
}

/// The request a sender broadcasts to find computers running Faderust.
pub fn hello() -> String {
    format!("{MAGIC} HELLO")
}

/// The request that pairs with `code`.
pub fn pair_request(code: &str, sender: &str) -> String {
    let sender: String = sender
        .chars()
        .filter(|c| !c.is_control())
        .take(40)
        .collect();
    format!("{MAGIC} PAIR {} {sender}", code.trim())
}

/// The computer's name from a `HERE` answer.
pub fn parse_here(msg: &str) -> Option<String> {
    msg.strip_prefix(MAGIC)?
        .trim_start()
        .strip_prefix("HERE ")
        .map(|n| n.trim().to_string())
}

/// The token and the computer's name from an `OK` answer.
pub fn parse_ok(msg: &str) -> Option<(String, String)> {
    let rest = msg.strip_prefix(MAGIC)?.trim_start().strip_prefix("OK ")?;
    let (token, computer) = rest.split_once(' ')?;
    (!token.is_empty()).then(|| (token.to_string(), computer.trim().to_string()))
}

/// The answer to one request, if there is one.
fn answer(s: &mut State, msg: &str) -> Option<String> {
    let rest = msg.trim().strip_prefix(MAGIC)?.trim_start();
    if rest == "HELLO" {
        return Some(format!("{MAGIC} HERE {}", s.computer));
    }
    let rest = rest.strip_prefix("PAIR ")?;
    let (code, sender) = rest.split_once(' ').unwrap_or((rest, ""));
    let live = s
        .code
        .as_ref()
        .is_some_and(|(_, at)| at.elapsed().as_secs() < CODE_SECS);
    if !live {
        return Some(format!("{MAGIC} NO"));
    }
    if s.code.as_ref().is_some_and(|(c, _)| c == code.trim()) {
        let token = random_token()?;
        let name = sender.trim();
        let name = if name.is_empty() { "?" } else { name };
        s.paired.push((token.clone(), name.to_string()));
        s.code = None;
        VERSION.fetch_add(1, SeqCst);
        return Some(format!("{MAGIC} OK {token} {}", s.computer));
    }
    s.tries += 1;
    if s.tries >= MAX_TRIES {
        s.code = None;
    }
    Some(format!("{MAGIC} NO"))
}

/// Opens the control socket once (it stays for the rest of the run).
pub fn ensure_control() -> Result<(), String> {
    if RUNNING.swap(true, SeqCst) {
        return state().error.clone().map_or(Ok(()), Err);
    }
    let socket = match UdpSocket::bind(("0.0.0.0", CONTROL_PORT)) {
        Ok(s) => s,
        Err(e) => {
            let msg = format!("UDP {CONTROL_PORT}: {e}");
            state().error = Some(msg.clone());
            // The next try may work (port freed).
            RUNNING.store(false, SeqCst);
            return Err(msg);
        }
    };
    state().error = None;
    thread::Builder::new()
        .name("faderust-pair".into())
        .spawn(move || {
            let mut buf = [0u8; 512];
            loop {
                let Ok((n, from)) = socket.recv_from(&mut buf) else {
                    thread::sleep(Duration::from_millis(50));
                    continue;
                };
                let Ok(msg) = std::str::from_utf8(&buf[..n]) else {
                    continue;
                };
                let reply = answer(&mut state(), msg);
                if let Some(r) = reply {
                    let _ = socket.send_to(r.as_bytes(), from);
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(code: Option<&str>) -> State {
        State {
            paired: Vec::new(),
            code: code.map(|c| (c.to_string(), Instant::now())),
            tries: 0,
            computer: "Desk PC".into(),
            error: None,
        }
    }

    #[test]
    fn hello_is_answered_with_the_computer_name() {
        let mut s = fresh(None);
        let r = answer(&mut s, &hello()).unwrap();
        assert_eq!(parse_here(&r).as_deref(), Some("Desk PC"));
    }

    #[test]
    fn the_right_code_pairs_and_is_used_up() {
        let mut s = fresh(Some("123456"));
        let r = answer(&mut s, &pair_request("123456", "Laptop")).unwrap();
        let (token, computer) = parse_ok(&r).unwrap();
        assert_eq!(computer, "Desk PC");
        assert_eq!(s.paired, vec![(token, "Laptop".to_string())]);
        // The code works once.
        let again = answer(&mut s, &pair_request("123456", "Other")).unwrap();
        assert!(parse_ok(&again).is_none());
        assert_eq!(s.paired.len(), 1);
    }

    #[test]
    fn wrong_codes_are_refused_and_run_out() {
        let mut s = fresh(Some("123456"));
        for _ in 0..MAX_TRIES {
            let r = answer(&mut s, &pair_request("000000", "X")).unwrap();
            assert!(parse_ok(&r).is_none());
        }
        // After too many tries even the right code is withdrawn.
        assert!(parse_ok(&answer(&mut s, &pair_request("123456", "X")).unwrap()).is_none());
        assert!(s.paired.is_empty());
    }

    #[test]
    fn without_pairing_nobody_pairs() {
        let mut s = fresh(None);
        let r = answer(&mut s, &pair_request("123456", "X")).unwrap();
        assert!(parse_ok(&r).is_none());
        assert!(answer(&mut s, "something else").is_none());
    }

    #[test]
    fn codes_and_tokens_have_their_shape() {
        let code = random_code();
        assert_eq!(code.len(), 6);
        assert!(code.bytes().all(|b| b.is_ascii_digit()));
        let token = random_token().unwrap();
        assert_eq!(token.len(), 12);
        assert_ne!(token, random_token().unwrap());
    }
}
