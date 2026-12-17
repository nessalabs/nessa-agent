import assert from "node:assert/strict"
import test from "node:test"
import { fileURLToPath } from "node:url"
import { checkProvider } from "./providers/mcp-conformance.mjs"

const provider = fileURLToPath(
  new URL("./providers/mcp-reference-provider.mjs", import.meta.url),
)

function check(mode) {
  return checkProvider({
    command: process.execPath,
    args: [provider, mode],
    scope: "fixture",
  })
}

test("a conforming provider passes", async () => {
  assert.deepEqual(await check("conforming"), { ok: true, problems: [] })
})

for (const [mode, problem] of [
  ["no-output-schema", "provider_describe: no outputSchema"],
  ["stuck", "provider_changed: more=true without advancing the cursor"],
  ["loosens", "provider_visible: I_1 loosened its classification"],
  ["answers-stale", "provider_read: I_1 answered an unknown version"],
]) {
  test(`a provider that breaks the contract is caught: ${mode}`, async () => {
    const result = await check(mode)
    assert.equal(result.ok, false)
    assert.ok(result.problems.includes(problem), JSON.stringify(result.problems))
  })
}
