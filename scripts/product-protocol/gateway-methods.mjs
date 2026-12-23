import { methodRightRust } from "./app-rights.mjs"
import { methodTypeName } from "./method-types.mjs"

export function gatewayMethodsRust({ methods, facts, ready, names, rights, path }) {
  const crate = (method) => `nessa_contract_${names.methods[method].area}`
  const entries = Object.entries(methods)
  const variants = entries.map(([method]) => methodTypeName(method))
  if (new Set(variants).size !== variants.length)
    throw new Error("Two product methods share one Rust variant name")
  return `use nessa_product_values::{Method, ProductLane, TimeLimit};
use serde_json::Value;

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

    pub const fn result_schemas(self) -> Option<&'static [&'static str]> {
        match self {
            ${entries.map(([method, spec]) => `ProductMethod::${methodTypeName(method)} => ${spec.result === null ? "None" : `Some(&[${(typeof spec.result === "string" ? [spec.result] : spec.result).map((name) => JSON.stringify(name)).join(", ")}])`},`).join("\n            ")}
        }
    }

    pub fn decode_params(self, params: Value) -> Result<ProductParams, ParamsRefused> {
        Ok(match self {
            ${entries
              .map(([method, spec]) =>
                spec.params === null
                  ? `ProductMethod::${methodTypeName(method)} => {
                decode::<${crate(method)}::methods::${methodTypeName(method)}>(params)?;
                ProductParams::${methodTypeName(method)}
            }`
                  : `ProductMethod::${methodTypeName(method)} => ProductParams::${methodTypeName(method)}(
                decode::<${crate(method)}::methods::${methodTypeName(method)}>(params)?,
            ),`,
              )
              .join("\n            ")}
        })
    }
}

const fn within<M: Method>() -> TimeLimit {
    M::ANSWERED_WITHIN
}

fn decode<M: Method>(params: Value) -> Result<M::Params, ParamsRefused> {
    serde_json::from_value(params).map_err(|_| ParamsRefused)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParamsRefused;

pub enum ProductParams {
    ${entries
      .map(([method, spec]) =>
        spec.params === null
          ? `${methodTypeName(method)},`
          : `${methodTypeName(method)}(${path(spec.params)}),`,
      )
      .join("\n    ")}
}

impl ProductParams {
    pub const fn method(&self) -> ProductMethod {
        match self {
            ${entries
              .map(([method, spec]) =>
                spec.params === null
                  ? `ProductParams::${methodTypeName(method)} => ProductMethod::${methodTypeName(method)},`
                  : `ProductParams::${methodTypeName(method)}(_) => ProductMethod::${methodTypeName(method)},`,
              )
              .join("\n            ")}
        }
    }
}
`
}
