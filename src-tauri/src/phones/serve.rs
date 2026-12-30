//! The listener: connections in, and bounds on all of them. What a request is answered with is
//! in `answers`.

use std::collections::HashMap;
use std::convert::Infallible;
use std::io;
use std::net::{IpAddr, SocketAddr, TcpListener};
use std::pin::pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::net::TcpStream;
use tokio::runtime::{Builder, Runtime};
use tokio::time::timeout;

use super::Inner;
use super::answers;
use super::door;
use super::linger::{self, Lingering};
use crate::lock;

/// A browser opens six connections to one address. Two phones behind one address do not
/// happen in a house; two pages on one phone do.
const CONNECTIONS_EACH: usize = 16;
const CONNECTIONS: usize = 64;
/// For the headers of a request, and for a connection on which nothing is asked.
const HEADERS_WITHIN: Duration = Duration::from_secs(30);
const HEADER_BYTES: usize = 16 * 1024;
const HEADERS: usize = 64;
/// Whoever has not been let in is done within this: the page itself, and the code.
const STRANGERS_LEAVE_AFTER: Duration = Duration::from_secs(60);
/// Then a connection ends when it has answered what it is at. The page opens another.
const LONGEST: Duration = Duration::from_secs(60 * 60);
const LAST_ANSWER_WITHIN: Duration = Duration::from_secs(5 * 60);
/// When it is turned off, for what is being done with the library at that moment.
const END_WITHIN: Duration = Duration::from_secs(5);

/// Listens for as long as it lives.
pub struct Server {
    runtime: Option<Runtime>,
    pub address: SocketAddr,
}

impl Server {
    /// Takes the first of the `ports` that is free.
    pub fn start(
        listen: IpAddr,
        ports: impl IntoIterator<Item = u16>,
        inner: Arc<Inner>,
    ) -> io::Result<Self> {
        let mut taken = io::Error::from(io::ErrorKind::AddrInUse);
        let mut listener = None;
        for port in ports {
            match TcpListener::bind((listen, port)) {
                Ok(free) => {
                    listener = Some(free);
                    break;
                }
                Err(error) => taken = error,
            }
        }
        let Some(listener) = listener else { return Err(taken) };
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let runtime = Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("phones")
            .enable_io()
            .enable_time()
            .build()?;
        let entered = runtime.enter();
        let listener = tokio::net::TcpListener::from_std(listener)?;
        drop(entered);
        runtime.spawn(super::look_after(inner.clone()));
        runtime.spawn(accept(listener, inner));
        Ok(Self { runtime: Some(runtime), address })
    }
}

impl Drop for Server {
    /// When this returns nobody is listened to any more, and every connection is closed.
    fn drop(&mut self) {
        let Some(runtime) = self.runtime.take() else { return };
        // On a thread of its own: Tauri runs its commands on a runtime too, and on such a
        // thread another one must not be waited for.
        let ending = std::thread::Builder::new()
            .name("phones-end".to_string())
            .spawn(move || runtime.shutdown_timeout(END_WITHIN));
        if let Ok(ending) = ending {
            let _ = ending.join();
        }
    }
}

/// How many connections there are, and from where.
#[derive(Default)]
struct Guests(Mutex<HashMap<IpAddr, usize>>);

/// One connection's place among them, given back when it ends.
struct Seat {
    guests: Arc<Guests>,
    from: IpAddr,
}

impl Guests {
    fn seat(self: &Arc<Self>, from: IpAddr) -> Option<Seat> {
        let mut guests = lock(&self.0);
        let all: usize = guests.values().sum();
        let here = guests.get(&from).copied().unwrap_or(0);
        if all >= CONNECTIONS || here >= CONNECTIONS_EACH {
            return None;
        }
        guests.insert(from, here + 1);
        Some(Seat { guests: self.clone(), from })
    }
}

impl Drop for Seat {
    fn drop(&mut self) {
        let mut guests = lock(&self.guests.0);
        if let Some(here) = guests.get_mut(&self.from) {
            *here -= 1;
            if *here == 0 {
                guests.remove(&self.from);
            }
        }
    }
}

async fn accept(listener: tokio::net::TcpListener, inner: Arc<Inner>) {
    let guests = Arc::new(Guests::default());
    loop {
        let Ok((stream, peer)) = listener.accept().await else {
            // Out of files, most likely. It passes when connections end.
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        };
        // The address they came to, which is one of this computer's own.
        let Ok(own) = stream.local_addr() else { continue };
        if !door::may_knock(peer, own) {
            continue;
        }
        let Some(seat) = guests.seat(peer.ip()) else { continue };
        let inner = inner.clone();
        tokio::spawn(async move {
            serve(stream, own, inner).await;
            drop(seat);
        });
    }
}

async fn serve(stream: TcpStream, own: SocketAddr, inner: Arc<Inner>) {
    // Small answers go out at once and do not wait for more.
    let _ = stream.set_nodelay(true);
    let known = Arc::new(AtomicBool::new(false));
    let service = service_fn(|request| {
        let (inner, known) = (inner.clone(), known.clone());
        async move { Ok::<_, Infallible>(answers::answer(request, own, &inner, &known).await) }
    });
    let connection = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HEADERS_WITHIN)
        .max_header_size(HEADER_BYTES)
        .max_headers(HEADERS)
        .serve_connection(TokioIo::new(Lingering::new(stream, linger::BOUNDS)), service);
    // An error is a phone that has gone, or somebody who does not speak HTTP.
    let mut connection = pin!(connection);
    if timeout(STRANGERS_LEAVE_AFTER, connection.as_mut()).await.is_ok() || !known.load(Ordering::Relaxed) {
        return;
    }
    if timeout(LONGEST, connection.as_mut()).await.is_err() {
        connection.as_mut().graceful_shutdown();
        let _ = timeout(LAST_ANSWER_WITHIN, connection).await;
    }
}
