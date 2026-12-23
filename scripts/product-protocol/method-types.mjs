import { flatShape } from "./error-details.mjs"
import { errorEnumsByMethod } from "./method-errors.mjs"
import { rustTimeLimit } from "./time-limits.mjs"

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
  errorDetails,
}) {
  const names = Object.keys(methods)
  const enums = errorEnumsByMethod(names, defs, errorTable)
  const listed = names.filter((method) => facts[method].errors !== undefined)
  const unlisted = names.filter((method) => facts[method].errors === undefined)
  const enumOf = (method) => {
    if (enums[method].length > 1)
      throw new Error(`${method} has codes of several enums, so list its errors`)
    return enums[method][0] ?? null
  }
  const errors = Object.fromEntries(unlisted.map((method) => [method, enumOf(method)]))
  const found = new Set(Object.values(errors))
  const used = Object.keys(defs).filter((name) => found.has(name))
  const path = (name) =>
    Object.hasOwn(externalTypes, name) ? externalTypes[name] : `dto::${name}`
  const errorPath = (name) => `${sharedEnums.has(name) ? "outcomes" : "dto"}::${name}`
  const beside = (shape, error) =>
    shape === undefined ? error : `WithDetails<${error}, dto::${shape}>`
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
    const ANSWERED_WITHIN: TimeLimit = ${rustTimeLimit(facts[method].answeredWithin)};
    type Params = ${params === null ? "NoParams" : path(params)};
    type Answer = ${answer};
    type Error = ${beside(facts[method].anyErrorDetails, listed.includes(method) ? `${name}Error` : error === null ? "UnlistedCode" : errorPath(error))};
}
`
  })
  return `#![allow(clippy::enum_variant_names)]
use std::time::Duration;

use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane, ReadBack, TimeLimit, WithDetails};
use serde::Serialize;
use serde_json::{json, Value};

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
${unions}${listed
    .map((method) =>
      methodErrorType(
        `${methodTypeName(method)}Error`,
        facts[method].errors,
        detailsOf(facts[method].errors, enums[method], errorDetails),
        enums[method].some((name) => READ_BACK.has(name)),
      ),
    )
    .join("\n")}${markers.join("")}`
}

const READ_BACK = new Set(["ConversationErrorCode"])

const variantName = (code) => methodTypeName(code.replaceAll("_", "."))

export function ownErrorDetails(details, defs, enums) {
  const given = [...new Set(Object.values(enums).flat())]
  const codes = new Set(
    given.flatMap((name) => defs[name].enum.flatMap((code) => [code, `${name}.${code}`])),
  )
  for (const [code, said] of Object.entries(details)) {
    if (!codes.has(code)) throw new Error(`Details name ${code}, which no method gives`)
    const { shape, always, ...rest } = said
    if (typeof always !== "boolean" || Object.keys(rest).length > 0)
      throw new Error(`Details of ${code} must be { shape, always }`)
    flatShape(shape, defs, (reason) => {
      throw new Error(`Details of ${code}: ${reason}`)
    })
  }
  return details
}

export function errorDetailShapes(details, facts) {
  return new Set([
    ...Object.values(details).map(({ shape }) => shape),
    ...Object.values(facts).flatMap(({ anyErrorDetails }) => anyErrorDetails ?? []),
  ])
}

function detailsOf(codes, enums, details) {
  return new Map(
    codes.flatMap((code) => {
      const named = enums
        .map((name) => `${name}.${code}`)
        .filter((key) => Object.hasOwn(details, key))
      if (named.length > 1) throw new Error(`${named.join(" and ")} are for one method`)
      const key = named[0] ?? code
      return Object.hasOwn(details, key) ? [[code, details[key]]] : []
    }),
  )
}

function methodErrorType(name, codes, details, readBack) {
  if (new Set(codes.map(variantName)).size !== codes.length)
    throw new Error(`Two codes of ${name} have the same Rust name`)
  const variant = (code) => {
    if (!details.has(code)) return variantName(code)
    const { shape, always } = details.get(code)
    return `${variantName(code)}(${always ? `dto::${shape}` : `Option<dto::${shape}>`})`
  }
  const arms = codes.map(
    (code) =>
      `Self::${variantName(code)}${details.has(code) ? "(_)" : ""} => ${JSON.stringify(code)}`,
  )
  const said = [...details].map(
    ([code, { always }]) =>
      `Self::${variantName(code)}(details) => ${always ? "Some(json!(details))" : "details.as_ref().map(|details| json!(details))"}`,
  )
  if (said.length > 0 && said.length < codes.length) said.push("_ => None")
  const self = said.length ? "self" : "*self"
  const detailed = said.length
    ? `
fn details(&self) -> Option<Value> { match self { ${said.join(",")} } }`
    : ""
  const again = (code) => {
    if (!details.has(code)) return `Some(Self::${variantName(code)})`
    const read = "details.and_then(|details| serde_json::from_value(details).ok())"
    return details.get(code).always
      ? `${read}.map(Self::${variantName(code)})`
      : `Some(Self::${variantName(code)}(${read}))`
  }
  const read = readBack
    ? `impl ReadBack for ${name} { fn from_wire(code: &str, ${said.length ? "" : "_"}details: Option<Value>) -> Option<Self> { match code { ${codes.map((code) => `${JSON.stringify(code)} => ${again(code)}`).join(",")}, _ => None } } }
`
    : ""
  return `#[derive(Debug, Clone, ${said.length ? "" : "Copy, "}PartialEq, Eq)]
pub enum ${name} { ${codes.map(variant).join(",")} }
impl ErrorCode for ${name} { fn code(&self) -> &'static str { match ${self} { ${arms.join(",")} } }${detailed} }
${read}`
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

export function rustValues(errors, lanes, fields, { ordinaryMs, travelMs }) {
  const variant = variantName
  const spelled = [...new Set(errors.map(({ code }) => code))]
  const pattern = (name) => `Self::${variant(name)}${fields[name] ? " { .. }" : ""}`
  const detailed = Object.entries(fields).map(
    ([name, names]) =>
      `Self::${variant(name)} { ${names.join(",")} } => Some(json!({ ${names.map((field) => `"${field}": ${field}`).join(",")} }))`,
  )
  return `//! Generated from protocol/product/manifest.json, method-facts.json and v1.json. Do not edit.
use std::time::Duration;

use serde_json::{json, Value};

use crate::ErrorCode;

/// How long the gateway may work on a call to a method that names no limit.
pub const ORDINARY_TIME_LIMIT: Duration = Duration::from_millis(${ordinaryMs});

/// How much longer than the gateway a client waits, for the way there and back.
pub const TRAVEL_TIME: Duration = Duration::from_millis(${travelMs});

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
