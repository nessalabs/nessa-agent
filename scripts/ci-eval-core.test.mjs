import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

const read = (path) =>
  readFileSync(new URL(`../.github/${path}`, import.meta.url), "utf8")

test("the eval core tests run where the gateway and the fake key service were unpacked", () => {
  const workflow = read("workflows/local-auth.yml")
  const jobs = workflow.slice(workflow.search(/^jobs:\r?\n/m))
  const start = jobs.search(/^  live-world:\r?$/m)
  assert.ok(start >= 0, "live-world job is missing")
  const next = jobs.slice(start + 1).search(/^  [a-z][a-z0-9-]*:\r?$/m)
  const job = jobs.slice(start, next < 0 ? jobs.length : start + 1 + next)
  assert.equal(workflow.split("pnpm eval:test").length - 1, 1)

  const world = job.indexOf("uses: ./.github/actions/eval-world")
  const tests = job.indexOf("name: Test the evaluation suite's core")
  assert.ok(world >= 0, "the programs are not unpacked")
  assert.ok(tests > world, "eval:test runs before the bins exist")
  assert.match(job.slice(world, tests), /^ {10}built: eval-programs\r?$/m)

  const step = job.slice(tests, job.indexOf("\n      - ", tests))
  assert.match(step, /if: \$\{\{ !cancelled\(\) \}\}/)
  assert.match(step, /test -x target\/debug\/nessa\r?\n/)
  assert.match(step, /test -x target\/debug\/nessa-fake-kms\r?\n/)
  assert.match(step, /command -v openssl\r?\n/)
  assert.match(step, /pnpm eval:test/)
  assert.match(
    read("actions/eval-world/action.yml"),
    /cargo build -p nessa-kms-aws --features fake --bin nessa-fake-kms/,
  )
})
