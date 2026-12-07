//! SSRF-safe DNS-pinned HTTP target resolution and HMAC-SHA256 webhook signing.

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{OnceLock, RwLock},
    time::{Duration, Instant},
};

use ring::hmac;
use url::Url;

static PINNED_CLIENTS: OnceLock<RwLock<HashMap<(String, u16, bool), (Instant, reqwest::Client)>>> =
    OnceLock::new();
const PINNED_CLIENT_TTL: Duration = Duration::from_secs(300);
const PINNED_CLIENT_MAX: usize = 64;

pub fn sign_webhook_headers(secret: &str, body: &[u8]) -> (String, Option<String>) {
    let ts = chrono::Utc::now().timestamp().to_string();
    let trimmed = secret.trim();
    if trimmed.is_empty() {
        return (ts, None);
    }
    let key = hmac::Key::new(hmac::HMAC_SHA256, trimmed.as_bytes());
    let mut ctx = hmac::Context::with_key(&key);
    ctx.update(ts.as_bytes());
    ctx.update(b".");
    ctx.update(body);
    let sig = ctx.sign();
    (ts, Some(format!("sha256={}", hex::encode(sig.as_ref()))))
}

fn is_metadata_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            v4 == std::net::Ipv4Addr::new(169, 254, 169, 254)
                || v4 == std::net::Ipv4Addr::new(169, 254, 170, 2)
                || v4 == std::net::Ipv4Addr::new(100, 100, 100, 200)
        }
        IpAddr::V6(v6) => {
            let s = v6.segments();
            v6.to_ipv4_mapped()
                .is_some_and(|v4| is_metadata_ip(IpAddr::V4(v4)))
                || (s[0..6] == [0, 0, 0, 0, 0, 0] && s[6] == 0xa9fe && s[7] == 0xa9fe)
                || s == [0xfd00, 0x0ec2, 0, 0, 0, 0, 0, 0x0254]
        }
    }
}

fn is_non_global_v4(v4: std::net::Ipv4Addr) -> bool {
    let o = v4.octets();
    let cgnat = o[0] == 100 && (o[1] & 0b1100_0000) == 64;
    let ietf_proto = o[0] == 192 && o[1] == 0 && o[2] == 0;
    let six_to_four_relay = o[0] == 192 && o[1] == 88 && o[2] == 99;
    let bench = o[0] == 198 && (o[1] == 18 || o[1] == 19);
    let this_net = o[0] == 0;
    this_net
        || v4.is_private()
        || v4.is_loopback()
        || v4.is_link_local()
        || v4.is_broadcast()
        || v4.is_documentation()
        || v4.is_multicast()
        || v4.is_unspecified()
        || cgnat
        || ietf_proto
        || six_to_four_relay
        || bench
        || o[0] >= 240
}

fn is_non_global_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_non_global_v4(v4),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_non_global_v4(mapped);
            }
            let segs = v6.segments();
            let is_ipv4_compat =
                segs[0..6] == [0, 0, 0, 0, 0, 0] && !v6.is_loopback() && !v6.is_unspecified();
            if is_ipv4_compat {
                let mapped = std::net::Ipv4Addr::new(
                    (segs[6] >> 8) as u8,
                    segs[6] as u8,
                    (segs[7] >> 8) as u8,
                    segs[7] as u8,
                );
                return is_non_global_v4(mapped);
            }
            let non_global_unicast = (segs[0] & 0xe000) != 0x2000;
            let unicast_link_local = (segs[0] & 0xffc0) == 0xfe80;
            let site_local = (segs[0] & 0xffc0) == 0xfec0;
            let unique_local = (segs[0] & 0xfe00) == 0xfc00;
            let doc = segs[0] == 0x2001 && segs[1] == 0x0db8;
            // Covers 2001::/23 (Teredo 2001::/32, Benchmarking 2001:2::/48, ORCHIDv2 2001:20::/28, etc.)
            let special_2001 = segs[0] == 0x2001 && segs[1] < 0x0200;
            let doc_3fff = segs[0] == 0x3fff && segs[1] < 0x1000;
            let nat64_well_known = segs[0] == 0x0064
                && segs[1] == 0xff9b
                && segs[2] == 0
                && segs[3] == 0
                && segs[4] == 0
                && segs[5] == 0;
            let nat64_local = segs[0] == 0x0064 && segs[1] == 0xff9b && segs[2] == 0x0001;
            let six_to_four = segs[0] == 0x2002;
            let ipv4_translated = segs[0..4] == [0, 0, 0, 0] && segs[4] == 0xffff && segs[5] == 0;
            let discard = segs[0] == 0x0100 && segs[1] == 0 && segs[2] == 0 && segs[3] == 0;
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || non_global_unicast
                || unicast_link_local
                || site_local
                || unique_local
                || doc
                || special_2001
                || doc_3fff
                || nat64_well_known
                || nat64_local
                || six_to_four
                || ipv4_translated
                || discard
        }
    }
}

fn validate_http_url_syntax(
    raw: &str,
    max_len: usize,
    dev_mode: bool,
) -> Option<(Url, Option<(String, u16)>)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > max_len {
        return None;
    }
    let parsed = Url::parse(trimmed).ok()?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return None;
    }
    let scheme = parsed.scheme();
    if dev_mode {
        if scheme != "https" && scheme != "http" {
            return None;
        }
    } else if scheme != "https" {
        return None;
    }
    if !dev_mode && !matches!(parsed.port(), None | Some(443)) {
        return None;
    }
    let host = parsed.host()?;
    let host_lower = parsed
        .host_str()
        .unwrap_or_default()
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host_lower.is_empty()
        || host_lower == "metadata.google.internal"
        || host_lower == "169.254.169.254"
    {
        return None;
    }
    match host {
        url::Host::Ipv4(v4) => {
            let ip = IpAddr::V4(v4);
            if is_metadata_ip(ip) || (!dev_mode && is_non_global_v4(v4)) {
                return None;
            }
            Some((parsed, None))
        }
        url::Host::Ipv6(v6) => {
            let ip = IpAddr::V6(v6);
            if is_metadata_ip(ip) || (!dev_mode && is_non_global_ip(ip)) {
                return None;
            }
            Some((parsed, None))
        }
        url::Host::Domain(domain) => {
            if domain.ends_with('.') {
                return None;
            }
            let d = domain.to_ascii_lowercase();
            if d == "metadata.google.internal" {
                return None;
            }
            if !dev_mode
                && (d == "localhost"
                    || d.ends_with(".localhost")
                    || d.ends_with(".local")
                    || d.ends_with(".internal")
                    || !d.contains('.'))
            {
                return None;
            }
            let port = parsed.port_or_known_default().unwrap_or(443);
            Some((parsed, Some((d, port))))
        }
    }
}

async fn resolve_domain_addrs(domain: &str, port: u16) -> Option<Vec<SocketAddr>> {
    let addrs = tokio::net::lookup_host((domain, port)).await.ok()?;
    let mut valid = Vec::new();
    for addr in addrs {
        if is_non_global_ip(addr.ip()) {
            return None;
        }
        valid.push(addr);
    }
    if valid.is_empty() {
        return None;
    }
    Some(valid)
}

pub async fn resolve_and_validate_http_target(
    raw: &str,
    max_len: usize,
    dev_mode: bool,
) -> Option<(Url, Option<(String, Vec<SocketAddr>)>)> {
    let (parsed, domain_port) = validate_http_url_syntax(raw, max_len, dev_mode)?;
    let Some((d, port)) = domain_port else {
        return Some((parsed, None));
    };
    if dev_mode {
        return Some((parsed, None));
    }
    let valid = resolve_domain_addrs(&d, port).await?;
    Some((parsed, Some((d, valid))))
}

pub async fn build_pinned_client_with_url(
    raw_url: &str,
    dev_mode: bool,
) -> Option<(String, reqwest::Client)> {
    let (parsed, domain_port) = validate_http_url_syntax(raw_url, 1000, dev_mode)?;
    let target_url = parsed.to_string();
    let Some((domain, port)) = domain_port else {
        return Some((target_url, crate::util::alert_client().clone()));
    };
    if dev_mode {
        let key = (domain, port, true);
        let cache = PINNED_CLIENTS.get_or_init(|| RwLock::new(HashMap::new()));
        if let Ok(guard) = cache.read() {
            if let Some((at, client)) = guard.get(&key) {
                if at.elapsed() < PINNED_CLIENT_TTL {
                    return Some((target_url, client.clone()));
                }
            }
        }
        let client = crate::util::alert_client().clone();
        if let Ok(mut guard) = cache.write() {
            if guard.len() >= PINNED_CLIENT_MAX {
                guard.retain(|_, (at, _)| at.elapsed() < PINNED_CLIENT_TTL);
                if guard.len() >= PINNED_CLIENT_MAX {
                    if let Some(oldest) = guard
                        .iter()
                        .min_by_key(|(_, (at, _))| *at)
                        .map(|(k, _)| k.clone())
                    {
                        guard.remove(&oldest);
                    }
                }
            }
            guard.insert(key, (Instant::now(), client.clone()));
        }
        return Some((target_url, client));
    }

    let key = (domain.clone(), port, false);
    let cache = PINNED_CLIENTS.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(guard) = cache.read() {
        if let Some((at, client)) = guard.get(&key) {
            if at.elapsed() < PINNED_CLIENT_TTL {
                return Some((target_url, client.clone()));
            }
        }
    }

    let addrs = resolve_domain_addrs(&domain, port).await?;
    let client = reqwest::Client::builder()
        .use_rustls_tls()
        .min_tls_version(reqwest::tls::Version::TLS_1_2)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(5))
        .resolve_to_addrs(&domain, &addrs)
        .build()
        .ok()?;
    if let Ok(mut guard) = cache.write() {
        if guard.len() >= PINNED_CLIENT_MAX {
            guard.retain(|_, (at, _)| at.elapsed() < PINNED_CLIENT_TTL);
            if guard.len() >= PINNED_CLIENT_MAX {
                if let Some(oldest) = guard
                    .iter()
                    .min_by_key(|(_, (at, _))| *at)
                    .map(|(k, _)| k.clone())
                {
                    guard.remove(&oldest);
                }
            }
        }
        guard.insert(key, (Instant::now(), client.clone()));
    }
    Some((target_url, client))
}

pub async fn build_pinned_client(raw_url: &str, dev_mode: bool) -> Option<reqwest::Client> {
    build_pinned_client_with_url(raw_url, dev_mode)
        .await
        .map(|(_, c)| c)
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv6Addr};

    use super::is_non_global_ip;

    #[test]
    fn ipv6_non_global_unicast_ranges_blocked() {
        for blocked in [
            "fe00::1",
            "0100::1",
            "fc00::1",
            "fd00::1",
            "4000::1",
            "2001:db8::1",
            "2001::1",
            "2002::1",
            "::1",
        ] {
            let ip: IpAddr = IpAddr::V6(blocked.parse::<Ipv6Addr>().unwrap());
            assert!(is_non_global_ip(ip), "must block {blocked}");
        }
        let global: IpAddr = IpAddr::V6("2606:4700:4700::1111".parse::<Ipv6Addr>().unwrap());
        assert!(!is_non_global_ip(global));
    }
}
