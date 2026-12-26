//! 本机活动物理局域网 IPv4 地址识别与排序。
//!
//! 自动剔除回环地址、链路本地地址（`169.254.x.x`）、虚拟网卡（WSL / Docker / VMware /
//! VirtualBox / Hyper-V）及常见 VPN / 代理 TUN 网段（Tailscale、Clash Fake-IP 等），
//! 并按常见物理局域网段优先级排序返回全部有效物理地址。

use std::collections::HashSet;
use std::net::Ipv4Addr;

use network_interface::{Addr, NetworkInterface, NetworkInterfaceConfig};

/// 识别出的可用局域网网卡 IPv4 端点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanEndpoint {
    pub interface_name: String,
    pub ip: Ipv4Addr,
}

/// 用于可测试过滤管道的原始网卡候选项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceCandidate {
    pub name: String,
    pub ip: Ipv4Addr,
}

/// 虚拟/代理/容器/隧道网卡常见名称关键词（不区分大小写）。
const VIRTUAL_NAME_KEYWORDS: &[&str] = &[
    "loopback",
    "vethernet",
    "wsl",
    "hyper-v",
    "docker",
    "vmware",
    "vmnet",
    "virtualbox",
    "vbox",
    "tailscale",
    "zerotier",
    "wireguard",
    "clash",
    "mihomo",
    "sing-box",
    "singbox",
    "metacore",
    "wintun",
    "openvpn",
    "nordlynx",
    "radmin",
    "hamachi",
    "anyconnect",
    "fortinet",
    "bluetooth",
    "蓝牙",
    "npcap",
    "teredo",
    "isatap",
    "local area connection*",
    "本地连接*",
    "utun",
    "awdl",
    "llw",
    "bridge",
    "anpi",
    "gif",
    "stf",
    "feth",
    "tun",
    "tap",
    "zt",
    "wg",
    "veth",
    "br-",
    "virbr",
];

/// 物理网卡常见优先名称关键词（作为同网段优先级并列时的排序加权）。
const PHYSICAL_NAME_HINTS: &[&str] = &[
    "wi-fi",
    "wifi",
    "wlan",
    "ethernet",
    "以太网",
    "en0",
    "en1",
    "eth0",
    "eth1",
];

/// 动态查询当前主机所有可用的物理局域网 IPv4 地址（按推荐程度从高到低排序）。
pub fn list_lan_endpoints() -> Vec<LanEndpoint> {
    let Ok(interfaces) = NetworkInterface::show() else {
        return Vec::new();
    };

    let mut candidates = Vec::new();
    for iface in interfaces {
        for addr in iface.addr {
            if let Addr::V4(v4) = addr {
                candidates.push(InterfaceCandidate {
                    name: iface.name.clone(),
                    ip: v4.ip,
                });
            }
        }
    }

    filter_and_sort_candidates(candidates)
}

/// 获取最优先的主局域网 IPv4 地址；无有效局域网连接时返回 `None`。
pub fn primary_lan_ip() -> Option<Ipv4Addr> {
    list_lan_endpoints().into_iter().next().map(|ep| ep.ip)
}

/// 纯函数过滤与优先级排序（便于跨平台单元测试覆盖各种虚拟网卡场景）。
pub fn filter_and_sort_candidates(candidates: Vec<InterfaceCandidate>) -> Vec<LanEndpoint> {
    let mut scored: Vec<(u8, bool, LanEndpoint)> = candidates
        .into_iter()
        .filter(|c| is_usable_lan_ipv4(c.ip) && !is_virtual_interface_name(&c.name))
        .map(|c| {
            let subnet_rank = subnet_priority(c.ip);
            let physical_hint = is_likely_physical_name(&c.name);
            (
                subnet_rank,
                !physical_hint,
                LanEndpoint {
                    interface_name: c.name,
                    ip: c.ip,
                },
            )
        })
        .collect();

    scored.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.cmp(&b.1))
            .then_with(|| a.2.ip.cmp(&b.2.ip))
            .then_with(|| a.2.interface_name.cmp(&b.2.interface_name))
    });

    let mut seen_ips = HashSet::new();
    let mut result = Vec::with_capacity(scored.len());
    for (_, _, endpoint) in scored {
        if seen_ips.insert(endpoint.ip) {
            result.push(endpoint);
        }
    }
    result
}

fn is_usable_lan_ipv4(ip: Ipv4Addr) -> bool {
    if ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
    {
        return false;
    }

    let [a, b, _, _] = ip.octets();
    // 排除 RFC 6598 CGNAT / Tailscale 网段 100.64.0.0/10
    if a == 100 && (64..=127).contains(&b) {
        return false;
    }
    // 排除 RFC 2544 / 代理工具 Fake-IP 常用网段 198.18.0.0/15
    if a == 198 && (18..=19).contains(&b) {
        return false;
    }
    // 排除 Docker 默认桥接网段 172.17.0.0/16
    if a == 172 && b == 17 {
        return false;
    }

    true
}

fn is_virtual_interface_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let raw_lower = name.to_lowercase();

    // macOS 精准前缀规则（如 lo0, ap1）
    if lower == "lo"
        || lower.starts_with("lo0")
        || lower.starts_with("ap") && is_digits(&lower[2..])
    {
        return true;
    }

    for &kw in VIRTUAL_NAME_KEYWORDS {
        if kw == "tun" || kw == "tap" || kw == "zt" || kw == "wg" {
            // 对极短关键词做词界/前缀校验，避免误杀正常网卡名
            if starts_or_token_matches(&lower, kw) {
                return true;
            }
        } else if lower.contains(kw) || raw_lower.contains(kw) {
            return true;
        }
    }
    false
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn starts_or_token_matches(lower: &str, kw: &str) -> bool {
    if let Some(rest) = lower.strip_prefix(kw)
        && (rest.is_empty() || rest.starts_with(|c: char| !c.is_ascii_alphabetic()))
    {
        return true;
    }
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| {
            if let Some(rest) = tok.strip_prefix(kw) {
                rest.is_empty() || rest.bytes().all(|b| b.is_ascii_digit())
            } else {
                false
            }
        })
}

fn is_likely_physical_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    PHYSICAL_NAME_HINTS.iter().any(|hint| lower.contains(hint))
}

fn subnet_priority(ip: Ipv4Addr) -> u8 {
    let [a, b, _, _] = ip.octets();
    match (a, b) {
        (192, 168) => 0,
        (10, _) => 1,
        (172, 16..=31) => 2,
        _ => 3,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(name: &str, ip: &str) -> InterfaceCandidate {
        InterfaceCandidate {
            name: name.to_owned(),
            ip: ip.parse().unwrap(),
        }
    }

    #[test]
    fn filters_loopback_link_local_virtual_and_vpn_interfaces() {
        let input = vec![
            cand("Loopback Pseudo-Interface 1", "127.0.0.1"),
            cand("Ethernet", "169.254.12.34"),
            cand("vEthernet (WSL (Hyper-V firewall))", "172.26.192.1"),
            cand("vEthernet (Default Switch)", "172.24.0.1"),
            cand("VMware Network Adapter VMnet8", "192.168.152.1"),
            cand("VirtualBox Host-Only Ethernet Adapter", "192.168.56.1"),
            cand("Tailscale", "100.100.12.34"),
            cand("Clash Meta", "198.18.0.1"),
            cand("docker0", "172.17.0.1"),
            cand("utun3", "10.8.0.2"),
            cand("awdl0", "10.0.0.5"),
            cand("WLAN", "192.168.31.108"),
            cand("以太网", "10.0.10.22"),
        ];

        let filtered = filter_and_sort_candidates(input);
        let ips: Vec<Ipv4Addr> = filtered.iter().map(|e| e.ip).collect();
        assert_eq!(
            ips,
            vec![
                "192.168.31.108".parse::<Ipv4Addr>().unwrap(),
                "10.0.10.22".parse::<Ipv4Addr>().unwrap(),
            ]
        );
    }

    #[test]
    fn prioritizes_192_168_then_10_and_deduplicates_ips() {
        let input = vec![
            cand("en1", "172.20.10.4"),
            cand("en0", "10.10.1.8"),
            cand("Wi-Fi", "192.168.1.50"),
            cand("Wi-Fi Duplicate", "192.168.1.50"),
        ];

        let filtered = filter_and_sort_candidates(input);
        assert_eq!(filtered.len(), 3);
        assert_eq!(filtered[0].ip, "192.168.1.50".parse::<Ipv4Addr>().unwrap());
        assert_eq!(filtered[1].ip, "10.10.1.8".parse::<Ipv4Addr>().unwrap());
        assert_eq!(filtered[2].ip, "172.20.10.4".parse::<Ipv4Addr>().unwrap());
    }
}
