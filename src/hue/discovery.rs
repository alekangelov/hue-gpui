use std::collections::{BTreeMap, HashSet};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use futures_util::future::join_all;
use reqwest::Client;
use serde::Deserialize;
use tokio::net::{TcpStream, UdpSocket};
use tokio::sync::Semaphore;

use super::types::DiscoveredBridge;

const MDNS_MULTICAST: Ipv4Addr = Ipv4Addr::new(224, 0, 0, 251);
const MDNS_PORT: u16 = 5353;

const SSDP_MULTICAST: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);
const SSDP_PORT: u16 = 1900;

/// Maximum host addresses to actively probe per interface subnet (covers up to `/22`).
const MAX_HOSTS_PER_SUBNET: u32 = 1022;

/// Maximum concurrent TCP/HTTPS probes during active subnet scanning.
const SUBNET_SCAN_CONCURRENCY: usize = 256;

#[derive(Debug, Deserialize)]
struct HueBridgeConfig {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    bridgeid: Option<String>,
    #[serde(default)]
    modelid: Option<String>,
}

/// Discover Philips Hue Bridges across the entire local network using four parallel methods:
/// 1. Active subnet scan across every active local IPv4 network interface (port 443 + `/api/0/config`)
/// 2. mDNS / DNS-SD query for `_hue._tcp.local.` on `224.0.0.251:5353`
/// 3. SSDP / UPnP `M-SEARCH` on `239.255.255.250:1900`
/// 4. MeetHue cloud N-UPnP fallback (`https://discovery.meethue.com/`)
pub async fn discover_bridges() -> Result<Vec<DiscoveredBridge>> {
    let probe_http = Client::builder()
        .danger_accept_invalid_certs(true)
        .connect_timeout(Duration::from_millis(800))
        .timeout(Duration::from_millis(1800))
        .build()
        .context("failed to create bridge probe client")?;

    let local_interfaces = collect_local_ipv4_interfaces();
    let local_ips: Vec<Ipv4Addr> = local_interfaces.iter().map(|(ip, _)| *ip).collect();

    let (subnet_res, mdns_res, ssdp_res, meethue_res) = tokio::join!(
        discover_via_subnet_scan(&probe_http, &local_interfaces),
        discover_via_mdns(&probe_http, &local_ips),
        discover_via_ssdp(&probe_http, &local_ips),
        discover_via_meethue(&probe_http),
    );

    let mut combined = Vec::new();
    combined.extend(subnet_res);
    combined.extend(mdns_res);
    combined.extend(ssdp_res);
    combined.extend(meethue_res);

    Ok(merge_discovered_bridges(combined))
}

/// Collect all active, non-loopback, non-link-local IPv4 interfaces `(ip, netmask)`.
fn collect_local_ipv4_interfaces() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    let Ok(addrs) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for iface in addrs {
        if iface.is_loopback() {
            continue;
        }
        if let if_addrs::IfAddr::V4(v4) = iface.addr {
            let ip = v4.ip;
            if !is_scannable_local_ip(ip) {
                continue;
            }
            if seen.insert(ip) {
                out.push((ip, v4.netmask));
            }
        }
    }
    out
}

fn is_scannable_local_ip(ip: Ipv4Addr) -> bool {
    !ip.is_loopback()
        && !ip.is_unspecified()
        && !ip.is_link_local()
        && !ip.is_multicast()
        && !ip.is_broadcast()
}

/// Compute all candidate host IPs to scan for a given `(local_ip, netmask)`.
///
/// - For subnets up to `/22` (1022 hosts), scans the entire subnet.
/// - For wider subnets (e.g. `/16` or `/8`), scans the `/24` containing `local_ip`.
fn candidate_hosts_for_subnet(local_ip: Ipv4Addr, netmask: Ipv4Addr) -> Vec<Ipv4Addr> {
    let ip_u32 = u32::from(local_ip);
    let mask_u32 = u32::from(netmask);

    // Fall back to /24 if the OS reported an invalid or overly broad netmask.
    let effective_mask = if mask_u32 == 0 || (!mask_u32) > MAX_HOSTS_PER_SUBNET + 1 {
        0xFFFF_FF00u32
    } else {
        mask_u32
    };

    let network = ip_u32 & effective_mask;
    let broadcast = network | !effective_mask;

    if broadcast <= network + 1 {
        return Vec::new();
    }

    let mut hosts = Vec::with_capacity((broadcast - network - 1) as usize);
    for addr in (network + 1)..broadcast {
        if addr == ip_u32 {
            continue;
        }
        hosts.push(Ipv4Addr::from(addr));
    }
    hosts
}

/// Actively scan all local subnets for Hue Bridges listening on HTTPS port 443.
async fn discover_via_subnet_scan(
    http: &Client,
    interfaces: &[(Ipv4Addr, Ipv4Addr)],
) -> Vec<DiscoveredBridge> {
    let local_ip_set: HashSet<Ipv4Addr> = interfaces.iter().map(|(ip, _)| *ip).collect();
    let mut seen_candidates = HashSet::new();
    let mut candidates = Vec::new();

    for &(ip, mask) in interfaces {
        for host in candidate_hosts_for_subnet(ip, mask) {
            if !local_ip_set.contains(&host) && seen_candidates.insert(host) {
                candidates.push(host);
            }
        }
    }

    if candidates.is_empty() {
        return Vec::new();
    }

    let sem = Arc::new(Semaphore::new(SUBNET_SCAN_CONCURRENCY));
    let futs = candidates.into_iter().map(|ip| {
        let sem = sem.clone();
        let http = http.clone();
        async move {
            let _permit = sem.acquire_owned().await.ok()?;
            // Fast TCP connect check on port 443 before doing a full TLS + HTTP GET.
            let addr = SocketAddr::V4(SocketAddrV4::new(ip, 443));
            let connected =
                tokio::time::timeout(Duration::from_millis(380), TcpStream::connect(addr))
                    .await
                    .ok()?
                    .ok()?;
            drop(connected);

            probe_hue_bridge(&http, ip).await
        }
    });

    join_all(futs).await.into_iter().flatten().collect()
}

/// Probe a single candidate IP via `GET https://<ip>/api/0/config` to confirm it is a Hue Bridge.
async fn probe_hue_bridge(http: &Client, ip: Ipv4Addr) -> Option<DiscoveredBridge> {
    let url = format!("https://{ip}/api/0/config");
    let resp = http.get(&url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }

    let cfg: HueBridgeConfig = resp.json().await.ok()?;
    let bridge_id = cfg.bridgeid?.trim().to_string();
    if bridge_id.is_empty() {
        return None;
    }

    // Extra sanity check: Hue Bridges report a modelid or bridgeid (16 hex chars).
    let looks_like_hue = cfg.modelid.is_some()
        || bridge_id.len() >= 12
        || cfg
            .name
            .as_deref()
            .is_some_and(|n| n.to_ascii_lowercase().contains("hue"));
    if !looks_like_hue {
        return None;
    }

    Some(DiscoveredBridge {
        id: bridge_id.to_uppercase(),
        internal_ip_address: ip.to_string(),
        name: cfg.name.filter(|n| !n.trim().is_empty()),
    })
}

/// Build a standard DNS-SD PTR query packet for `_hue._tcp.local.` (QTYPE=PTR, QCLASS=IN + QU bit).
fn build_mdns_hue_query() -> Vec<u8> {
    let mut pkt = Vec::with_capacity(48);
    // DNS Header: ID=0, Flags=0 (standard query), QDCOUNT=1, AN/NS/AR=0
    pkt.extend_from_slice(&[0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    // QNAME: _hue._tcp.local.
    for label in ["_hue", "_tcp", "local"] {
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0x00); // root label
    // QTYPE = PTR (12)
    pkt.extend_from_slice(&12u16.to_be_bytes());
    // QCLASS = IN (1) with unicast-response bit (0x8001) so bridges reply directly to our ephemeral port
    pkt.extend_from_slice(&0x8001u16.to_be_bytes());
    pkt
}

/// Discover Hue Bridges via mDNS (`_hue._tcp.local.`) across all local IPv4 interfaces.
async fn discover_via_mdns(http: &Client, local_ips: &[Ipv4Addr]) -> Vec<DiscoveredBridge> {
    let query = build_mdns_hue_query();
    let dest = SocketAddr::V4(SocketAddrV4::new(MDNS_MULTICAST, MDNS_PORT));

    let mut bind_ips: Vec<Ipv4Addr> = local_ips.to_vec();
    if bind_ips.is_empty() {
        bind_ips.push(Ipv4Addr::UNSPECIFIED);
    }

    let futs = bind_ips.into_iter().map(|bind_ip| {
        let query = query.clone();
        async move {
            let mut candidate_ips = HashSet::new();
            let Ok(sock) = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(bind_ip, 0))).await
            else {
                return candidate_ips;
            };
            let _ = sock.set_multicast_ttl_v4(255);
            if sock.send_to(&query, dest).await.is_err() {
                return candidate_ips;
            }

            let deadline = tokio::time::Instant::now() + Duration::from_millis(1500);
            let mut buf = [0u8; 2048];
            loop {
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                if remaining.is_zero() {
                    break;
                }
                match tokio::time::timeout(remaining, sock.recv_from(&mut buf)).await {
                    Ok(Ok((len, peer))) => {
                        if let IpAddr::V4(v4) = peer.ip()
                            && is_scannable_local_ip(v4)
                        {
                            // Check if response mentions "hue" (case-insensitive)
                            let payload = &buf[..len];
                            if contains_ascii_case_insensitive(payload, b"hue") {
                                candidate_ips.insert(v4);
                            }
                        }
                    }
                    _ => break,
                }
            }
            candidate_ips
        }
    });

    let all_ips: HashSet<Ipv4Addr> = join_all(futs).await.into_iter().flatten().collect();
    let probes = all_ips
        .into_iter()
        .map(|ip| probe_hue_bridge(http, ip));
    join_all(probes).await.into_iter().flatten().collect()
}

/// Discover Hue Bridges via SSDP / UPnP `M-SEARCH` across all local IPv4 interfaces.
async fn discover_via_ssdp(http: &Client, local_ips: &[Ipv4Addr]) -> Vec<DiscoveredBridge> {
    let request = concat!(
        "M-SEARCH * HTTP/1.1\r\n",
        "HOST: 239.255.255.250:1900\r\n",
        "MAN: \"ssdp:discover\"\r\n",
        "MX: 2\r\n",
        "ST: ssdp:all\r\n",
        "\r\n"
    );
    let dest = SocketAddr::V4(SocketAddrV4::new(SSDP_MULTICAST, SSDP_PORT));

    let mut bind_ips: Vec<Ipv4Addr> = local_ips.to_vec();
    if bind_ips.is_empty() {
        bind_ips.push(Ipv4Addr::UNSPECIFIED);
    }

    let futs = bind_ips.into_iter().map(|bind_ip| async move {
        let mut candidate_ips = HashSet::new();
        let Ok(sock) = UdpSocket::bind(SocketAddr::V4(SocketAddrV4::new(bind_ip, 0))).await else {
            return candidate_ips;
        };
        if sock.send_to(request.as_bytes(), dest).await.is_err() {
            return candidate_ips;
        }

        let deadline = tokio::time::Instant::now() + Duration::from_millis(1600);
        let mut buf = [0u8; 2048];
        loop {
            let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            match tokio::time::timeout(remaining, sock.recv_from(&mut buf)).await {
                Ok(Ok((len, peer))) => {
                    let text = String::from_utf8_lossy(&buf[..len]);
                    if ssdp_response_looks_like_hue(&text)
                        && let IpAddr::V4(v4) = peer.ip()
                        && is_scannable_local_ip(v4)
                    {
                        candidate_ips.insert(v4);
                    }
                }
                _ => break,
            }
        }
        candidate_ips
    });

    let all_ips: HashSet<Ipv4Addr> = join_all(futs).await.into_iter().flatten().collect();
    let probes = all_ips
        .into_iter()
        .map(|ip| probe_hue_bridge(http, ip));
    join_all(probes).await.into_iter().flatten().collect()
}

fn ssdp_response_looks_like_hue(response: &str) -> bool {
    let lower = response.to_ascii_lowercase();
    lower.contains("hue-bridgeid") || lower.contains("ipbridge")
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

/// Fallback cloud discovery via `https://discovery.meethue.com/`.
/// Never fails the overall discovery if rate-limited (HTTP 429) or offline.
async fn discover_via_meethue(probe_http: &Client) -> Vec<DiscoveredBridge> {
    let Ok(http) = Client::builder().timeout(Duration::from_secs(4)).build() else {
        return Vec::new();
    };

    let Ok(resp) = http.get("https://discovery.meethue.com/").send().await else {
        return Vec::new();
    };
    if !resp.status().is_success() {
        return Vec::new();
    }

    let Ok(bridges) = resp.json::<Vec<DiscoveredBridge>>().await else {
        return Vec::new();
    };

    // Enrich cloud-discovered bridges with local `/api/0/config` if reachable.
    let futs = bridges.into_iter().map(|mut b| {
        let probe_http = probe_http.clone();
        async move {
            b.id = b.id.trim().to_uppercase();
            if let Ok(ip) = b.internal_ip_address.trim().parse::<Ipv4Addr>()
                && let Some(verified) = probe_hue_bridge(&probe_http, ip).await
            {
                return verified;
            }
            b
        }
    });

    join_all(futs).await
}

/// Deduplicate bridges by IP address (preferring entries with a verified bridge name)
/// and return them sorted cleanly by IPv4 address.
fn merge_discovered_bridges(bridges: Vec<DiscoveredBridge>) -> Vec<DiscoveredBridge> {
    let mut by_ip: BTreeMap<String, DiscoveredBridge> = BTreeMap::new();

    for mut bridge in bridges {
        bridge.internal_ip_address = bridge.internal_ip_address.trim().to_string();
        bridge.id = bridge.id.trim().to_uppercase();
        if bridge.internal_ip_address.is_empty() {
            continue;
        }

        match by_ip.get(&bridge.internal_ip_address) {
            Some(existing) if existing.name.is_some() && bridge.name.is_none() => {}
            _ => {
                by_ip.insert(bridge.internal_ip_address.clone(), bridge);
            }
        }
    }

    let mut result: Vec<DiscoveredBridge> = by_ip.into_values().collect();
    result.sort_by_key(|b| {
        b.internal_ip_address
            .parse::<Ipv4Addr>()
            .map(u32::from)
            .unwrap_or(u32::MAX)
    });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumerates_slash_24_subnet_excluding_self() {
        let hosts = candidate_hosts_for_subnet(
            Ipv4Addr::new(192, 168, 1, 42),
            Ipv4Addr::new(255, 255, 255, 0),
        );
        assert_eq!(hosts.len(), 253);
        assert!(hosts.contains(&Ipv4Addr::new(192, 168, 1, 1)));
        assert!(hosts.contains(&Ipv4Addr::new(192, 168, 1, 254)));
        assert!(!hosts.contains(&Ipv4Addr::new(192, 168, 1, 42)));
        assert!(!hosts.contains(&Ipv4Addr::new(192, 168, 1, 0)));
        assert!(!hosts.contains(&Ipv4Addr::new(192, 168, 1, 255)));
    }

    #[test]
    fn caps_wide_slash_16_subnet_to_local_slash_24() {
        let hosts = candidate_hosts_for_subnet(
            Ipv4Addr::new(10, 0, 5, 10),
            Ipv4Addr::new(255, 255, 0, 0),
        );
        assert_eq!(hosts.len(), 253);
        assert!(hosts.contains(&Ipv4Addr::new(10, 0, 5, 1)));
        assert!(!hosts.contains(&Ipv4Addr::new(10, 0, 5, 10)));
    }

    #[test]
    fn builds_valid_mdns_ptr_query() {
        let pkt = build_mdns_hue_query();
        assert_eq!(&pkt[4..6], &[0x00, 0x01]); // QDCOUNT = 1
        assert!(contains_ascii_case_insensitive(&pkt, b"_hue"));
        assert!(contains_ascii_case_insensitive(&pkt, b"_tcp"));
        assert!(contains_ascii_case_insensitive(&pkt, b"local"));
    }

    #[test]
    fn detects_hue_ssdp_headers() {
        let resp = "HTTP/1.1 200 OK\r\nSERVER: Linux/3.14.0 UPnP/1.0 IpBridge/1.26.0\r\nhue-bridgeid: 001788FFFE123456\r\n\r\n";
        assert!(ssdp_response_looks_like_hue(resp));
        assert!(!ssdp_response_looks_like_hue(
            "HTTP/1.1 200 OK\r\nSERVER: Sonos/1.0\r\n\r\n"
        ));
    }

    #[test]
    fn merges_and_deduplicates_bridges_by_ip() {
        let merged = merge_discovered_bridges(vec![
            DiscoveredBridge {
                id: "001788fffe000001".into(),
                internal_ip_address: "192.168.1.50".into(),
                name: None,
            },
            DiscoveredBridge {
                id: "001788FFFE000001".into(),
                internal_ip_address: "192.168.1.50".into(),
                name: Some("Philips hue".into()),
            },
            DiscoveredBridge {
                id: "001788fffe000002".into(),
                internal_ip_address: "192.168.1.12".into(),
                name: Some("Studio Bridge".into()),
            },
        ]);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].internal_ip_address, "192.168.1.12");
        assert_eq!(merged[1].internal_ip_address, "192.168.1.50");
        assert_eq!(merged[1].name.as_deref(), Some("Philips hue"));
    }
}
