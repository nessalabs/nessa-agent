import { spawnSync } from "node:child_process"
import { dirname, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { strict as assert } from "node:assert"
import { test } from "node:test"

const script = resolve(dirname(fileURLToPath(import.meta.url)), "preflight.mjs")

function run(args, env = {}) {
  return spawnSync(process.execPath, [script, ...args], {
    encoding: "utf8",
    env: { ...process.env, ...env },
  })
}

test("an unknown stage is refused, with the stages that exist", () => {
  const { status, stderr } = run(["nonsense"])
  assert.equal(status, 1)
  assert.match(stderr, /"nonsense" is not a stage/)
  assert.match(stderr, /gateway-ports\.json/)
})

test("a refusal names a command to run", () => {
  const { stderr } = run(["nonsense"])
  assert.match(stderr, /just start/)
})

test("nothing is installed or built on the way to refusing a stage", () => {
  const { stdout, stderr } = run(["nonsense"])
  assert.doesNotMatch(`${stdout}${stderr}`, /npm ci|Compiling|building the gateway/)
})

test("progress is written to stderr, leaving stdout to the command", () => {
  const { stdout } = run(["nonsense"])
  assert.equal(stdout, "")
})

test("importing the module neither installs nor builds", async () => {
  const before = Date.now()
  await import(script)
  assert.ok(Date.now() - before < 5000, "importing should not run a build")
})
