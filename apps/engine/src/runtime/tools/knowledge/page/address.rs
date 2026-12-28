//! Which addresses read_page may open.

// the model gives us a url and our server opens it. think about that for a second: the server
// sits inside our network, so "open http://localhost:8000/admin" would work fine from there. this
// attack has a name, ssrf, and this file is about not falling for it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use reqwest::Url;

use crate::core::types::tools::ToolError;

/// An http or https URL on a default port, or why not.
pub(super) fn parse_url(raw: &str) -> Result<Url, ToolError> {
    let with_scheme = if raw.contains("://") {
        raw.to_owned()
    } else {
        format!("https://{raw}")
    };
    let url = Url::parse(&with_scheme)
        .map_err(|_| ToolError::InvalidArguments(format!("{raw} is not a URL")))?;
    let scheme_ok = matches!(url.scheme(), "http" | "https");
    let port_ok = matches!(url.port_or_known_default(), Some(80 | 443));
    if !scheme_ok || !port_ok || url.host_str().is_none() || !url.username().is_empty() {
        return Err(ToolError::InvalidArguments(format!(
            "{raw} is not a public http or https page"
        )));
    }
    Ok(url)
}

/// One public address the host of url resolves to. Refused when any address is not public.
pub(super) async fn resolve_public(url: &Url) -> Result<SocketAddr, ToolError> {
    let host = url.host_str().unwrap_or_default();
    let port = url.port_or_known_default().unwrap_or(443);
    let addresses: Vec<SocketAddr> = tokio::net::lookup_host((host, port))
        .await
        .map_err(|_| ToolError::Failed(format!("{host} does not resolve")))?
        .collect();
    let all_public = addresses.iter().all(|address| is_public(address.ip()));
    match addresses.first() {
        Some(address) if all_public => Ok(*address),
        _ => Err(ToolError::Failed(format!("{host} is not a public site"))),
    }
}

/// Whether ip is a public internet address.
pub(crate) fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !is_reserved_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => !is_reserved_v4(v4),
            None => !is_reserved_v6(v6),
        },
    }
}

// all the ranges that are not the real internet: home networks, localhost, 100.64 (carrier nat),
// 169.254 (thats where clouds keep their credentials endpoint). if its not on this list its
// public.
/// Whether an IPv4 address belongs to a range nobody on the internet can reach.
fn is_reserved_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        || a == 0
        || a >= 240
        || (a == 100 && (64..128).contains(&b))
        || (a == 192 && b == 0 && c == 0)
        || (a == 198 && (b == 18 || b == 19))
}

/// The same for IPv6: fc00::/7 is private, fe80::/10 is link local, 2001:db8::/32 is for examples.
fn is_reserved_v6(ip: Ipv6Addr) -> bool {
    let [first, second, ..] = ip.segments();
    ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (first & 0xfe00) == 0xfc00
        || (first & 0xffc0) == 0xfe80
        || (first == 0x2001 && second == 0x0db8)
        || first == 0x0064
        || first == 0
}
