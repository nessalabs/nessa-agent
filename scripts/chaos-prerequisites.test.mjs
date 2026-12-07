// Exercise the workflow's actual guard, including failure before and after build.
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { runInNewContext } from "node:vm"
import test from "node:test"

const workflow = readFileSync(
  new URL("../.github/workflows/local-auth.yml", import.meta.url),
  "utf8",
)
// Chaos runs in its own job beside the stress check, on that job's gateway build.
const start = workflow.indexOf("  conversation-checks:\n")
const end = workflow.indexOf("\n  windows-server-tests:", start)
assert(start !== -1 && end > start)
const job = workflow.slice(start, end)
const chaos = job.slice(job.indexOf("      - name: Run the conversation chaos check\n"))
const condition = chaos.match(/^        if: \$\{\{ (.+) \}\}$/m)?.[1]
assert(condition)

function admitted(cancelled, outcome) {
  // An explicit status function lets chaos still run after stress fails.
  assert.match(condition, /cancelled\(\)/)
  const expression = condition
    .replaceAll("cancelled()", String(cancelled))
    .replaceAll("steps.gateway-build.outcome", JSON.stringify(outcome))
  // This guard uses only boolean operators and string literals, not JS code.
  assert.match(expression, /^[\s!&|=()"'a-z_]+$/)
  return runInNewContext(expression, Object.create(null), { timeout: 100 })
}

test("the readiness outcome belongs to the job's gateway build before its checks", () => {
  assert.match(
    job,
    /- id: gateway-build\n        run: \|\n          ghostty="\$\(scripts\/terminal\/ghostty\.sh\)"\n          eval "\$ghostty"\n          cargo build -p nessa-terminal-helper --features engine\n          scripts\/terminal\/assert-server-omits-ghostty\.sh\n          cargo build -p nessa-server --features nessa-server\/terminals -p nessa-mcp\n/,
  )
  assert(
    job.indexOf("- id: gateway-build") <
      job.indexOf("Run the scripted gateway checks in both browsers"),
  )
  assert(
    job.indexOf("- id: gateway-build") < job.indexOf("Run the conversation chaos check"),
  )
})

for (const outcome of ["skipped", "failure", "cancelled"]) {
  test(`does not invoke chaos when the gateway build was ${outcome}`, () => {
    assert.equal(admitted(false, outcome), false)
  })
}

test("still invokes chaos after stress assertion failure once the gateway was built", () => {
  assert.equal(admitted(false, "success"), true)
})

test("does not invoke chaos after cancellation even with a completed build", () => {
  assert.equal(admitted(true, "success"), false)
})
