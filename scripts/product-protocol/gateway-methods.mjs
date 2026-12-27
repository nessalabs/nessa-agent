import { methodRightRust } from "./app-rights.mjs"
import { methodTypeName } from "./method-types.mjs"

export function gatewayMethodsRust({ methods, facts, ready, names, rights }) {
  const crate = (method) => `nessa_contract_${names.methods[method].area}`
  const entries = Object.entries(methods)
  const variants = entries.map(([method]) => methodTypeName(method))
  if (new Set(variants).size !== variants.length)
    throw new Error("Two product methods share one Rust variant name")
  return `use nessa_product_values::{Method, ProductLane, TimeLimit};

pub const PRODUCT_READY_METHODS: &[&str] = &[${ready.map((method) => JSON.stringify(method)).join(",")}];

pub fn action_for_method(method: &str) -> Option<&'static str> {
    ProductMethod::parse(method).and_then(ProductMethod::grant)
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductMethod {
    ${entries.map(([method]) => `${methodTypeName(method)},`).join("\n    ")}
}

impl ProductMethod {
    pub const ALL: &'static [ProductMethod] = &[${variants.map((variant) => `ProductMethod::${variant}`).join(", ")}];

    pub fn parse(method: &str) -> Option<Self> {
        match method {
            ${entries.map(([method]) => `${JSON.stringify(method)} => Some(ProductMethod::${methodTypeName(method)}),`).join("\n            ")}
            _ => None,
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => ${JSON.stringify(method)},`).join("\n            ")}
        }
    }

    pub const fn grant(self) -> Option<&'static str> {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ${spec.grant === null ? "None" : `Some(${JSON.stringify(spec.grant)})`},`).join("\n            ")}
        }
    }

    pub const fn right(self) -> Option<nessa_types::app_rights::AppMethodRight> {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => ${methodRightRust(rights.methods[method])},`).join("\n            ")}
        }
    }

    pub const fn every_caller(self) -> bool {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ${spec.everyCaller},`).join("\n            ")}
        }
    }

    pub const fn guest(self) -> bool {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ${spec.guest},`).join("\n            ")}
        }
    }

    pub const fn changes(self) -> bool {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => ${facts[method].changes},`).join("\n            ")}
        }
    }

    pub const fn takes_a_request_id(self) -> bool {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => ${facts[method].requestId},`).join("\n            ")}
        }
    }

    pub const fn lane(self) -> ProductLane {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ProductLane::${methodTypeName(spec.lane)},`).join("\n            ")}
        }
    }

    pub const fn answered_within(self) -> TimeLimit {
        match self {
            ${entries
              .filter(([method]) => facts[method].answeredWithin !== undefined)
              .map(
                ([method]) =>
                  `ProductMethod::${methodTypeName(method)} => within::<${crate(method)}::methods::${methodTypeName(method)}>(),`,
              )
              .join("\n            ")}
            _ => TimeLimit::Ordinary,
        }
    }

    #[cfg(test)]
    pub fn takes(self, params: serde_json::Value) -> bool {
        match self {
            ${entries.map(([method]) => `ProductMethod::${methodTypeName(method)} => decodes::<${crate(method)}::methods::${methodTypeName(method)}>(params),`).join("\n            ")}
        }
    }
}

const fn within<M: Method>() -> TimeLimit {
    M::ANSWERED_WITHIN
}

#[cfg(test)]
fn decodes<M: Method>(params: serde_json::Value) -> bool {
    serde_json::from_value::<M::Params>(params).is_ok()
}
`
}
