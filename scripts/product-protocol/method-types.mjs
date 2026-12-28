import { flatShape } from "./error-details.mjs"
import { rustTimeLimit } from "./time-limits.mjs"

export function methodTypeName(method) {
  return method
    .split(".")
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join("")
}

export function rustMethodTypes({ methods, facts, enums, errorDetails, path }) {
  const beside = (shape, error) =>
    shape === undefined ? error : `WithDetails<${error}, ${path(shape)}>`
  const names = Object.keys(methods)
  const listed = names.filter((method) => facts[method].errors !== undefined)
  let unions = ""
  const markers = names.map((method) => {
    const { params, result, lane, grant } = methods[method]
    const name = methodTypeName(method)
    let answer = `${name}Answer`
    if (typeof result === "string") answer = path(result)
    if (Array.isArray(result)) {
      unions += `#[derive(Serialize)]
#[serde(untagged)]
pub enum ${answer} { ${result.map((option) => `${option}(${path(option)})`).join(",")} }
`
    }
    if (!listed.includes(method) && enums[method].length > 1)
      throw new Error(`${method} has codes of several enums, so list its errors`)
    const [error] = enums[method]
    return `pub struct ${name};
impl Method for ${name} {
    const NAME: &'static str = names::${constantName(method)};
    const CHANGES: bool = ${facts[method].changes};
    const LANE: ProductLane = ProductLane::${methodTypeName(lane)};
    const GRANT: Option<&'static str> = ${grant === null ? "None" : `Some(${JSON.stringify(grant)})`};
    const ANSWERED_WITHIN: TimeLimit = ${rustTimeLimit(facts[method].answeredWithin)};
    type Params = ${params === null ? "NoParams" : path(params)};
    type Answer = ${answer};
    type Error = ${beside(facts[method].anyErrorDetails, listed.includes(method) ? `${name}Error` : error === undefined ? "UnlistedCode" : path(error))};
}
`
  })
  const errors = listed.map((method) =>
    methodErrorType(
      `${methodTypeName(method)}Error`,
      facts[method].errors,
      detailsOf(facts[method].errors, enums[method], errorDetails),
      path,
      enums[method].some((name) => READ_BACK.has(name)),
    ),
  )
  return `pub mod names { ${names.map((method) => `pub const ${constantName(method)}: &str = ${JSON.stringify(method)};`).join("\n")}
pub const ALL: &[&str] = &[${names.map(constantName).join(", ")}]; }
${unions}${errors.join("\n")}${markers.join("")}`
}

export function constantName(name) {
  return name
    .replaceAll(".", "_")
    .replace(/[A-Z]/g, (letter) => `_${letter}`)
    .toUpperCase()
}

const READ_BACK = new Set([
  "AccountKeyErrorCode",
  "ChangesErrorCode",
  "ProjectErrorCode",
  "CloudUsageErrorCode",
  "SessionErrorCode",
  "CopiesErrorCode",
  "DocErrorCode",
  "NessaCloudErrorCode",
  "NessaCloudHooksErrorCode",
  "PageErrorCode",
])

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

function methodErrorType(name, codes, details, path, readBack) {
  if (new Set(codes.map(variantName)).size !== codes.length)
    throw new Error(`Two codes of ${name} have the same Rust name`)
  const variant = (code) => {
    if (!details.has(code)) return variantName(code)
    const { shape, always } = details.get(code)
    return `${variantName(code)}(${always ? path(shape) : `Option<${path(shape)}>`})`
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
    ? `impl ReadBack for ${name} { fn from_wire(${codes.length ? "" : "_"}code: &str, ${said.length ? "" : "_"}details: Option<Value>) -> Option<Self> { ${codes.length ? `match code { ${codes.map((code) => `${JSON.stringify(code)} => ${again(code)}`).join(",")}, _ => None }` : "None"} } }
`
    : ""
  return `#[derive(Debug, Clone, ${said.length ? "" : "Copy, "}PartialEq, Eq)]
pub enum ${name} { ${codes.map(variant).join(",")} }
impl ErrorCode for ${name} { fn code(&self) -> &'static str { match ${self} { ${arms.join(",")} } }${detailed} }
${read}`
}

export function typescriptMethodRows(methods, facts) {
  const errorsOf = (errors) => {
    if (errors === undefined) return ""
    return `; errors: ${errors.map((code) => JSON.stringify(code)).join(" | ") || "never"}`
  }
  const paramsOf = (method, params) => {
    if (params === null) return "Record<string, never>"
    const fact = Object.hasOwn(facts, method) ? facts[method] : undefined
    return fact?.requestId ? `Omit<${params}, "requestId">` : params
  }
  return Object.entries(methods).map(([method, { params, result, change }]) => {
    const fact = Object.hasOwn(facts, method) ? facts[method] : undefined
    return `  ${JSON.stringify(method)}: { params: ${paramsOf(method, params)}; result: ${[result].flat().join(" | ")}${change ? `; change: ${change}` : ""}${fact?.requestId ? "; requestId: true" : ""}${errorsOf(fact?.errors)} }`
  })
}

export function typescriptMethodMap(methods, facts) {
  const specs = Object.values(methods)
  const imports = new Set(
    specs
      .flatMap(({ params, result, change }) => [params, result, change].flat())
      .filter(Boolean),
  )
  const rows = typescriptMethodRows(methods, facts)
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

export function rustValues(
  errors,
  lanes,
  fields,
  { ordinaryMs, travelMs },
  { methods, facts },
) {
  const variant = variantName
  const armsByValue = (value) =>
    Object.entries(
      Object.groupBy(
        Object.keys(methods).filter((method) => value(method) !== undefined),
        value,
      ),
    )
      .map(
        ([said, names]) =>
          `${names.map((name) => JSON.stringify(name)).join(" | ")} => ${said},`,
      )
      .join("\n")
  const spelled = [...new Set(errors.map(({ code }) => code))]
  const pattern = (name) => `Self::${variant(name)}${fields[name] ? " { .. }" : ""}`
  const detailed = Object.entries(fields).map(
    ([name, names]) =>
      `Self::${variant(name)} { ${names.map((field) => `${field}: Some(${field})`).join(",")} } => Some(json!({ ${names.map((field) => `"${field}": ${field}`).join(",")} }))`,
  )
  const bare = ({ name }) =>
    `Self::${variant(name)}${fields[name] ? ` { ${fields[name].map((field) => `${field}: None`).join(",")} }` : ""}`
  return `//! Generated from protocol/product/manifest.json, method-facts.json and v1.json. Do not edit.
use std::time::Duration;

use serde_json::{json, Value};

use crate::{ErrorCode, TimeLimit};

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

    /// The lane a method waits in. One the contract lacks waits with the requests.
    pub fn of_method(method: &str) -> Self {
        match method {
            ${armsByValue((method) => (methods[method].lane === "requests" ? undefined : `Self::${variant(methods[method].lane)}`))}
            _ => Self::Requests,
        }
    }
}

impl TimeLimit {
    /// The limit of a method. One the contract lacks has the ordinary limit.
    pub fn of_method(method: &str) -> Self {
        match method {
            ${armsByValue((method) => facts[method].answeredWithin && rustTimeLimit(facts[method].answeredWithin).replace(/^TimeLimit/, "Self"))}
            _ => Self::Ordinary,
        }
    }
}

/// Why any method may be refused, whatever it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SharedRefusal {
${errors.map(({ name, meaning }) => `/// ${meaning}\n${variant(name)}${fields[name] ? ` { ${fields[name].map((field) => `/// The ${field} there is now, where the refusal knows it.\n${field}: Option<u64>`).join(",")} }` : ""},`).join("\n")}
}

impl SharedRefusal {
    /// Every code a shared refusal is spelled with, in manifest order.
    pub const CODES: &'static [&'static str] = &[${spelled.map((code) => JSON.stringify(code)).join(",")}];

    /// The refusal a code spells, without what may come beside it.
    pub fn from_code(code: &str) -> Option<Self> {
        [${[...errors].reverse().map(bare).join(",")}].into_iter().find(|refusal| refusal.code() == code)
    }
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
