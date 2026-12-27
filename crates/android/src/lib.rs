//! The native part of the Android sender. Searching, pairing and the packet
//! format are the same code the other senders use; the app (in `android/`)
//! records the phone's sound and calls in here.

use std::net::IpAddr;

use jni::objects::{JClass, JShortArray, JString};
use jni::sys::{jint, jlong, jstring};
use jni::JNIEnv;

/// Searching and pairing, the very file faderust-send uses.
#[path = "../../send/src/link.rs"]
#[allow(dead_code)]
mod link;
mod session;

use faderust_engine::net::media::Cmd;
use session::Session;

fn read(env: &mut JNIEnv, s: &JString) -> Result<String, String> {
    env.get_string(s)
        .map(|s| s.into())
        .map_err(|e| e.to_string())
}

fn address(env: &mut JNIEnv, s: &JString) -> Result<IpAddr, String> {
    let text = read(env, s)?;
    text.trim()
        .parse()
        .map_err(|_| format!("\"{text}\" is not an IP address"))
}

/// Hands a text to Java, or throws the error there.
fn answer(env: &mut JNIEnv, result: Result<String, String>) -> jstring {
    let text = result.and_then(|t| env.new_string(t).map_err(|e| e.to_string()));
    match text {
        Ok(s) => s.into_raw(),
        Err(e) => {
            throw(env, &e);
            std::ptr::null_mut()
        }
    }
}

fn throw(env: &mut JNIEnv, message: &str) {
    let _ = env.throw_new("java/io/IOException", message);
}

/// The computers that run Faderust, one `name<TAB>address` per line. `extra`
/// is an address typed by hand, or empty.
#[no_mangle]
pub extern "system" fn Java_io_github_niklas970_faderust_send_Native_search<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    extra: JString<'l>,
) -> jstring {
    let result = read(&mut env, &extra).and_then(|extra| {
        let extra = extra.trim();
        let extra = if extra.is_empty() {
            None
        } else {
            Some(
                extra
                    .parse()
                    .map_err(|_| format!("\"{extra}\" is not an IP address"))?,
            )
        };
        let found = link::search(extra)?;
        Ok(found
            .iter()
            .map(|f| format!("{}\t{}\n", f.name, f.ip))
            .collect())
    });
    answer(&mut env, result)
}

/// Pairs with the six digit code; returns `token<TAB>key`.
#[no_mangle]
pub extern "system" fn Java_io_github_niklas970_faderust_send_Native_pair<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    ip: JString<'l>,
    computer: JString<'l>,
    code: JString<'l>,
    sender: JString<'l>,
) -> jstring {
    let result = (|| {
        let ip = address(&mut env, &ip)?;
        let computer = read(&mut env, &computer)?;
        let code = read(&mut env, &code)?;
        let sender = read(&mut env, &sender)?;
        let (token, key) = link::pair(ip, &computer, code.trim(), &sender)?;
        Ok(format!("{token}\t{key}"))
    })();
    answer(&mut env, result)
}

/// Opens the link; the handle goes to `push` and at last to `close`.
#[no_mangle]
pub extern "system" fn Java_io_github_niklas970_faderust_send_Native_open<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    ip: JString<'l>,
    token: JString<'l>,
    key: JString<'l>,
) -> jlong {
    let result = (|| {
        let ip = address(&mut env, &ip)?;
        let token = read(&mut env, &token)?;
        let key = session::parse_key(&read(&mut env, &key)?)?;
        Session::open(ip, token, key)
    })();
    match result {
        Ok(s) => Box::into_raw(Box::new(s)) as jlong,
        Err(e) => {
            throw(&mut env, &e);
            0
        }
    }
}

/// Sends the first `len` samples. Returns what Faderust asks for: 0 nothing,
/// 1 pause, 2 play, 3 toggle.
///
/// # Safety
/// `handle` comes from `open`, is not closed, and is used by one thread only.
#[no_mangle]
pub unsafe extern "system" fn Java_io_github_niklas970_faderust_send_Native_push<'l>(
    env: JNIEnv<'l>,
    _: JClass<'l>,
    handle: jlong,
    samples: JShortArray<'l>,
    len: jint,
) -> jint {
    let Some(session) = (handle as *mut Session).as_mut() else {
        return 0;
    };
    let mut buf = vec![0i16; usize::try_from(len).unwrap_or(0)];
    if env.get_short_array_region(&samples, 0, &mut buf).is_ok() {
        session.push(&buf);
    }
    match session.poll() {
        None => 0,
        Some(Cmd::Pause) => 1,
        Some(Cmd::Play) => 2,
        Some(Cmd::Toggle) => 3,
    }
}

/// # Safety
/// `handle` comes from `open` and is not used again.
#[no_mangle]
pub unsafe extern "system" fn Java_io_github_niklas970_faderust_send_Native_close<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    handle: jlong,
) {
    if handle != 0 {
        drop(Box::from_raw(handle as *mut Session));
    }
}

/// Asks Faderust to pause or resume what plays on the computer.
#[no_mangle]
pub extern "system" fn Java_io_github_niklas970_faderust_send_Native_toggle<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    ip: JString<'l>,
    token: JString<'l>,
    key: JString<'l>,
) {
    let result = (|| {
        let ip = address(&mut env, &ip)?;
        let token = read(&mut env, &token)?;
        let key = session::parse_key(&read(&mut env, &key)?)?;
        session::toggle(ip, &token, &key)
    })();
    if let Err(e) = result {
        throw(&mut env, &e);
    }
}

/// Sends a mixer command and returns the strips (see `faderust_core::phone`).
#[no_mangle]
pub extern "system" fn Java_io_github_niklas970_faderust_send_Native_mix<'l>(
    mut env: JNIEnv<'l>,
    _: JClass<'l>,
    ip: JString<'l>,
    token: JString<'l>,
    key: JString<'l>,
    command: JString<'l>,
) -> jstring {
    let result = (|| {
        let ip = address(&mut env, &ip)?;
        let token = read(&mut env, &token)?;
        let key = session::parse_key(&read(&mut env, &key)?)?;
        let command = read(&mut env, &command)?;
        session::mix(ip, &token, &key, &command)
    })();
    answer(&mut env, result)
}
