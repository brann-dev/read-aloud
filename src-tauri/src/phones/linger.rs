//! Closing a connection so that the last answer on it arrives.
//!
//! A request is refused by its headers, and its body may still be on the way then, or not even
//! begun. A connection that is closed with something unread in it is not ended but cut off: the
//! other side gets a reset, and on some systems that throws away an answer nobody has read yet.
//! So only our side of it is closed first, which tells the phone that no more will come. What
//! the phone still sends is taken and thrown away until it closes its own side, or until there
//! was enough of it.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::task::{Context, Poll, ready};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;
use tokio::time::{Sleep, sleep};

/// How long and for how much a connection stays when all has been said on it.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub time: Duration,
    pub bytes: usize,
}

/// A browser sends the whole of a file before it looks for an answer. Most documents are smaller
/// than this and get through. A larger one is cut off in the end: it would be read for nothing.
pub const BOUNDS: Bounds = Bounds { time: Duration::from_secs(10), bytes: 16 * 1024 * 1024 };

/// A connection that lingers when it is shut down.
pub struct Lingering {
    stream: TcpStream,
    bounds: Bounds,
    /// Our side is closed, and this is how much longer the other one is waited for.
    closing: Option<Pin<Box<Sleep>>>,
}

impl Lingering {
    pub fn new(stream: TcpStream, bounds: Bounds) -> Self {
        Self { stream, bounds, closing: None }
    }
}

impl AsyncRead for Lingering {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_read(context, into)
    }
}

impl AsyncWrite for Lingering {
    fn poll_write(self: Pin<&mut Self>, context: &mut Context<'_>, bytes: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().stream).poll_write(context, bytes)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        parts: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().stream).poll_write_vectored(context, parts)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_flush(context)
    }

    /// Ready when the connection can be closed. It has to be polled until then: what is not
    /// taken in the meantime is what would cut it off.
    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        let Self { stream, bounds, closing } = self.get_mut();
        let mut stream = Pin::new(stream);
        let time_is_up = match closing {
            Some(time) => time,
            None => {
                ready!(stream.as_mut().poll_shutdown(context))?;
                closing.insert(Box::pin(sleep(bounds.time)))
            }
        };
        if time_is_up.as_mut().poll(context).is_ready() {
            return Poll::Ready(Ok(()));
        }
        let mut thrown_away = [0; 8 * 1024];
        while bounds.bytes > 0 {
            let mut into = ReadBuf::new(&mut thrown_away);
            // After an error there is nobody left to be polite to.
            if ready!(stream.as_mut().poll_read(context, &mut into)).is_err() || into.filled().is_empty() {
                break;
            }
            bounds.bytes = bounds.bytes.saturating_sub(into.filled().len());
        }
        Poll::Ready(Ok(()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream as Phone};

    const PATIENCE: Duration = Duration::from_secs(20);

    /// Both ends of a connection. What the test does with the phone's end may wait.
    fn connection(runtime: &tokio::runtime::Runtime, bounds: Bounds) -> (Lingering, Phone) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let phone = Phone::connect(listener.local_addr().unwrap()).unwrap();
        phone.set_read_timeout(Some(PATIENCE)).unwrap();
        let (stream, _) = listener.accept().unwrap();
        stream.set_nonblocking(true).unwrap();
        let _entered = runtime.enter();
        (Lingering::new(TcpStream::from_std(stream).unwrap(), bounds), phone)
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap()
    }

    /// Says something, shuts the connection down and lets go of it, as a server does.
    async fn answer(mut connection: Lingering) {
        let mut rest: &[u8] = b"no";
        while !rest.is_empty() {
            let written = std::future::poll_fn(|cx| Pin::new(&mut connection).poll_write(cx, rest)).await;
            rest = &rest[written.unwrap()..];
        }
        std::future::poll_fn(|cx| Pin::new(&mut connection).poll_shutdown(cx)).await.unwrap();
    }

    fn ends<T>(runtime: &tokio::runtime::Runtime, task: tokio::task::JoinHandle<T>) -> T {
        runtime.block_on(async { tokio::time::timeout(PATIENCE, task).await }).expect("it ends").unwrap()
    }

    #[test]
    fn whoever_goes_on_sending_still_gets_the_answer_and_a_proper_end() {
        let runtime = runtime();
        let (ours, mut phone) = connection(&runtime, Bounds { time: PATIENCE, bytes: usize::MAX });
        let task = runtime.spawn(answer(ours));
        phone.write_all(&vec![7; 12 * 1024 * 1024]).unwrap();
        let mut said = Vec::new();
        phone.read_to_end(&mut said).unwrap();
        assert_eq!(said, b"no");
        assert!(!task.is_finished(), "it waits for the phone to close");
        drop(phone);
        ends(&runtime, task);
    }

    #[test]
    fn a_phone_that_keeps_still_is_not_waited_for_without_end() {
        let runtime = runtime();
        let (ours, mut phone) =
            connection(&runtime, Bounds { time: Duration::from_millis(50), bytes: usize::MAX });
        ends(&runtime, runtime.spawn(answer(ours)));
        let mut said = Vec::new();
        phone.read_to_end(&mut said).unwrap();
        assert_eq!(said, b"no");
    }

    #[test]
    fn nor_is_one_read_from_that_never_stops() {
        let runtime = runtime();
        let (ours, mut phone) = connection(&runtime, Bounds { time: PATIENCE, bytes: 100_000 });
        let task = runtime.spawn(answer(ours));
        let part = vec![7; 64 * 1024];
        let mut sent = 0_usize;
        while phone.write_all(&part).is_ok() {
            sent += part.len();
            assert!(sent < 256 * 1024 * 1024, "nobody stops it");
        }
        ends(&runtime, task);
    }
}
