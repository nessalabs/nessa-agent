import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

// The pair prepare tests skip when the gateway, the fake key service, or
// openssl is absent. The frontend job is where `pnpm eval:test` runs, so
// that job has to put the two binaries on disk before the tests start.
// The full eval-world action also installs a browser and the web window,
// which these tests do not start.

test("the eval core job builds the gateway and the fake key service before the tests", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  const jobs = workflow.slice(workflow.search(/^jobs:\r?\n/m))
  const start = jobs.search(/^  frontend:\r?$/m)
  assert.ok(start >= 0, "frontend job is missing")
  const next = jobs.slice(start + 1).search(/^  [a-z][a-z0-9-]*:\r?$/m)
  const job = jobs.slice(start, next < 0 ? jobs.length : start + 1 + next)

  const build = job.indexOf("name: Build the gateway and the fake key service")
  const tests = job.indexOf("name: Test the evaluation suite's core")
  assert.ok(build >= 0, "the gateway build step is missing")
  assert.ok(tests > build, "eval:test runs before the bins exist")

  const buildStep = job.slice(build, tests)
  assert.match(buildStep, /if: \$\{\{ !cancelled\(\) \}\}/)
  assert.match(buildStep, /cargo build -p nessa-server --bin nessa/)
  assert.match(
    buildStep,
    /cargo build -p nessa-kms-aws --features fake --bin nessa-fake-kms/,
  )
  assert.match(buildStep, /command -v openssl/)
  assert.equal(buildStep.includes("eval-world"), false)
  assert.equal(buildStep.includes("terminals"), false)

  const cache = job.slice(0, build)
  assert.match(cache, /uses: Swatinem\/rust-cache@v2/)
  assert.match(cache, /github\.event\.inputs\.rust-cache != 'cold'/)
  assert.match(cache, /shared-key: eval-core/)
  assert.match(cache, /cache-workspace-crates: "true"/)
  assert.match(cache, /save-if: \$\{\{ github\.ref == 'refs\/heads\/main' \}\}/)
  assert.match(buildStep, /timeout --kill-after=30s 2m apt-get install -y openssl/)
  assert.match(job, /uses: dtolnay\/rust-toolchain@stable/)

  const testStep = job.slice(tests)
  assert.match(testStep, /if: \$\{\{ !cancelled\(\) \}\}/)
  assert.match(testStep, /pnpm eval:test/)
})
