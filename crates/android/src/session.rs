//! One running link to Faderust: packs the captured sound into sealed VBAN
//! packets and listens for Faderust's pause and play commands on the way.

use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use faderust_engine::net::media::{self, Cmd, To};
use faderust_engine::net::mixer;
use faderust_engine::net::pair::CONTROL_PORT;
use faderust_engine::net::{encode, replay, secure, MAX_PACKET_FRAMES, PORT};

/// What the app records: 48 kHz, stereo.
const RATE: u32 = 48_000;
const CHANNELS: usize = 2;
/// How often Faderust is told where commands can reach the phone.
const ANNOUNCE_EVERY: Duration = Duration::from_secs(5);

pub struct Session {
    audio: UdpSocket,
    control: UdpSocket,
    faderust: IpAddr,
    token: String,
    key: [u8; 32],
    pending: Vec<i16>,
    counter: u32,
    announced: Option<Instant>,
    seen: u64,
}

pub fn parse_key(hex: &str) -> Result<[u8; 32], String> {
    secure::from_hex(hex)
        .and_then(|k| k.try_into().ok())
        .ok_or_else(|| "the saved pairing is damaged: pair again".to_string())
}

impl Session {
    pub fn open(faderust: IpAddr, token: String, key: [u8; 32]) -> Result<Session, String> {
        let bind = || UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string());
        let audio = bind()?;
        audio
            .connect(SocketAddr::new(faderust, PORT))
            .map_err(|e| e.to_string())?;
        let control = bind()?;
        control.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(Session {
            audio,
            control,
            faderust,
            token,
            key,
            pending: Vec::new(),
            counter: replay::first_counter(),
            announced: None,
            seen: 0,
        })
    }

    /// Takes interleaved stereo samples and sends every full packet. A lost
    /// packet is a gap, it is not sent again.
    pub fn push(&mut self, samples: &[i16]) {
        self.pending.extend_from_slice(samples);
        let size = MAX_PACKET_FRAMES * CHANNELS;
        while self.pending.len() >= size {
            let packet = encode(
                &self.token,
                self.counter,
                RATE,
                CHANNELS,
                &self.pending[..size],
            )
            .and_then(|p| secure::seal_packet(&self.key, &p));
            if let Some(packet) = packet {
                let _ = self.audio.send(&packet);
            }
            self.counter = replay::next_counter(self.counter);
            self.pending.drain(..size);
        }
    }

    /// Announces the phone when it is time and returns a command that arrived.
    /// Never blocks.
    pub fn poll(&mut self) -> Option<Cmd> {
        if self.announced.is_none_or(|t| t.elapsed() >= ANNOUNCE_EVERY) {
            if let Some(m) = media::listen_message(&self.token, &self.key) {
                let _ = self
                    .control
                    .send_to(m.as_bytes(), (self.faderust, CONTROL_PORT));
            }
            self.announced = Some(Instant::now());
        }
        let mut buf = [0u8; 512];
        loop {
            let (n, from) = match self.control.recv_from(&mut buf) {
                Ok(got) => got,
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => return None,
            };
            // Only Faderust may give commands.
            if from.ip() != self.faderust {
                continue;
            }
            let cmd = std::str::from_utf8(&buf[..n])
                .ok()
                .and_then(media::parse_message)
                .filter(|(token, _)| *token == self.token)
                .and_then(|(_, hex)| media::open(To::Sender, &self.key, hex, &mut self.seen));
            if cmd.is_some() {
                return cmd;
            }
        }
    }
}

/// Asks Faderust to pause or resume what plays on the computer.
pub fn toggle(faderust: IpAddr, token: &str, key: &[u8; 32]) -> Result<(), String> {
    let msg = media::message(To::Faderust, token, key, Cmd::Toggle).ok_or("cannot encrypt")?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket
        .send_to(msg.as_bytes(), (faderust, CONTROL_PORT))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Sends a mixer request and waits for the answer.
pub fn mix(faderust: IpAddr, token: &str, key: &[u8; 32], command: &str) -> Result<String, String> {
    let at = mixer::now_ms();
    let msg = mixer::request(token, key, command, at).ok_or("cannot encrypt")?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket
        .set_read_timeout(Some(Duration::from_secs(1)))
        .map_err(|e| e.to_string())?;
    socket
        .send_to(msg.as_bytes(), (faderust, CONTROL_PORT))
        .map_err(|e| e.to_string())?;
    let mut buf = [0u8; 8192];
    let (n, from) = socket
        .recv_from(&mut buf)
        .map_err(|_| "no answer from Faderust (is it up to date?)".to_string())?;
    std::str::from_utf8(&buf[..n])
        .ok()
        .filter(|_| from.ip() == faderust)
        .and_then(|reply| mixer::open_reply(key, reply, at))
        .ok_or_else(|| "the answer could not be read".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sound_leaves_in_sealed_packets() {
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        // A key made up for this run.
        let key: [u8; 32] = std::array::from_fn(|i| i as u8);
        let mut s = Session::open("127.0.0.1".parse().unwrap(), "tok".into(), key).unwrap();
        s.audio.connect(receiver.local_addr().unwrap()).unwrap();
        s.push(&[7; 300]);
        s.push(&[7; 300]);
        let mut buf = [0u8; 2048];
        let n = receiver.recv(&mut buf).unwrap();
        assert_eq!(&buf[..4], b"VBAN");
        // Header, nonce, 256 stereo frames, tag.
        assert_eq!(n, secure::HEADER + 12 + MAX_PACKET_FRAMES * 4 + 16);
        assert_eq!(s.pending.len(), 600 - MAX_PACKET_FRAMES * CHANNELS);
    }
}
