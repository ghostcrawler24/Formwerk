//! The way back of the sign-in in the browser (#419, RFC 8252): a receiver on `127.0.0.1` at a
//! free port waits on a thread of its own for GitHub to send the browser back to
//! `/callback`. Only a way back with the `state` of the sign-in ends it: with `error`
//! refused, with `code` exchanged for the token; anything else gets a page and the receiver
//! waits on. The tab shows a small page with the result. Network only with `std::net`
//! (ADR 0008); the token is never written anywhere but into the result.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use remote_host::{HostError, SignInPoll};

/// The pages of the tab, word for word.
const SIGNED_IN: &str = "Angemeldet bei Formwerk. Du kannst diesen Tab schließen.";
const DENIED: &str = "Die Anmeldung wurde auf GitHub abgelehnt. Du kannst diesen Tab schließen.";
const FOREIGN: &str =
    "Diese Anfrage gehört zu keiner Anmeldung, die in Formwerk läuft. Sie wurde verworfen.";
const EXPIRED: &str = "Die Anmeldung ist abgelaufen. Starte sie in Formwerk neu.";
const NOT_FOUND: &str = "Diese Seite gibt es bei Formwerk nicht.";

/// The path of the way back.
pub(crate) const CALLBACK: &str = "/callback";

/// How long the receiver waits between two looks for a browser.
const ACCEPT_INTERVAL: Duration = Duration::from_millis(20);

/// How long a browser may take to send its request once connected.
const READ_TIME: Duration = Duration::from_secs(5);

/// The longest request the receiver reads; a way back is far shorter.
const MOST_BYTES: usize = 16 * 1024;

/// What the code is exchanged with: GitHub's answer to the code, as [`SignInPoll::Confirmed`]
/// or the kind of failure.
pub(crate) type ExchangeCode = Box<dyn FnOnce(&str) -> Result<SignInPoll, HostError> + Send>;

/// The receiver of the way back of one sign-in. Dropped or [`Receiver::close`]d, it no
/// longer receives and its port is free.
pub(crate) struct Receiver {
    shared: Arc<Shared>,
}

struct Shared {
    /// `None` once the sign-in is over.
    listener: Mutex<Option<TcpListener>>,
    /// How the code is exchanged, once known ([`Receiver::exchange_with`]).
    exchange: Mutex<Option<ExchangeCode>>,
    /// The result of the way back, once it came.
    outcome: Mutex<Option<Result<SignInPoll, HostError>>>,
    deadline: Instant,
}

impl Receiver {
    /// Receives on a free port of `127.0.0.1` until the way back with `state` came, for
    /// `time` at most; the port with it.
    pub(crate) fn open(state: String, time: Duration) -> std::io::Result<(Self, u16)> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let shared = Arc::new(Shared {
            listener: Mutex::new(Some(listener)),
            exchange: Mutex::new(None),
            outcome: Mutex::new(None),
            deadline: Instant::now() + time,
        });
        let receiving = Arc::clone(&shared);
        thread::Builder::new()
            .name("github-sign-in".to_string())
            .spawn(move || receive(&receiving, &state))?;
        Ok((Self { shared }, port))
    }

    /// The code of the way back is exchanged with `exchange`, which knows the port; before
    /// the browser opens GitHub's page.
    pub(crate) fn exchange_with(&self, exchange: ExchangeCode) {
        *lock(&self.shared.exchange) = Some(exchange);
    }

    /// The result of the way back without waiting: `None` while it has not come;
    /// [`SignInPoll::Expired`] once the time is up.
    pub(crate) fn poll(&self) -> Option<Result<SignInPoll, HostError>> {
        if let Some(outcome) = lock(&self.shared.outcome).clone() {
            return Some(outcome);
        }
        if Instant::now() >= self.shared.deadline {
            self.close();
            return Some(Ok(SignInPoll::Expired));
        }
        None
    }

    /// Receives no more: the port is free.
    pub(crate) fn close(&self) {
        lock(&self.shared.listener).take();
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        self.close();
    }
}

/// The thread of the receiver: looks for a browser until the sign-in is over.
fn receive(shared: &Shared, state: &str) {
    loop {
        let accepted = match lock(&shared.listener).as_ref() {
            Some(listener) => listener.accept(),
            None => return,
        };
        match accepted {
            Ok((stream, _)) => {
                if answer(stream, state, shared) {
                    return;
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                if Instant::now() >= shared.deadline {
                    lock(&shared.listener).take();
                    return;
                }
                thread::sleep(ACCEPT_INTERVAL);
            }
            Err(_) => thread::sleep(ACCEPT_INTERVAL),
        }
    }
}

/// Answers the browser on `stream`; if this was the way back, keeps the result of the
/// sign-in in `shared` and is `true`.
fn answer(mut stream: TcpStream, state: &str, shared: &Shared) -> bool {
    let Some(target) = request_target(&mut stream) else {
        return false;
    };
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    if path != CALLBACK {
        respond(&mut stream, 404, NOT_FOUND);
        return false;
    }
    let parameters = parameters(query);
    let parameter = |name: &str| {
        parameters
            .iter()
            .find(|(other, _)| other == name)
            .map(|(_, value)| value.as_str())
    };
    let same_state = parameter("state")
        .is_some_and(|given| constant_time_eq(given.as_bytes(), state.as_bytes()));
    let code = parameter("code").filter(|code| !code.is_empty());
    let error = parameter("error");
    if !same_state || (code.is_none() && error.is_none()) {
        respond(&mut stream, 400, FOREIGN);
        return false;
    }
    // The way back came: the sign-in is over, whatever the result.
    lock(&shared.listener).take();
    let (outcome, page) = match (error, code) {
        (Some("access_denied"), _) => (Ok(SignInPoll::Denied), DENIED.to_string()),
        (Some(error), _) => {
            let failure = HostError::Rejected {
                message: parameter("error_description").unwrap_or(error).to_string(),
            };
            let page = failure.to_string();
            (Err(failure), page)
        }
        (None, Some(code)) => {
            let exchange = lock(&shared.exchange).take();
            let outcome = exchange.map_or(Ok(SignInPoll::Expired), |exchange| exchange(code));
            let page = match &outcome {
                Ok(SignInPoll::Confirmed(_)) => SIGNED_IN.to_string(),
                Ok(_) => EXPIRED.to_string(),
                Err(error) => error.to_string(),
            };
            (outcome, page)
        }
        (None, None) => unreachable!("checked above"),
    };
    // First the result, then the page: once the tab has it, Formwerk has it as well.
    *lock(&shared.outcome) = Some(outcome);
    respond(&mut stream, 200, &page);
    true
}

/// The target of the request on `stream` (`/callback?code=…`); `None` for anything that is
/// not a `GET` of HTTP.
fn request_target(stream: &mut TcpStream) -> Option<String> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(READ_TIME)).ok()?;
    let mut request = Vec::new();
    let mut buffer = [0; 1024];
    while !request.windows(4).any(|end| end == b"\r\n\r\n") && request.len() < MOST_BYTES {
        match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => request.extend_from_slice(&buffer[..read]),
        }
    }
    let request = String::from_utf8_lossy(&request);
    let mut words = request.lines().next()?.split_whitespace();
    (words.next() == Some("GET"))
        .then(|| words.next().map(str::to_string))
        .flatten()
}

/// Sends the tab the page with `message`, closing the connection.
fn respond(stream: &mut TcpStream, status: u16, message: &str) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        _ => "Not Found",
    };
    let page = format!(
        "<!doctype html>\n<html lang=\"de\"><head><meta charset=\"utf-8\"><title>Formwerk</title></head>\
         <body style=\"font-family: system-ui, sans-serif; margin: 3rem\"><p>{}</p></body></html>\n",
        escaped(message)
    );
    let answer = format!(
        "HTTP/1.1 {status} {reason}\r\ncontent-type: text/html; charset=utf-8\r\n\
         content-length: {}\r\ncache-control: no-store\r\nconnection: close\r\n\r\n{page}",
        page.len()
    );
    // A browser that went away gets nothing; the sign-in does not depend on it.
    let _ = stream.write_all(answer.as_bytes());
    let _ = stream.flush();
}

/// The parameters of the query `query`, decoded.
fn parameters(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            (decoded(name), decoded(value))
        })
        .collect()
}

/// `text` with its `%XX` and `+` decoded; a broken escape stays as it is.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escape = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match (bytes[index], escape) {
            (_, Some(byte)) => {
                out.push(byte);
                index += 3;
            }
            (b'+', None) => {
                out.push(b' ');
                index += 1;
            }
            (byte, None) => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `message` for a page of HTML.
fn escaped(message: &str) -> String {
    message
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Whether `given` and `expected` are equal, compared in constant time.
fn constant_time_eq(given: &[u8], expected: &[u8]) -> bool {
    given.len() == expected.len()
        && given
            .iter()
            .zip(expected)
            .fold(0, |difference, (a, b)| difference | (a ^ b))
            == 0
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
