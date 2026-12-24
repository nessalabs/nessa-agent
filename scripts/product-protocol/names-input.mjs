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

const flatCalls = {
  createThread: ["conversation.create"],
  sendMessage: ["conversation.send"],
  stopThread: ["conversation.stop"],
  subscribe: ["conversation.subscribeEvents", "conversation.unsubscribe"],
}

export function policyIn(policies) {
  const actions = {}
  for (const text of policies.replace(/^\s*\/\/.*$/gm, "").split(/^@id\(/m)) {
    const [head, ...bodies] = text.split(/^(?=when \{|unless \{)/m)
    const kind = /^(permit|forbid) \(/m.exec(head)?.[1]
    if (!kind) continue
    const body = bodies.join("").replace(/\s+/g, " ").trim()
    const named = /grants\.contains\(\{ action: "([^"]+)"/.exec(body)?.[1]
    const itself = body.includes("grants.contains({ action: context.permission,")
    for (const [, action] of head.matchAll(/Action::"([^"]+)"/g)) {
      const grant = itself ? action : named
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

export function permissionsIn(source, { permissions }) {
  const [code] = source.split(/#\[cfg\(test\)\]\s*mod /)
  return Object.keys(permissions).filter((permission) => code.includes(`"${permission}"`))
}

export function statementIn(policies, id) {
  const [, after = ""] = policies.split(`@id("${id}")`)
  return after.split("\n@id(")[0]
}

export function secondChecksIn(sources) {
  const found = {}
  for (const [file, source] of Object.entries(sources))
    for (const [, action] of source
      .split(/#\[cfg\(test\)\]\s*mod /)[0]
      .matchAll(/admit_grant\(\s*[^";)]*?"([^"]+)"/g))
      (found[file] ??= {})[action] = true
  return found
}

export function namesInput() {
  const names = json("protocol/product/names.json")
  const manifest = json("protocol/product/manifest.json")
  const methods = new Set(Object.keys(manifest.methods))
  const cedar = "crates/nessa-auth/src/adapters/cedar"
  const policies = read(`${cedar}/policies.cedar`)
  const product = "crates/nessa-gateway/src/product"
  const byTopic = Object.fromEntries(
    Object.entries(names.methods).map(([today, row]) => [row.client, today]),
  )
  return {
    names,
    manifest,
    definitions: json("protocol/product/v1.json").$defs,
    policyActions: Object.keys(json(`${cedar}/schema.json`).Nessa.actions),
    policy: policyIn(policies),
    paired: pairedIn(read(`${product}/read_access.rs`)),
    namedAgain: Object.fromEntries(
      Object.keys(names.namedAgain).map((place) => {
        const [file, statement] = place.split("#")
        const source = read(file)
        return [
          place,
          permissionsIn(statement ? statementIn(source, statement) : source, names),
        ]
      }),
    ),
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
    calls: new Map(
      Object.entries(names.callers).map(([caller, { file }]) => [
        caller,
        callsIn(read(file), methods, flatCalls, byTopic),
      ]),
    ),
  }
}
