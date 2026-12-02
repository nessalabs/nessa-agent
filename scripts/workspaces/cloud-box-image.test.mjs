import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { installScript, releasePath, repin, workspaceImage } from "./cloud-box-image.mjs"

const source = readFileSync(releasePath, "utf8")
const revision = "a".repeat(40)

test("repins only the Cloud Box image and names the commit it was made at", () => {
  const next = repin(source, "bsh_Next-image_1", revision)
  assert.match(next, /const CLOUD_BOX_IMAGE: &str = "bsh_Next-image_1";/)
  assert.match(next, new RegExp(`install-cloud-box\` run in it at ${revision}\\.`))
  assert.equal(workspaceImage(next), workspaceImage(source))
  assert.match(next, /const AGENT37_TEMPLATE/)
  assert.equal(repin(next, "bsh_Next-image_1", revision), next)
})

test("refuses an answer that is not a Boat image or a commit", () => {
  assert.throws(() => repin(source, "nessa-runtime@1", revision))
  assert.throws(() => repin(source, "bsh_ok", "main"))
})

test("the install refuses to go on without the terminal library and removes its checkout", () => {
  const script = installScript(revision).split("\n")
  const ghostty = script.indexOf('test -n "${PTY_RUNTIME_GHOSTTY_SOURCE:-}"')
  assert.ok(ghostty > script.indexOf('eval "$ghostty"'))
  assert.ok(ghostty < script.indexOf("node scripts/desktop/prepare-linux.mjs"))
  assert.equal(script[0], "set -euo pipefail")
  assert.equal(script.at(-1), "cd / && rm -rf /tmp/nessa-image")
})
