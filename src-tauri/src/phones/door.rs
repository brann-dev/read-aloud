//! Who is let in. Everything here is decided from the connection and the request's headers,
//! before any of its body is read.

use std::net::SocketAddr;

use hyper::Method;
use hyper::header::{COOKIE, HOST, HeaderMap, HeaderName, ORIGIN};
use hyper::http::request::Parts;

use super::home::is_home;

/// The name says whose it is: a cookie is sent to every port of the same address.
const NAME: &str = "readaloud_phone";
/// As long as browsers keep one at most. Each time the page is opened it begins anew.
const KEPT_FOR_SECONDS: u32 = 400 * 24 * 60 * 60;

/// Whether whoever connects from `peer` gets an answer at all: somebody in the house, or this
/// computer itself where it only listens to itself, which is for trying it out.
pub fn may_knock(peer: SocketAddr, own: SocketAddr) -> bool {
    let peer = peer.ip().to_canonical();
    if own.ip().is_loopback() { peer.is_loopback() } else { is_home(peer) }
}

/// Whether the request is meant for this computer and comes from its own page. `own` is the
/// address that the connection was made to.
///
/// A page on the internet can have a name that leads to an address in the house, and so speak
/// to this computer as if it were its own. It cannot help naming itself in `Host`. And one that
/// sends something here names itself in `Origin`.
pub fn is_from_our_page(request: &Parts, own: SocketAddr) -> bool {
    let own = own.to_string();
    if only(&request.headers, &HOST) != Some(&*own) {
        return false;
    }
    if request.uri.authority().is_some_and(|authority| authority.as_str() != own) {
        return false;
    }
    let is_ours = |origin: &str| origin.strip_prefix("http://") == Some(&*own);
    match (&request.method, request.headers.contains_key(ORIGIN)) {
        (&Method::GET | &Method::HEAD, false) => true,
        _ => only(&request.headers, &ORIGIN).is_some_and(is_ours),
    }
}

/// The header's value if it is there once.
fn only<'a>(headers: &'a HeaderMap, name: &HeaderName) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?;
    if values.next().is_some() { None } else { value.to_str().ok() }
}

/// The secret that the phone was given when it was let in, if it sends one.
pub fn secret(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .find_map(|pair| pair.trim().strip_prefix(NAME)?.strip_prefix('='))
}

/// The header that gives a phone its secret. The page's own scripts cannot read it, and no
/// other page can have it sent. It cannot be `Secure`: there is no HTTPS inside a house.
pub fn cookie(secret: &str) -> String {
    format!("{NAME}={secret}; Path=/; Max-Age={KEPT_FOR_SECONDS}; HttpOnly; SameSite=Strict")
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::Request;

    const OWN: &str = "192.168.1.20:14350";

    fn own() -> SocketAddr {
        OWN.parse().unwrap()
    }

    fn request(method: &str, uri: &str, headers: &[(&str, &str)]) -> Parts {
        let mut request = Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request.body(()).unwrap().into_parts().0
    }

    #[test]
    fn only_the_house_may_knock_and_this_computer_only_where_it_tries_itself() {
        let trying: SocketAddr = "127.0.0.1:14350".parse().unwrap();
        for (peer, home, itself) in [
            ("192.168.1.7:50000", true, false),
            ("[::ffff:192.168.1.7]:50000", true, false),
            ("8.8.8.8:50000", false, false),
            ("127.0.0.1:50000", false, true),
        ] {
            let peer = peer.parse().unwrap();
            assert_eq!((may_knock(peer, own()), may_knock(peer, trying)), (home, itself), "{peer}");
        }
    }

    #[test]
    fn a_request_must_name_this_computer_by_its_address() {
        let host = |values: &[&str]| {
            let headers: Vec<_> = values.iter().map(|value| ("host", *value)).collect();
            is_from_our_page(&request("GET", "/", &headers), own())
        };
        assert!(host(&[OWN]));
        for wrong in ["", "192.168.1.20", "192.168.1.20:80", "192.168.1.200:14350", "evil.example:14350"] {
            assert!(!host(&[wrong]), "{wrong}");
        }
        assert!(!host(&[]) && !host(&[OWN, "evil.example"]) && !host(&[OWN, OWN]));
        let absolute = |uri| is_from_our_page(&request("GET", uri, &[("host", OWN)]), own());
        assert!(absolute("http://192.168.1.20:14350/"));
        assert!(!absolute("http://evil.example/"));
    }

    #[test]
    fn what_changes_something_must_come_from_our_own_page() {
        let from = |method, origins: &[&str]| {
            let mut headers = vec![("host", OWN)];
            headers.extend(origins.iter().map(|origin| ("origin", *origin)));
            is_from_our_page(&request(method, "/api/remove", &headers), own())
        };
        let ours = "http://192.168.1.20:14350";
        assert!(from("POST", &[ours]) && from("GET", &[ours]) && from("GET", &[]));
        assert!(!from("POST", &[]) && !from("POST", &[ours, ours]));
        for wrong in
            ["null", "", "http://evil.example", "https://192.168.1.20:14350", "http://192.168.1.20:14351"]
        {
            assert!(!from("POST", &[wrong]) && !from("GET", &[wrong]), "{wrong}");
        }
    }

    #[test]
    fn the_secret_is_found_among_other_cookies() {
        let sent = |values: &[&str]| {
            let headers: Vec<_> = values.iter().map(|value| ("cookie", *value)).collect();
            secret(&request("GET", "/", &headers).headers).map(str::to_string)
        };
        assert_eq!(sent(&["readaloud_phone=abc"]).as_deref(), Some("abc"));
        assert_eq!(sent(&["theme=dark; readaloud_phone=abc; x=1"]).as_deref(), Some("abc"));
        assert_eq!(sent(&["theme=dark", "readaloud_phone=abc"]).as_deref(), Some("abc"));
        assert_eq!(sent(&["readaloud_phones=abc; my_readaloud_phone=abc"]), None);
        assert_eq!(sent(&[]), None);
        let given = cookie("abc");
        assert_eq!(sent(&[given.split(';').next().unwrap()]).as_deref(), Some("abc"));
        assert!(given.contains("HttpOnly") && given.contains("SameSite=Strict"));
    }
}
