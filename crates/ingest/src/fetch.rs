//! Getting the page behind a link: the one thing here that uses the network.
//!
//! A link may come from a phone in the house and not from the person at this computer, and
//! then it must not be a way to reach what only this computer can: its own services, the
//! router's settings page, a cloud machine's store of keys. [`Reach::Public`] refuses such
//! addresses where the connection is made, after the name was looked up, for every redirect
//! again. A check on the link itself would miss a name that leads to 127.0.0.1.

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::Duration;

use ureq::ResponseExt;
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::Url;

use crate::IngestError;
use crate::limits::{FETCH_BYTES, FETCH_REDIRECTS};

/// Which computers a link may lead to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Any, for a link that the person at this computer pasted.
    Anywhere,
    /// Only those on the public internet, for a link from somebody else.
    Public,
}

/// What a server sent.
#[derive(Debug)]
pub struct Answer {
    /// Where it came from in the end, after redirects.
    pub address: Url,
    pub content_type: String,
    pub body: Vec<u8>,
}

/// The whole of a fetch, redirects and all.
const LONGEST: Duration = Duration::from_secs(45);
const LONGEST_CONNECT: Duration = Duration::from_secs(15);

pub fn fetch(address: &str, reach: Reach) -> Result<Answer, IngestError> {
    let failed = |reason: String| IngestError::Unreachable(format!("{address}: {reason}"));
    let url = Url::parse(address.trim()).map_err(|error| failed(error.to_string()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(failed(format!("{} addresses are not fetched", url.scheme())));
    }
    let mut settings = ureq::Agent::config_builder()
        .timeout_global(Some(LONGEST))
        .timeout_connect(Some(LONGEST_CONNECT))
        .max_redirects(FETCH_REDIRECTS)
        .http_status_as_error(false)
        .accept("text/html, application/xhtml+xml, */*;q=0.5")
        // Many sites turn away a program that does not say it is one people read with.
        .user_agent(concat!("Mozilla/5.0 (compatible; ReadAloud/", env!("CARGO_PKG_VERSION"), ")"));
    if reach == Reach::Public {
        // A proxy would connect for us, and to wherever it likes.
        settings = settings.proxy(None);
    }
    let agent = ureq::Agent::with_parts(
        settings.build(),
        DefaultConnector::default(),
        Gate { reach, dns: DefaultResolver::default() },
    );
    let mut answer = agent.get(url.as_str()).call().map_err(|error| failed(error.to_string()))?;
    let status = answer.status();
    if !status.is_success() {
        return Err(failed(format!("the server answered {status}")));
    }
    let address = Url::parse(&answer.get_uri().to_string()).unwrap_or_else(|_| url.clone());
    let content_type = answer
        .headers()
        .get("content-type")
        .map(|value| String::from_utf8_lossy(value.as_bytes()).into_owned())
        .unwrap_or_default();
    let mut body = Vec::new();
    let mut reader = answer.body_mut().as_reader().take(FETCH_BYTES + 1);
    reader.read_to_end(&mut body).map_err(|error| failed(error.to_string()))?;
    if body.len() as u64 > FETCH_BYTES {
        return Err(IngestError::TooLarge(format!("{address} sent more than {FETCH_BYTES} bytes")));
    }
    Ok(Answer { address, content_type, body })
}

/// Looks names up, and lets through only the addresses that may be connected to. What it
/// returns is what the connection is made to: nothing looks the name up a second time.
#[derive(Debug)]
struct Gate {
    reach: Reach,
    dns: DefaultResolver,
}

impl Resolver for Gate {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let found = self.dns.resolve(uri, config, timeout)?;
        if self.reach == Reach::Anywhere {
            return Ok(found);
        }
        let mut allowed = self.empty();
        for address in found.iter().filter(|address| is_public(address.ip())) {
            allowed.push(*address);
        }
        if allowed.is_empty() {
            let refused = format!("{} is not on the public internet", uri.host().unwrap_or_default());
            return Err(ureq::Error::Io(std::io::Error::new(std::io::ErrorKind::PermissionDenied, refused)));
        }
        Ok(allowed)
    }
}

/// True for an address that anybody on the internet could connect to as well. Everything set
/// aside for something else is not: this computer, a home network, a provider's own network,
/// link-local (where cloud machines keep their keys), tests, multicast.
fn is_public(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(address) => is_public_v4(address),
        IpAddr::V6(address) => is_public_v6(address),
    }
}

fn is_public_v4(address: Ipv4Addr) -> bool {
    let [a, b, c, _] = address.octets();
    !(matches!(a, 0 | 10 | 127 | 224..=255)
        || (a == 100 && (64..=127).contains(&b))
        || (a == 169 && b == 254)
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 192 && b == 0 && matches!(c, 0 | 2))
        || (a == 192 && b == 88 && c == 99)
        || (a == 198 && matches!(b, 18 | 19))
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113))
}

fn is_public_v6(address: Ipv6Addr) -> bool {
    let parts = address.segments();
    let v4_in = |high: u16, low: u16| {
        let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
        is_public_v4(Ipv4Addr::new(a, b, c, d))
    };
    match parts {
        // An IPv4 address written as IPv6, or reached through a translator: that one counts.
        [0, 0, 0, 0, 0, 0xffff, high, low] | [0x64, 0xff9b, 0, 0, 0, 0, high, low] => v4_in(high, low),
        [0x2002, high, low, ..] => v4_in(high, low),
        // Public addresses are 2000::/3, less what is set aside in it: Teredo and other
        // protocols (2001:0::/23), documentation (2001:db8::/32, 3fff::/20).
        [0x2001, second, ..] => second >= 0x200 && second != 0xdb8,
        [0x3fff, second, ..] => second >= 0x1000,
        [first, ..] => (0x2000..=0x3fff).contains(&first),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_that_are_not_public_are_told() {
        for address in [
            "127.0.0.1",
            "127.8.8.8",
            "0.0.0.0",
            "10.1.2.3",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.1",
            "169.254.169.254",
            "100.64.0.1",
            "192.0.0.1",
            "198.18.0.1",
            "224.0.0.1",
            "255.255.255.255",
            "::",
            "::1",
            "fe80::1",
            "fc00::1",
            "fd12::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:192.168.1.1",
            "64:ff9b::a00:1",
            "2002:7f00:1::",
            "2001:0:1::",
            "2001:db8::1",
            "::7f00:1",
            "fec0::1",
        ] {
            assert!(!is_public(address.parse().expect("an address")), "{address}");
        }
        for address in [
            "1.1.1.1",
            "172.32.0.1",
            "100.128.0.1",
            "192.0.1.1",
            "2606:4700::1111",
            "::ffff:1.1.1.1",
            "2a00:1450::1",
        ] {
            assert!(is_public(address.parse().expect("an address")), "{address}");
        }
    }
}
