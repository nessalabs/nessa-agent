/** Reads what the rules of names.mjs compare the table of names with. */
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { callsIn } from "./names.mjs"

const root = fileURLToPath(new URL("../../", import.meta.url))
const read = (path) => readFileSync(`${root}${path}`, "utf8")
const json = (path) => JSON.parse(read(path))

/** What the client's flat calls send. */
const flatCalls = {
  createThread: ["conversation.create"],
  sendMessage: ["conversation.send"],
  subscribe: ["conversation.subscribeEvents", "conversation.unsubscribe"],
}

/** The methods the gateway lets a plugin call, from the source that decides. */
export function pluginMethodsIn(source, constants) {
  const list = /const APP_METHODS: \[&str; (\d+)\] = \[([\s\S]*?)\];/.exec(source)
  if (!list) throw new Error("app_session.rs no longer has the list APP_METHODS")
  const found = new Set()
  for (const [, literal, constant] of list[2].matchAll(/"([a-zA-Z.]+)"|\b([A-Z_]+)\b/g)) {
    const method =
      literal ?? new RegExp(`const ${constant}: &str = "([^"]+)"`).exec(constants)?.[1]
    if (!method) throw new Error(`APP_METHODS names ${constant}, which has no value here`)
    found.add(method)
  }
  if (found.size !== Number(list[1])) throw new Error("APP_METHODS was only partly read")
  return found
}

/** The grant a credential must hold for each action the Cedar policy permits. */
export function heldGrantsIn(policies) {
  const held = {}
  for (const policy of policies.split(/^@id\(/m)) {
    if (!/^permit \(/m.test(policy)) continue
    const [head, body = ""] = policy.split(/^when \{/m)
    const grant = /grants\.contains\(\{ action: "([^"]+)"/.exec(body)?.[1]
    if (!grant) continue
    for (const [, action] of head.matchAll(/Action::"([^"]+)"/g)) held[action] = grant
  }
  return held
}

/** The table and everything it must agree with, as this checkout has it. */
export function namesInput() {
  const names = json("protocol/product/names.json")
  const manifest = json("protocol/product/manifest.json")
  const methods = new Set(Object.keys(manifest.methods))
  const cedar = "crates/nessa-auth/src/adapters/cedar"
  const product = "crates/nessa-gateway/src/product"
  return {
    names,
    manifest,
    definitions: json("protocol/product/v1.json").$defs,
    policyActions: Object.keys(json(`${cedar}/schema.json`).Nessa.actions),
    heldGrants: heldGrantsIn(read(`${cedar}/policies.cedar`)),
    pluginMethods: pluginMethodsIn(
      read(`${product}/app_session.rs`),
      read(`${product}/app_tabs.rs`),
    ),
    calls: new Map(
      Object.entries(names.callers).map(([caller, { how, file }]) => [
        caller,
        callsIn(read(file), methods, { how, flat: flatCalls }),
      ]),
    ),
  }
}
