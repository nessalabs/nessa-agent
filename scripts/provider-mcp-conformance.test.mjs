import assert from "node:assert/strict"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { checkProvider, withinByteLimits } from "./providers/mcp-conformance.mjs"

const provider = fileURLToPath(
  new URL("./providers/mcp-reference-provider.mjs", import.meta.url),
)

function check(mode, options = {}) {
  return checkProvider({
    command: process.execPath,
    args: [provider, mode],
    scope: "fixture",
    ...options,
  })
}

test("a conforming provider passes", async () => {
  assert.deepEqual(await check("conforming"), { ok: true, problems: [] })
})

test("a scan larger than the page budget is inconclusive, not a contract failure", async () => {
  const result = await check("conforming", { maxScanPages: 1 })
  assert.equal(result.ok, false)
  assert.deepEqual(result.problems, [])
  assert.match(result.inconclusive.join(), /more than 1 pages/)
})

test("a provider whose versions are at the schema's maximum length passes", async () => {
  assert.deepEqual(await check("longest-version"), { ok: true, problems: [] })
})

test("an item that changes during qualification is inconclusive, not a contract failure", async () => {
  const result = await check("races")
  assert.equal(result.ok, false)
  assert.deepEqual(result.problems, [])
  assert.match(
    result.inconclusive.join(),
    /provider_read: not exercised, the provider answered conflict/,
  )
})

test("a comment body is limited by its UTF-8 bytes, not its characters", () => {
  assert.equal(
    withinByteLimits("provider_comment.input", { body: "é".repeat(32_768) }),
    true,
  )
  assert.equal(
    withinByteLimits("provider_comment.input", { body: "é".repeat(32_769) }),
    false,
  )
  assert.equal(
    withinByteLimits("provider_comment.input", { body: "a".repeat(65_536) }),
    true,
  )
})

test("throttling on the stale-version probe is inconclusive, not a contract failure", async () => {
  const result = await check("throttles-stale")
  assert.equal(result.ok, false)
  assert.deepEqual(result.problems, [])
  assert.match(
    result.inconclusive.join(),
    /provider_read: not exercised, the provider answered rateLimited/,
  )
})

test("a cursor that expires during qualification is inconclusive, not a contract failure", async () => {
  const result = await check("expires")
  assert.equal(result.ok, false)
  assert.deepEqual(result.problems, [])
  assert.match(
    result.inconclusive.join(),
    /provider_changed: not exercised, the provider answered cursorExpired/,
  )
})

test("a push provider whose changes resource is on a later list page passes", async () => {
  assert.deepEqual(await check("push-paged"), { ok: true, problems: [] })
})

test("throttling while opening the scope is inconclusive, not a contract failure", async () => {
  const result = await check("throttles-open")
  assert.equal(result.ok, false)
  assert.deepEqual(result.problems, [])
  assert.match(
    result.inconclusive.join(),
    /provider_open: not exercised, the provider answered rateLimited/,
  )
})

test("a provider that logs heavily to stderr still passes", async () => {
  assert.deepEqual(await check("noisy"), { ok: true, problems: [] })
})

for (const [mode, problem] of [
  ["no-output-schema", "provider_describe: no outputSchema"],
  ["loose-schema", "provider_describe: listed schema is not the contract's"],
  ["garbage", "provider wrote a line that is not JSON"],
  ["ignores-capabilities", "provider_comment: answered without the comment capability"],
  ["stuck", "provider_changed: more=true without advancing the cursor"],
  ["scan-unsupported", "provider_changed: a required check could not run (unsupported)"],
  ["replay-differs", "provider_changed: replaying a cursor gave a different page"],
  ["read-unsupported", "provider_read: a required check could not run (unsupported)"],
  ["loosens", "provider_visible: I_1 loosened its classification"],
  ["answers-stale", "provider_read: I_1 answered an unknown version"],
]) {
  test(`a provider that breaks the contract is caught: ${mode}`, async () => {
    const result = await check(mode)
    assert.equal(result.ok, false)
    assert.ok(result.problems.includes(problem), JSON.stringify(result.problems))
  })
}
