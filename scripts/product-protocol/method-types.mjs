import { errorEnumByMethod } from "./method-errors.mjs"

export function methodTypeName(method) {
  return method
    .split(".")
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join("")
}

export function rustMethodTypes({
  methods,
  facts,
  defs,
  sharedEnums,
  externalTypes,
  errorTable,
}) {
  const names = Object.keys(methods)
  const errors = errorEnumByMethod(names, defs, errorTable)
  const listed = names.filter((method) => facts[method].errors !== undefined)
  const unlisted = names.filter((method) => facts[method].errors === undefined)
  const found = new Set(unlisted.map((method) => errors[method]))
  const used = Object.keys(defs).filter((name) => found.has(name))
  const path = (name) =>
    Object.hasOwn(externalTypes, name) ? externalTypes[name] : `dto::${name}`
  const errorPath = (name) => `${sharedEnums.has(name) ? "outcomes" : "dto"}::${name}`
  let unions = ""
  const markers = names.map((method) => {
    const { params, result, lane, grant } = methods[method]
    const name = methodTypeName(method)
    let answer = "Value"
    if (typeof result === "string") answer = path(result)
    if (Array.isArray(result)) {
      answer = `${name}Answer`
      unions += `#[derive(Serialize)]
#[serde(untagged)]
pub enum ${answer} { ${result.map((option) => `${option}(${path(option)})`).join(",")} }
`
    }
    const error = errors[method]
    return `pub struct ${name};
impl Method for ${name} {
    const NAME: &'static str = ${JSON.stringify(method)};
    const CHANGES: bool = ${facts[method].changes};
    const LANE: ProductLane = ProductLane::${methodTypeName(lane)};
    const GRANT: Option<&'static str> = ${grant === null ? "None" : `Some(${JSON.stringify(grant)})`};
    type Params = ${params === null ? "NoParams" : path(params)};
    type Answer = ${answer};
    type Error = ${listed.includes(method) ? `${name}Error` : error === null ? "UnlistedCode" : errorPath(error)};
}
`
  })
  return `#![allow(clippy::enum_variant_names)]
use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane};
use serde::Serialize;
use serde_json::Value;

use super::generated as dto;
use crate::product_contract::generated as outcomes;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlistedCode(pub &'static str);
impl ErrorCode for UnlistedCode {
    fn code(&self) -> &'static str {
        self.0
    }
}
${used.map((name) => `impl ErrorCode for ${errorPath(name)} { fn code(&self) -> &'static str { self.as_str() } }`).join("\n")}
${unions}${listed.map((method) => methodErrorType(`${methodTypeName(method)}Error`, facts[method], path)).join("\n")}${markers.join("")}`
}

const variantName = (code) => methodTypeName(code.replaceAll("_", "."))

function methodErrorType(name, { errors: codes, errorDetails = {} }, path) {
  if (new Set(codes.map(variantName)).size !== codes.length)
    throw new Error(`Two codes of ${name} have the same Rust name`)
  const has = (code) => Object.hasOwn(errorDetails, code)
  const variants = codes.map((code) =>
    has(code) ? `${variantName(code)}(${path(errorDetails[code])})` : variantName(code),
  )
  const arms = codes.map(
    (code) =>
      `Self::${variantName(code)}${has(code) ? "(_)" : ""} => ${JSON.stringify(code)}`,
  )
  const detailed = codes.filter(has)
  const matched = detailed.length ? "self" : "*self"
  const copies = detailed.length ? "" : "Copy, "
  const details = detailed.map(
    (code) => `Self::${variantName(code)}(details) => serde_json::to_value(details).ok()`,
  )
  const rest = detailed.length < codes.length ? ["_ => None"] : []
  return `#[derive(Debug, Clone, ${copies}PartialEq, Eq)]
pub enum ${name} { ${variants.join(",")} }
impl ErrorCode for ${name} { fn code(&self) -> &'static str { match ${matched} { ${arms.join(",")} } }
${detailed.length ? `fn details(&self) -> Option<Value> { match self { ${[...details, ...rest].join(",")} } }` : ""} }
`
}

export function typescriptMethodMap(methods, facts) {
  const specs = Object.values(methods)
  const imports = new Set(
    specs
      .flatMap(({ params, result, change }) => [params, result, change].flat())
      .filter(Boolean),
  )
  const errorsOf = (errors) => {
    if (errors === undefined) return ""
    return `; errors: ${errors.map((code) => JSON.stringify(code)).join(" | ") || "never"}`
  }
  const paramsOf = (method, params) => {
    if (params === null) return "Record<string, never>"
    return facts[method].requestId ? `Omit<${params}, "requestId">` : params
  }
  const rows = Object.entries(methods).map(
    ([method, { params, result, change }]) =>
      `  ${JSON.stringify(method)}: { params: ${paramsOf(method, params)}; result: ${result === null ? "unknown" : [result].flat().join(" | ")}${change ? `; change: ${change}` : ""}${facts[method].requestId ? "; requestId: true" : ""}${errorsOf(facts[method].errors)} }`,
  )
  return `import type { ${[...imports].sort().join(", ")} } from "./product.js"

/** Every product method by its wire name, with the params it takes and what it answers. Where requestId is true, the request id belongs to the call and is not among the params. Errors are the codes the method adds to the shared refusals; without them, its codes are not listed yet. A follow tells changes of the type named by change. */
export interface ProductMethods {
${rows.join("\n")}
}
`
}

export function sharedErrorEntries(declared) {
  if (!declared || typeof declared !== "object" || Array.isArray(declared))
    throw new Error("Product manifest sharedErrors must be an object")
  const entries = Object.entries(declared).map(([name, spec]) => {
    if (!spec || typeof spec !== "object" || Array.isArray(spec))
      throw new Error(`Shared error ${name} must be { meaning, wire? }`)
    for (const key of Object.keys(spec))
      if (key !== "meaning" && key !== "wire")
        throw new Error(`Shared error ${name} has unknown field ${key}`)
    const code = Object.hasOwn(spec, "wire") ? spec.wire : name
    for (const spelling of [name, code])
      if (typeof spelling !== "string" || !/^[a-z]+(_[a-z]+)*$/.test(spelling))
        throw new Error(`Shared error ${name} must be spelled in lower_snake_case`)
    const { meaning } = spec
    if (typeof meaning !== "string" || meaning.trim() === "" || /[\r\n]/.test(meaning))
      throw new Error(`Shared error ${name} must say on one line what it means`)
    return { name, code, meaning }
  })
  if (entries.length === 0) throw new Error("Product manifest sharedErrors is empty")
  return entries
}

export function sharedErrorFields(details, errors, defs) {
  return Object.fromEntries(
    Object.entries(details).map(([name, shape]) => {
      if (!errors.some((error) => error.name === name))
        throw new Error(`Details name ${name}, which is not a shared error`)
      if (!Object.hasOwn(defs, shape))
        throw new Error(`Details of ${name}: ${shape} is not a shape of the schema`)
      const { properties = {}, required = [] } = defs[shape]
      const fields = Object.keys(properties)
      if (fields.length === 0) throw new Error(`Details of ${name} say nothing`)
      for (const field of fields)
        if (
          properties[field].type !== "integer" ||
          properties[field].minimum !== 0 ||
          !required.includes(field) ||
          !/^[a-z]+$/.test(field)
        )
          throw new Error(`Details of ${name}: ${field} must be a required count`)
      return [name, fields]
    }),
  )
}

export function rustValues(errors, lanes, fields) {
  const variant = variantName
  const spelled = [...new Set(errors.map(({ code }) => code))]
  const pattern = (name) => `Self::${variant(name)}${fields[name] ? " { .. }" : ""}`
  const detailed = Object.entries(fields).map(
    ([name, names]) =>
      `Self::${variant(name)} { ${names.join(",")} } => Some(json!({ ${names.map((field) => `"${field}": ${field}`).join(",")} }))`,
  )
  return `//! Generated from protocol/product/manifest.json, method-facts.json and v1.json. Do not edit.
use serde_json::{json, Value};

use crate::ErrorCode;

/// An admission lane: the capacity a method waits in on the gateway. Each has
/// its own, so a burst of one kind of request never takes another lane's place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProductLane {
${lanes.map((lane) => `/// The \`${lane}\` lane.\n${variant(lane)},`).join("\n")}
}

impl ProductLane {
    /// Every lane, in manifest order.
    pub const ALL: &'static [Self] = &[${lanes.map((lane) => `Self::${variant(lane)}`).join(",")}];

    /// The lane's manifest spelling.
    pub const fn as_str(self) -> &'static str {
        match self { ${lanes.map((lane) => `Self::${variant(lane)} => ${JSON.stringify(lane)}`).join(",")} }
    }
}

/// Why any method may be refused, whatever it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SharedRefusal {
${errors.map(({ name, meaning }) => `/// ${meaning}\n${variant(name)}${fields[name] ? ` { ${fields[name].map((field) => `/// The ${field} there is now.\n${field}: u64`).join(",")} }` : ""},`).join("\n")}
}

impl SharedRefusal {
    /// Every code a shared refusal is spelled with, in manifest order.
    pub const CODES: &'static [&'static str] = &[${spelled.map((code) => JSON.stringify(code)).join(",")}];
}

impl ErrorCode for SharedRefusal {
    fn code(&self) -> &'static str {
        match self { ${errors.map(({ name, code }) => `${pattern(name)} => ${JSON.stringify(code)}`).join(",")} }
    }

    fn details(&self) -> Option<Value> {
        match self { ${[...detailed, "_ => None"].join(",")} }
    }
}
`
}

export function typescriptSharedErrors(errors) {
  return `
/** The codes any method may be refused with. */
export const sharedRefusals = ${JSON.stringify([...new Set(errors.map(({ code }) => code))])} as const
export type SharedRefusal = (typeof sharedRefusals)[number]
`
}
