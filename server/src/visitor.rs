//! Who is asking: their address and scheme, and how often they may try something.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Mutex;
use std::time::Instant;

use axum::http::header::{self, HeaderMap};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Visitor {
    pub address: IpAddr,
    pub https: bool,
}

/// The visitor behind a connection from `peer`. Only the trusted proxy may name
/// another, by the last address in `X-Forwarded-For`: the one it added itself.
pub fn visitor(peer: IpAddr, trusted: IpAddr, headers: &HeaderMap) -> Visitor {
    let peer = peer.to_canonical();
    if peer != trusted {
        return Visitor {
            address: peer,
            https: false,
        };
    }
    let last = headers.get_all("x-forwarded-for").iter().next_back();
    let named = last
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.rsplit(',').next())
        .and_then(|v| v.trim().parse().ok());
    let https = headers
        .get("x-forwarded-proto")
        .is_some_and(|v| v.as_bytes() == b"https");
    Visitor {
        address: named.unwrap_or(peer),
        https,
    }
}

/// Whether a page may open the WebSocket: only Smidvi's own, or an app, which sends no
/// Origin. Otherwise any site the person visits could try to talk to their Smidvi.
pub fn same_origin(headers: &HeaderMap) -> bool {
    let mut origins = headers.get_all(header::ORIGIN).iter();
    let Some(origin) = origins.next() else {
        return true;
    };
    if origins.next().is_some() {
        return false;
    }
    let Some(host) = headers.get(header::HOST) else {
        return false;
    };
    let origin = origin.as_bytes();
    let bare = origin
        .strip_prefix(b"https://")
        .or_else(|| origin.strip_prefix(b"http://"));
    origin.is_empty() || bare == Some(host.as_bytes())
}

/// A bucket of tries per address, refilled over time.
pub struct Limiter {
    per_second: f64,
    burst: f64,
    seen: Mutex<HashMap<IpAddr, (f64, Instant)>>,
}

const SEEN_MOST: usize = 50_000;

impl Limiter {
    pub fn new(per_second: f64, burst: f64) -> Limiter {
        Limiter {
            per_second,
            burst,
            seen: Mutex::new(HashMap::new()),
        }
    }

    pub fn allow(&self, who: IpAddr) -> bool {
        self.allow_at(who, Instant::now())
    }

    fn allow_at(&self, who: IpAddr, now: Instant) -> bool {
        // One IPv6 connection has a whole /64, so that counts as one visitor.
        let who = match who {
            IpAddr::V6(a) => IpAddr::V6((u128::from(a) & !u128::from(u64::MAX)).into()),
            v4 => v4,
        };
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if seen.len() >= SEEN_MOST {
            let (rate, burst) = (self.per_second, self.burst);
            seen.retain(|_, (left, at)| {
                *left + now.duration_since(*at).as_secs_f64() * rate < burst
            });
            if seen.len() >= SEEN_MOST {
                return false;
            }
        }
        let full = self.burst + 1.0;
        let (left, at) = seen.entry(who).or_insert((full, now));
        *left = (*left + now.duration_since(*at).as_secs_f64() * self.per_second).min(full);
        *at = now;
        if *left < 1.0 {
            return false;
        }
        *left -= 1.0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn headers(list: &[(&'static str, &str)]) -> HeaderMap {
        let mut h = HeaderMap::new();
        for (k, v) in list {
            h.append(*k, v.parse().unwrap());
        }
        h
    }

    #[test]
    fn only_the_proxy_is_believed() {
        let (proxy, other): (IpAddr, IpAddr) =
            ("10.0.0.1".parse().unwrap(), "10.0.0.2".parse().unwrap());
        let h = headers(&[
            ("x-forwarded-for", "6.6.6.6, 1.2.3.4"),
            ("x-forwarded-proto", "https"),
        ]);
        assert_eq!(
            visitor(proxy, proxy, &h),
            Visitor {
                address: "1.2.3.4".parse().unwrap(),
                https: true
            }
        );
        assert_eq!(
            visitor(other, proxy, &h),
            Visitor {
                address: other,
                https: false
            }
        );
        let mapped: IpAddr = "::ffff:10.0.0.1".parse().unwrap();
        assert!(visitor(mapped, proxy, &h).https);
        assert_eq!(
            visitor(proxy, proxy, &headers(&[("x-forwarded-for", "rubbish")])).address,
            proxy
        );
    }

    #[test]
    fn a_strange_page_is_kept_out() {
        assert!(same_origin(&headers(&[("host", "smidvi.test")])));
        assert!(same_origin(&headers(&[
            ("host", "smidvi.test"),
            ("origin", "https://smidvi.test")
        ])));
        assert!(same_origin(&headers(&[
            ("host", "a:8790"),
            ("origin", "http://a:8790")
        ])));
        for bad in [
            "https://evil.test",
            "null",
            "https://smidvi.test.evil.test",
            "https://smidvi.test/",
            "smidvi.test",
        ] {
            assert!(
                !same_origin(&headers(&[("host", "smidvi.test"), ("origin", bad)])),
                "{bad}"
            );
        }
        assert!(!same_origin(&headers(&[("origin", "https://smidvi.test")])));
        assert!(!same_origin(&headers(&[
            ("host", "a"),
            ("origin", "https://a"),
            ("origin", "https://b")
        ])));
    }

    #[test]
    fn the_bucket_empties_and_refills() {
        let (l, t) = (Limiter::new(10.0, 20.0), Instant::now());
        let (a, b): (IpAddr, IpAddr) = ("1.1.1.1".parse().unwrap(), "2.2.2.2".parse().unwrap());
        assert_eq!((0..50).filter(|_| l.allow_at(a, t)).count(), 21);
        assert!(l.allow_at(b, t));
        assert_eq!(
            (0..50)
                .filter(|_| l.allow_at(a, t + Duration::from_millis(550)))
                .count(),
            5
        );
        let (x, y): (IpAddr, IpAddr) = (
            "2001:db8::1".parse().unwrap(),
            "2001:db8::ffff".parse().unwrap(),
        );
        assert_eq!(
            (0..50)
                .filter(|n| l.allow_at(if n % 2 == 0 { x } else { y }, t))
                .count(),
            21
        );
    }
}
