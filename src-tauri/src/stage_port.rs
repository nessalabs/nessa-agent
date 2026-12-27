use std::collections::BTreeMap;

use serde::Deserialize;

const PORTS_JSON: &str = include_str!("../../protocol/defaults/gateway-ports.json");

#[derive(Debug, Deserialize)]
struct GatewayPorts {
    stages: BTreeMap<String, u16>,
}

static TABLE: std::sync::LazyLock<GatewayPorts> = std::sync::LazyLock::new(|| {
    serde_json::from_str(PORTS_JSON).expect("bundled gateway-ports.json must parse")
});

pub fn stage_port(stage: &str) -> Option<u16> {
    TABLE.stages.get(stage).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packaged_prod_service_keeps_the_product_port() {
        assert_eq!(stage_port("prod"), Some(7420));
    }

    #[test]
    fn dev_listens_beside_the_product_port() {
        assert_eq!(stage_port("dev"), Some(7421));
    }

    #[test]
    fn an_unnamed_stage_has_no_port() {
        assert_eq!(stage_port("staging"), None);
    }
}
