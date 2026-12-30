//! What phones are told without having asked, over one long answer each (server-sent events).

use std::convert::Infallible;
use std::sync::Mutex;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::channel::Channel;
use serde::Serialize;
use tokio::sync::mpsc;

use super::remembered::PhoneId;
use crate::lock;

/// Something is sent this often at least, so that both sides notice when the other has gone.
const SIGN_OF_LIFE: Duration = Duration::from_secs(20);
/// A phone that is this many messages behind has gone, or sleeps. Its page asks for everything
/// anew when it comes back.
const BEHIND: usize = 32;

#[derive(Default)]
pub struct News {
    listeners: Mutex<Vec<(PhoneId, mpsc::Sender<Bytes>)>>,
}

impl News {
    /// A new listener, who is told `first` before anything else. To be called on the server's
    /// runtime.
    pub fn listen(&self, phone: PhoneId, first: impl FnOnce() -> Vec<Bytes>) -> Channel<Bytes, Infallible> {
        let (sender, mut inbox) = mpsc::channel::<Bytes>(BEHIND);
        lock(&self.listeners).push((phone, sender));
        // After it is on the list: what changes in between is told twice and not missed.
        let first = first();
        let (mut body, answer) = Channel::new(1);
        tokio::spawn(async move {
            for message in first {
                if body.send_data(message).await.is_err() {
                    return;
                }
            }
            loop {
                let message = match tokio::time::timeout(SIGN_OF_LIFE, inbox.recv()).await {
                    Ok(Some(message)) => message,
                    Ok(None) => return,
                    // A line that begins with a colon says nothing.
                    Err(_) => Bytes::from_static(b":\n\n"),
                };
                if body.send_data(message).await.is_err() {
                    return;
                }
            }
        });
        answer
    }

    /// Tells every phone but `except`.
    pub fn tell(&self, name: &str, value: &impl Serialize, except: Option<PhoneId>) {
        let mut listeners = lock(&self.listeners);
        if listeners.is_empty() {
            return;
        }
        let message = message(name, value);
        listeners.retain(|(phone, sender)| {
            if Some(*phone) == except {
                !sender.is_closed()
            } else {
                sender.try_send(message.clone()).is_ok()
            }
        });
    }

    /// Ends what this phone is told.
    pub fn leave(&self, phone: PhoneId) {
        lock(&self.listeners).retain(|(listener, _)| *listener != phone);
    }

    pub fn leave_all(&self) {
        lock(&self.listeners).clear();
    }
}

/// JSON has no line breaks in it, so one line holds any value.
pub fn message(name: &str, value: &impl Serialize) -> Bytes {
    // What is told here are plain structures: they can always be written.
    let value = serde_json::to_string(value).unwrap_or_default();
    Bytes::from(format!("event: {name}\ndata: {value}\n\n"))
}
