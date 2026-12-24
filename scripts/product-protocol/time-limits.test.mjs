import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { test } from "node:test"

import { publishedMethodTypes } from "./published-contract.mjs"
import { productOutputs } from "./outputs.mjs"
import {
  answeredWithin,
  commonTimeLimits,
  ownedTimeLimits,
  rustTimeLimit,
} from "./time-limits.mjs"

const read = (path) => readFileSync(new URL(`../../${path}`, import.meta.url), "utf8")
const product = await import(
  new URL("../../packages/nessa-client/src/generated/product.ts", import.meta.url)
)
const budgets = JSON.parse(read("protocol/defaults/agent-startup-budgets.json"))
const table = JSON.parse(read("protocol/product/method-facts.json"))
const methods = JSON.parse(read("protocol/product/manifest.json")).methods
const owned = ownedTimeLimits(product, budgets)
const common = commonTimeLimits(table.timeLimits)

const seconds = { type: "integer", minimum: 1, maximum: 600 }
const limit = (declared, lane = "requests") =>
  answeredWithin(declared, {
    owned,
    common,
    lane,
    takes: { place: {}, thing: {}, seconds, endless: { type: "integer", minimum: 1 } },
    required: ["thing", "seconds", "endless"],
    refuse: (reason) => {
      throw new Error(reason)
    },
  })

test("[CONTRACT-022|test|a-limit-with-an-owner-is-named] a limit somebody else owns is read from its owner", () => {
  const { deletion, client, workspace } = budgets
  const chatDeletion = deletion.worstCaseMs + client.marginMs
  assert.deepEqual(limit("chatDeletion"), { ms: chatDeletion })
  assert.deepEqual(limit("workspaceStart"), { ms: workspace.connectMs + chatDeletion })
  assert.throws(() => limit("tea"), /names no limit tea/)
  assert.throws(() => limit("toString"), /names no limit toString/)
  const slow = Object.entries(table.methods).filter(([, fact]) => fact.answeredWithin)
  const named = (name) =>
    slow
      .filter(([, fact]) => (fact.answeredWithin.limit ?? fact.answeredWithin) === name)
      .map(([method]) => method)
  assert.deepEqual(named("chatDeletion"), [
    "conversation.delete",
    "apps.update",
    "apps.uninstall",
    "apps.blockSource",
    "apps.setPermission",
    "apps.revokeCredentials",
    "apps.stop",
  ])
  assert.deepEqual(named("workspaceStart"), [
    "conversation.create",
    "conversation.send",
    "conversation.steer",
    "conversation.remove",
    "conversation.stop",
    "conversation.message",
    "conversation.close",
    "conversation.reorder",
    "artifact.save",
    "conversation.setApprovalMode",
    "conversation.setModel",
    "conversation.switchAgent",
    "conversation.startFresh",
    "conversation.fork",
    "conversation.resetSandbox",
    "issue.create",
    "issue.handOff",
  ])
  for (const name of Object.keys(owned)) assert.notEqual(named(name).length, 0, name)
})

test("[CONTRACT-022|test|only-a-real-limit] a limit that says nothing, or cannot be read from a call, is refused", () => {
  assert.equal(limit(undefined), undefined)
  assert.throws(() => limit(undefined, "appCalls"), /say answeredWithin/)
  for (const short of [0, -1, 1.5, common.ordinaryMs / 1000, null, true, "", []])
    assert.throws(() => limit(short), Error, JSON.stringify(short))
  assert.throws(() => limit(3_000_000), /longer than a timer/)
  assert.throws(() => limit({ limit: 60 }), /with or plus/)
  assert.throws(
    () => limit({ limit: 60, with: ["place"], plus: "seconds" }),
    /with or plus/,
  )
  assert.throws(() => limit({ limit: 60, when: "place" }), /unknown field when/)
  assert.throws(() => limit({ limit: 60, with: [] }), /list of params/)
  for (const name of ["thing", "gone"])
    assert.throws(() => limit({ limit: 60, with: [name] }), /can leave out/)
  for (const name of ["place", "endless", "gone"])
    assert.throws(() => limit({ limit: 60, plus: name }), /with a maximum/)
  for (const declared of [undefined, {}, { ordinarySeconds: 25 }])
    assert.throws(() => commonTimeLimits(declared), /timeLimits must say/)
  for (const travelSeconds of [0, 1.5, "5"])
    assert.throws(
      () => commonTimeLimits({ ordinarySeconds: 25, travelSeconds }),
      /whole number/,
    )
})

test("[CONTRACT-022|test|both-sides-have-the-limits] the gateway's type and the client's table say the same limit", async () => {
  const { productMethodRules, productTimeLimits } = await import(
    new URL(`../../${productOutputs.methodRules}`, import.meta.url)
  )
  assert.deepEqual({ ...productTimeLimits }, common)
  assert.equal(
    rustTimeLimit(limit(60)),
    "TimeLimit::Always(Duration::from_millis(60000))",
  )
  assert.equal(
    rustTimeLimit(limit({ limit: 60, with: ["place"] })),
    'TimeLimit::With(&["place"], Duration::from_millis(60000))',
  )
  assert.equal(
    rustTimeLimit(limit({ limit: 60, plus: "seconds" })),
    'TimeLimit::Plus("seconds", Duration::from_millis(60000))',
  )
  const rust = publishedMethodTypes()
  const inRust = [
    ...rust.matchAll(
      /NAME: &'static str = "([^"]+)";[^}]*?ANSWERED_WITHIN: TimeLimit =\s*([^;]+);/g,
    ),
  ]
  assert.equal(inRust.length, Object.keys(methods).length)
  for (const [, method, said] of inRust) {
    const within = productMethodRules[method]?.answeredWithin
    assert.equal(said.replace(/\s+/g, " "), rustTimeLimit(within), method)
  }
})
