use std::net::{IpAddr, SocketAddr};

use serde::Deserialize;

pub const TABLE: &str = "nessa_runner";
pub const DECIDED_MARK: u32 = 0x7481;
pub const MODEL_PORT: u16 = 7480;
pub const PROXY_PORT: u16 = 7481;

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd)]
#[serde(deny_unknown_fields)]
pub struct EgressRule {
    pub host: String,
    pub port: u16,
}

pub fn egress_rules(value: &str) -> Result<Vec<EgressRule>, serde_json::Error> {
    let mut rules: Vec<EgressRule> = serde_json::from_str(value)?;
    rules.sort();
    rules.dedup();
    Ok(rules)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ruleset {
    pub turn_uids: (u32, u32),
    pub runner_uid: u32,
    pub runner_targets: Option<Vec<SocketAddr>>,
}

fn elements(targets: &[SocketAddr], v4: bool) -> String {
    let mut items: Vec<String> = targets
        .iter()
        .filter(|target| target.is_ipv4() == v4)
        .map(|target| match target.ip() {
            IpAddr::V4(ip) => format!("{ip} . {}", target.port()),
            IpAddr::V6(ip) => format!("{ip} . {}", target.port()),
        })
        .collect();
    items.sort();
    items.dedup();
    if items.is_empty() {
        String::new()
    } else {
        format!(" elements = {{ {} }};", items.join(", "))
    }
}

impl Ruleset {
    pub fn render(&self) -> String {
        let (first, last) = self.turn_uids;
        let runner = self.runner_uid;
        let mut text = format!(
            "table inet {TABLE} {{}}\ndelete table inet {TABLE}\ntable inet {TABLE} {{\n\
             \x20 set runner_v4 {{ type ipv4_addr . inet_service;{v4} }}\n\
             \x20 set runner_v6 {{ type ipv6_addr . inet_service;{v6} }}\n\
             \x20 chain output {{\n\
             \x20   type filter hook output priority 0; policy accept;\n\
             \x20   meta skuid {first}-{last} oif lo ip daddr 127.0.0.1 tcp dport {{ {MODEL_PORT}, {PROXY_PORT} }} accept\n\
             \x20   meta skuid {first}-{last} meta l4proto tcp reject with tcp reset\n\
             \x20   meta skuid {first}-{last} meta l4proto udp drop\n",
            v4 = elements(self.runner_targets.as_deref().unwrap_or(&[]), true),
            v6 = elements(self.runner_targets.as_deref().unwrap_or(&[]), false),
        );
        if self.runner_targets.is_some() {
            text.push_str(&format!(
                "\x20   meta skuid {runner} oif lo ip daddr 127.0.0.0/8 accept\n\
                 \x20   meta skuid {runner} oif lo ip6 daddr ::1 accept\n\
                 \x20   meta skuid {runner} ct state established,related accept\n\
                 \x20   meta skuid {runner} meta mark {DECIDED_MARK:#x} accept\n\
                 \x20   meta skuid {runner} meta l4proto {{ tcp, udp }} th dport 53 accept\n\
                 \x20   meta skuid {runner} ip daddr . tcp dport @runner_v4 accept\n\
                 \x20   meta skuid {runner} ip6 daddr . tcp dport @runner_v6 accept\n\
                 \x20   meta skuid {runner} meta l4proto tcp reject with tcp reset\n"
            ));
        }
        text.push_str("  }\n}\n");
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_uids_reach_only_the_two_loopback_ports() {
        let text = Ruleset {
            turn_uids: (20000, 20999),
            runner_uid: 0,
            runner_targets: None,
        }
        .render();
        assert!(text.contains(
            "meta skuid 20000-20999 oif lo ip daddr 127.0.0.1 tcp dport { 7480, 7481 } accept"
        ));
        assert!(text.contains("meta skuid 20000-20999 meta l4proto tcp reject with tcp reset"));
        assert!(!text.contains("meta skuid 0 "));
    }

    #[test]
    fn runner_reaches_only_its_targets_and_decided_sockets() {
        let text = Ruleset {
            turn_uids: (20000, 20999),
            runner_uid: 0,
            runner_targets: Some(vec![
                "10.0.0.2:443".parse().unwrap(),
                "[2001:db8::1]:443".parse().unwrap(),
                "10.0.0.2:443".parse().unwrap(),
            ]),
        }
        .render();
        assert!(text.contains(
            "set runner_v4 { type ipv4_addr . inet_service; elements = { 10.0.0.2 . 443 }; }"
        ));
        assert!(text.contains("elements = { 2001:db8::1 . 443 };"));
        assert!(text.contains("meta skuid 0 meta mark 0x7481 accept"));
        assert!(text
            .trim_end()
            .ends_with("meta skuid 0 meta l4proto tcp reject with tcp reset\n  }\n}"));
    }

    #[test]
    fn egress_rules_parse_sorted() {
        let rules = egress_rules(
            r#"[{"host":"b","port":443},{"host":"a","port":443},{"host":"a","port":443}]"#,
        )
        .unwrap();
        assert_eq!(
            rules
                .iter()
                .map(|rule| rule.host.as_str())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
        assert!(egress_rules(r#"[{"host":"a","port":443,"x":1}]"#).is_err());
    }
}
