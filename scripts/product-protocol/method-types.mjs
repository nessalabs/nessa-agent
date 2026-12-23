import { errorEnumByMethod } from "./method-errors.mjs"

/** @typedef {{ params: string | null, result: string | string[] | null, lane: string, grant: string | null }} MethodSpec */

/** `group.rename` as a type name: `GroupRename`. @param {string} method */
export function methodTypeName(method) {
  return method
    .split(".")
    .map((part) => part[0].toUpperCase() + part.slice(1))
    .join("")
}

/**
 * Whether each method may change something. A method outside the CLI and MCP
 * has no `readOnly` hint and counts as changing.
 *
 * @param {string[]} methods
 * @param {Record<string, { readOnly: boolean }>} hints
 */
export function methodChanges(methods, hints) {
  return Object.fromEntries(
    methods.map((method) => [
      method,
      !(Object.hasOwn(hints, method) && hints[method].readOnly),
    ]),
  )
}

/**
 * One marker type per method, implementing `nessa_product_values::Method`.
 *
 * @param {{
 *   methods: Record<string, MethodSpec>,
 *   hints: Record<string, { readOnly: boolean }>,
 *   defs: Record<string, { enum?: string[] }>,
 *   sharedEnums: Set<string>,
 *   externalTypes: Record<string, string>,
 *   errorTable?: Record<string, string[]>,
 * }} input
 */
export function rustMethodTypes({
  methods,
  hints,
  defs,
  sharedEnums,
  externalTypes,
  errorTable,
}) {
  const names = Object.keys(methods)
  const errors = errorEnumByMethod(names, defs, errorTable)
  const changes = methodChanges(names, hints)
  const used = [...new Set(Object.values(errors).filter((name) => name !== null))].sort()
  const path = (/** @type {string} */ name) =>
    Object.hasOwn(externalTypes, name) ? externalTypes[name] : `dto::${name}`
  const errorPath = (/** @type {string} */ name) =>
    `${sharedEnums.has(name) ? "outcomes" : "dto"}::${name}`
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
    const CHANGES: bool = ${changes[method]};
    const LANE: ProductLane = ProductLane::${methodTypeName(lane)};
    const GRANT: Option<&'static str> = ${grant === null ? "None" : `Some(${JSON.stringify(grant)})`};
    type Params = ${params === null ? "NoParams" : path(params)};
    type Answer = ${answer};
    type Error = ${error === null ? "UnlistedCode" : errorPath(error)};
}
`
  })
  return `//! Generated from protocol/product/manifest.json. Do not edit.
//! One type per product method: its name, params, answer and errors.
use nessa_product_values::{ErrorCode, Method, NoParams, ProductLane};
use serde::Serialize;
use serde_json::Value;

use super::generated as dto;
use crate::product_contract::generated as outcomes;

/// A refusal of a method whose errors the manifest does not list yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnlistedCode(pub &'static str);
impl ErrorCode for UnlistedCode {
    fn code(&self) -> &'static str {
        self.0
    }
}
${used.map((name) => `impl ErrorCode for ${errorPath(name)} { fn code(&self) -> &'static str { self.as_str() } }`).join("\n")}
${unions}${markers.join("")}`
}

/**
 * The client's map from a method's wire name to its params and result.
 *
 * @param {Record<string, MethodSpec>} methods
 */
export function typescriptMethodMap(methods) {
  const specs = Object.values(methods)
  const imports = new Set(
    specs.flatMap(({ params, result }) => [params, result].flat()).filter(Boolean),
  )
  const rows = Object.entries(methods).map(
    ([method, { params, result }]) =>
      `  ${JSON.stringify(method)}: { params: ${params ?? "Record<string, never>"}; result: ${result === null ? "unknown" : [result].flat().join(" | ")} }`,
  )
  return `import type { ${[...imports].sort().join(", ")} } from "./product"

/** Every product method by its wire name, with the params it takes and what it answers. */
export interface ProductMethods {
${rows.join("\n")}
}
`
}

/** @typedef {{ name: string, code: string, meaning: string }} SharedError */

/**
 * The refusals any method may give. `wire` is how today's answers spell one
 * whose name is still to come on the wire.
 *
 * @param {unknown} declared
 * @returns {SharedError[]}
 */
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

/** @param {SharedError[]} errors @param {string[]} lanes */
export function rustValues(errors, lanes) {
  const variant = (/** @type {string} */ name) =>
    methodTypeName(name.replaceAll("_", "."))
  return `//! Generated from protocol/product/manifest.json. Do not edit.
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
${errors.map(({ name, meaning }) => `/// ${meaning}\n${variant(name)},`).join("\n")}
}

impl SharedRefusal {
    /// Every shared refusal, in manifest order.
    pub const ALL: &'static [Self] = &[${errors.map(({ name }) => `Self::${variant(name)}`).join(",")}];
}

impl ErrorCode for SharedRefusal {
    fn code(&self) -> &'static str {
        match self { ${errors.map(({ name, code }) => `Self::${variant(name)} => ${JSON.stringify(code)}`).join(",")} }
    }
}
`
}

/** @param {SharedError[]} errors */
export function typescriptSharedErrors(errors) {
  return `
/** The codes any method may be refused with. */
export const sharedRefusals = ${JSON.stringify([...new Set(errors.map(({ code }) => code))])} as const
export type SharedRefusal = (typeof sharedRefusals)[number]
`
}
