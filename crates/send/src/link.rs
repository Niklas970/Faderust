//! Finding the computer that runs Faderust and pairing with it.

use std::io::{BufRead, Write};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use faderust_engine::net::pair::{hello, pair_request, parse_here, parse_ok, CONTROL_PORT};

/// How long answers to the search are collected.
const SEARCH: Duration = Duration::from_millis(1500);
const ANSWER: Duration = Duration::from_secs(3);

/// A computer that runs Faderust.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub ip: IpAddr,
    pub name: String,
}

/// Asks the whole network (and `extra`, an address given by hand) who runs
/// Faderust.
pub fn search(extra: Option<IpAddr>) -> Result<Vec<Found>, String> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_millis(200)))
        .map_err(|e| e.to_string())?;
    let msg = hello();
    let _ = socket.send_to(msg.as_bytes(), ("255.255.255.255", CONTROL_PORT));
    if let Some(ip) = extra {
        let _ = socket.send_to(msg.as_bytes(), SocketAddr::new(ip, CONTROL_PORT));
    }
    let mut found: Vec<Found> = Vec::new();
    let mut buf = [0u8; 512];
    let end = Instant::now() + SEARCH;
    while Instant::now() < end {
        let Ok((n, from)) = socket.recv_from(&mut buf) else {
            continue;
        };
        let name = std::str::from_utf8(&buf[..n]).ok().and_then(parse_here);
        if let Some(name) = name {
            let f = Found {
                ip: from.ip(),
                name,
            };
            if !found.contains(&f) {
                found.push(f);
            }
        }
    }
    Ok(found)
}

/// Pairs with `code`; returns the token the sound is sent under.
pub fn pair(ip: IpAddr, code: &str, sender: &str) -> Result<String, String> {
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket
        .set_read_timeout(Some(ANSWER))
        .map_err(|e| e.to_string())?;
    let to = SocketAddr::new(ip, CONTROL_PORT);
    socket
        .send_to(pair_request(code, sender).as_bytes(), to)
        .map_err(|e| e.to_string())?;
    let mut buf = [0u8; 512];
    let (n, _) = socket
        .recv_from(&mut buf)
        .map_err(|_| "no answer: is pairing started in Faderust?".to_string())?;
    std::str::from_utf8(&buf[..n])
        .ok()
        .and_then(parse_ok)
        .map(|(token, _)| token)
        .ok_or_else(|| {
            "wrong code, or pairing is not running (it ends after 2 minutes)".to_string()
        })
}

/// This computer's name, as shown to the Faderust computer.
pub fn own_name() -> String {
    for var in ["HOSTNAME", "COMPUTERNAME", "HOST"] {
        if let Ok(n) = std::env::var(var) {
            if !n.trim().is_empty() {
                return n.trim().to_string();
            }
        }
    }
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "faderust-send".into())
}

fn store_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("faderust-send").join("paired.txt"))
}

/// The pairings saved earlier: (computer name, token).
pub fn saved() -> Vec<(String, String)> {
    let text = store_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    parse_saved(&text)
}

fn parse_saved(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(computer, token)| (computer.to_string(), token.to_string()))
        .collect()
}

/// Remembers a pairing (a newer one for the same computer replaces the old).
pub fn save(computer: &str, token: &str) -> Result<(), String> {
    let path = store_path().ok_or("no home folder to save the pairing in")?;
    let mut all: Vec<(String, String)> = saved();
    all.retain(|(c, _)| c != computer);
    all.push((computer.to_string(), token.to_string()));
    let text: String = all.iter().map(|(c, t)| format!("{c}\t{t}\n")).collect();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

/// Asks for the code on the terminal.
pub fn ask_code(computer: &str) -> Result<String, String> {
    print!("Start pairing in Faderust on \"{computer}\" and enter the 6 digit code: ");
    let _ = std::io::stdout().flush();
    let mut line = String::new();
    std::io::stdin()
        .lock()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    let code = line.trim().to_string();
    if code.is_empty() {
        return Err("no code entered".into());
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_pairings_are_read() {
        let got = parse_saved("Desk PC\tabc123\nbroken line\nOther\tdef456\n");
        assert_eq!(
            got,
            vec![
                ("Desk PC".to_string(), "abc123".to_string()),
                ("Other".to_string(), "def456".to_string())
            ]
        );
    }
}
