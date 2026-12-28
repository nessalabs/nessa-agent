use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::Deserialize;

use super::stage::Stage;

const PORTS_JSON: &str = include_str!("../../../../protocol/defaults/gateway-ports.json");

#[derive(Debug, Deserialize)]
struct GatewayPorts {
    stages: BTreeMap<String, u16>,
}

static PORTS: LazyLock<GatewayPorts> = LazyLock::new(|| {
    serde_json::from_str(PORTS_JSON).expect("protocol/defaults/gateway-ports.json must parse")
});

pub fn stage_port(stage: Stage) -> u16 {
    PORTS
        .stages
        .get(stage.as_str())
        .copied()
        .unwrap_or_else(|| {
            panic!(
                "gateway-ports.json has no port for stage {}",
                stage.as_str()
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stage_the_server_accepts_has_a_port() {
        for stage in [Stage::Dev, Stage::Alpha, Stage::Ci, Stage::Prod] {
            assert!(stage_port(stage) > 0);
        }
    }

    #[test]
    fn every_stage_the_table_names_is_one_the_server_accepts() {
        let table: serde_json::Value =
            serde_json::from_str(PORTS_JSON).expect("bundled gateway-ports.json must parse");
        let stages = table["stages"]
            .as_object()
            .expect("the table lists its stages as an object");
        assert!(!stages.is_empty(), "a table with no stages proves nothing");
        for named in stages.keys() {
            assert!(
                Stage::parse(named).is_ok(),
                "gateway-ports.json names the stage {named}, which Stage::parse refuses",
            );
        }
    }

    #[test]
    fn dev_listens_beside_the_product_port_rather_than_on_it() {
        assert_eq!(stage_port(Stage::Prod), 7420);
        assert_eq!(stage_port(Stage::Dev), 7421);
        assert_ne!(stage_port(Stage::Dev), stage_port(Stage::Prod));
    }
}
