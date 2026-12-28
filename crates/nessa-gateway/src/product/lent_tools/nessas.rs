use std::sync::LazyLock;

use nessa_app_package::{declared_tools, LentTool};

static SIMULATOR: LazyLock<Vec<LentTool>> = LazyLock::new(|| {
    declared_tools(include_str!("simulator.json")).expect("the simulator's tools are declared well")
});

pub(super) fn lent_by(view: &str) -> &'static [LentTool] {
    match view {
        "simulator" => &SIMULATOR,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::product::method_list::ProductMethod;

    #[test]
    fn spec_lent_009_each_tool_of_the_simulator_makes_a_simulator_call_on_the_one_shown() {
        let tools = lent_by("simulator");
        assert_eq!(tools.len(), 7);
        for tool in tools {
            let method = ProductMethod::parse(tool.method()).expect("a call of Nessa's");
            assert!(method.right().is_some(), "{}", tool.name());
            assert!(tool.method().starts_with("simulators."), "{}", tool.name());
            assert!(tool.needs_place(), "{}", tool.name());
        }
        assert!(lent_by("other").is_empty());
    }
}
