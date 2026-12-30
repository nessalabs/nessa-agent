import { methodRightRust } from "./app-rights.mjs"
import { methodTypeName } from "./method-types.mjs"

export function gatewayMethodsRust({ methods, facts, ready, names, rights }) {
  const crate = (method) => `nessa_contract_${names.methods[method].area}`
  const entries = Object.entries(methods)
  const variants = entries.map(([method]) => methodTypeName(method))
  if (new Set(variants).size !== variants.length)
    throw new Error("Two product methods share one Rust variant name")
  const metaRows = entries
    .map(([method, spec]) => {
      const variant = methodTypeName(method)
      const contractMethod = `${crate(method)}::methods::${variant}`
      const right = methodRightRust(rights.methods[method])
      return `meta::<${contractMethod}>(${right}, ${spec.everyCaller}, ${spec.guest}, ${facts[method].requestId}),`
    })
    .join("\n    ")
  return `use nessa_gateway_frame::Routes;
use nessa_product_values::{Method, ProductLane, TimeLimit};

pub const PRODUCT_READY_METHODS: &[&str] = &[${ready.map((method) => JSON.stringify(method)).join(",")}];

pub fn action_for_method(method: &str) -> Option<&'static str> {
    ProductMethod::parse(method).and_then(ProductMethod::grant)
}

struct MethodMeta {
    name: &'static str,
    grant: Option<&'static str>,
    right: Option<nessa_types::app_rights::AppMethodRight>,
    every_caller: bool,
    guest: bool,
    changes: bool,
    takes_a_request_id: bool,
    lane: ProductLane,
    answered_within: TimeLimit,
    not_set_up: fn(Routes) -> Routes,
    #[cfg(test)]
    decodes: fn(serde_json::Value) -> bool,
}

const fn meta<M: Method>(
    right: Option<nessa_types::app_rights::AppMethodRight>,
    every_caller: bool,
    guest: bool,
    takes_a_request_id: bool,
) -> MethodMeta {
    MethodMeta {
        name: M::NAME,
        grant: M::GRANT,
        right,
        every_caller,
        guest,
        changes: M::CHANGES,
        takes_a_request_id,
        lane: M::LANE,
        answered_within: M::ANSWERED_WITHIN,
        not_set_up: not_set_up_route::<M>,
        #[cfg(test)]
        decodes: decodes::<M>,
    }
}

const META: &[MethodMeta] = &[
    ${metaRows}
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductMethod {
    ${variants.map((variant) => `${variant},`).join("\n    ")}
}

const _: () = assert!(META.len() == ProductMethod::ALL.len());

impl ProductMethod {
    pub const ALL: &'static [ProductMethod] = &[${variants.map((variant) => `ProductMethod::${variant}`).join(", ")}];

    pub fn parse(method: &str) -> Option<Self> {
        match method {
            ${entries.map(([method]) => `${JSON.stringify(method)} => Some(ProductMethod::${methodTypeName(method)}),`).join("\n            ")}
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        META[self as usize].name
    }

    pub const fn grant(self) -> Option<&'static str> {
        META[self as usize].grant
    }

    pub const fn right(self) -> Option<nessa_types::app_rights::AppMethodRight> {
        META[self as usize].right
    }

    pub const fn every_caller(self) -> bool {
        META[self as usize].every_caller
    }

    pub const fn guest(self) -> bool {
        META[self as usize].guest
    }

    pub const fn changes(self) -> bool {
        META[self as usize].changes
    }

    pub const fn takes_a_request_id(self) -> bool {
        META[self as usize].takes_a_request_id
    }

    pub const fn lane(self) -> ProductLane {
        META[self as usize].lane
    }

    pub const fn answered_within(self) -> TimeLimit {
        META[self as usize].answered_within
    }

    pub fn not_set_up(self, routes: Routes) -> Routes {
        (META[self as usize].not_set_up)(routes)
    }

    #[cfg(test)]
    pub fn takes(self, params: serde_json::Value) -> bool {
        (META[self as usize].decodes)(params)
    }
}

fn not_set_up_route<M: Method>(routes: Routes) -> Routes {
    routes.not_set_up::<M>()
}

#[cfg(test)]
fn decodes<M: Method>(params: serde_json::Value) -> bool {
    serde_json::from_value::<M::Params>(params).is_ok()
}
`
}
