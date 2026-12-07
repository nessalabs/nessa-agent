import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"

const models = [
  "services/gateway/AgentAccounts.tla",
  "services/gateway/ConversationAccount.tla",
  "services/gateway/AgentAccountSignIn.tla",
]

const tla = (path) =>
  readFileSync(
    fileURLToPath(new URL(`../../docs/state/tla/${path}`, import.meta.url)),
    "utf8",
  )

const view = (path) => {
  const match = tla(path).match(
    /^\\\* BEGIN account view[\s\S]*?^\\\* END account view$/m,
  )
  assert.ok(match, `${path} has no account view block`)
  return match[0]
}

test("the three account models share one account view and one admission rule", () => {
  const [first, ...rest] = models
  for (const model of rest) {
    assert.equal(view(model), view(first), `${model} drifted from ${first}`)
  }
})

test("no account model defines admission outside the shared view", () => {
  for (const model of models) {
    const outside = tla(model).replace(view(model), "")
    assert.doesNotMatch(outside, /^Admissible\(/m, model)
    assert.doesNotMatch(outside, /^SignInPurposes ==/m, model)
  }
})
