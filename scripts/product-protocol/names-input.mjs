/** Reads what the rules of names.mjs compare the table of names with. */
import { readdirSync, readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { callsIn } from "./names.mjs"

const root = fileURLToPath(new URL("../../", import.meta.url))
const read = (path) => readFileSync(`${root}${path}`, "utf8")
const programsIn = (folder) =>
  readdirSync(`${root}${folder}`)
    .filter((name) => !name.endsWith(".md"))
    .map((name) => `${folder}/${name}`)
const json = (path) => JSON.parse(read(path))

/** What the client's flat calls send, called the way our examples call them. */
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

/**
 * What the Cedar policy asks of each action: the grant a credential must hold,
 * and every condition of the permits and forbids that name the action.
 */
export function policyIn(policies) {
  const actions = {}
  for (const text of policies.replace(/^\s*\/\/.*$/gm, "").split(/^@id\(/m)) {
    const [head, ...bodies] = text.split(/^(?=when \{|unless \{)/m)
    const kind = /^(permit|forbid) \(/m.exec(head)?.[1]
    if (!kind) continue
    const body = bodies.join("").replace(/\s+/g, " ").trim()
    const grant = /grants\.contains\(\{ action: "([^"]+)"/.exec(body)?.[1]
    for (const [, action] of head.matchAll(/Action::"([^"]+)"/g)) {
      const rule = (actions[action] ??= { held: undefined, conditions: [] })
      if (kind === "permit" && grant) {
        if (rule.held && rule.held !== grant)
          throw new Error(`${action} can be held with ${rule.held} and with ${grant}`)
        rule.held = grant
      }
      rule.conditions.push(`${kind} ${body}`)
    }
  }
  return Object.fromEntries(
    Object.entries(actions).map(([action, { held, conditions }]) => [
      action,
      { held, conditions: conditions.sort().join("\n") },
    ]),
  )
}

/** The methods each plugin capability admits by itself, from the policy. */
export function pluginCallsIn(policies) {
  const calls = {}
  for (const text of policies.split(/^@id\(/m)) {
    if (!/^"app_call\.\w+"\)\s+permit/.test(text)) continue
    const quoted = (part) =>
      [...(part ?? "").matchAll(/"([^"]+)"/g)].map(([, name]) => name)
    const allowed = quoted(/appCapabilities\.contains(?:Any)?\(([^)]*)\)/.exec(text)?.[1])
    const methods = quoted(
      /(\[[^\]]*\])\.contains\(resource\.appMethod\)/.exec(text)?.[1] ??
        /resource\.appMethod == ("[^"]+")/.exec(text)?.[1],
    )
    if (!allowed.length || !methods.length)
      throw new Error(`the check cannot read the policy ${text.split(")")[0]}`)
    for (const capability of allowed) (calls[capability] ??= []).push(...methods)
  }
  return calls
}

/** What a paired gateway reaches with its reading grant, from the code that decides. */
export function pairedIn(source) {
  const listed = (pattern) => {
    const list = pattern.exec(source)?.[1]
    if (!list) throw new Error("read_access.rs no longer has the lists of paired calls")
    return new Set([...list.matchAll(/"([^"]+)"/g)].map(([, method]) => method))
  }
  return {
    reads: listed(/fn admit_paired_read[\s\S]*?matches!\(\s*method,([\s\S]*?)\)/),
    commands: listed(/fn paired_action[\s\S]*?\{([\s\S]*?)_ => AccessAction::Write/),
  }
}

/** The policy actions a handler asks for besides its method's own, by file. */
export function secondChecksIn(sources) {
  const found = {}
  for (const [file, source] of Object.entries(sources))
    for (const [, action] of source
      .split(/#\[cfg\(test\)\]\s*mod /)[0]
      .matchAll(/admit_grant\(\s*[^";)]*?"([^"]+)"/g))
      (found[file] ??= {})[action] = true
  return found
}

/** The table and everything it must agree with, as this checkout has it. */
export function namesInput() {
  const names = json("protocol/product/names.json")
  const manifest = json("protocol/product/manifest.json")
  const methods = new Set(Object.keys(manifest.methods))
  const cedar = "crates/nessa-auth/src/adapters/cedar"
  const policies = read(`${cedar}/policies.cedar`)
  const product = "crates/nessa-gateway/src/product"
  return {
    names,
    manifest,
    definitions: json("protocol/product/v1.json").$defs,
    policyActions: Object.keys(json(`${cedar}/schema.json`).Nessa.actions),
    policy: policyIn(policies),
    pluginCalls: pluginCallsIn(policies),
    paired: pairedIn(read(`${product}/read_access.rs`)),
    secondChecks: secondChecksIn(
      Object.fromEntries(
        readdirSync(`${root}${product}`)
          .filter((file) => file.endsWith(".rs") && file !== "socket.rs")
          .map((file) => [file, read(`${product}/${file}`)]),
      ),
    ),
    programs: [
      ...programsIn("packages/nessa-client/examples"),
      ...programsIn("crates/nessa-app-package/shipped"),
    ],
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
