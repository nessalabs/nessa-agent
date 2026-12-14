import assert from "node:assert/strict"
import { chmodSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

import { runtimeExecutables, verifyRuntimeLayout } from "./runtime-layout.mjs"

test("desktop platform layouts name their bundled executables", () => {
  assert.deepEqual(runtimeExecutables("darwin"), {
    node: "node",
    gateway: "nessa",
    mcp: "nessa-mcp",
    terminalHelper: "nessa-terminal-helper",
  })
  assert.equal(runtimeExecutables("linux"), runtimeExecutables("darwin"))
  assert.deepEqual(runtimeExecutables("win32"), {
    node: "node.exe",
    gateway: "nessa.exe",
    mcp: "nessa-mcp.exe",
  })
  assert.throws(() => runtimeExecutables("freebsd"), /does not support freebsd/)
})

test("verifyRuntimeLayout requires every executable on disk and in manifest.json", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "nessa-runtime-layout-"))
  t.after(() => rmSync(dir, { recursive: true, force: true }))
  const required = Object.values(runtimeExecutables("darwin"))
  for (const name of required) writeFileSync(join(dir, name), name, { mode: 0o755 })
  writeFileSync(join(dir, "manifest.json"), JSON.stringify({ executables: required }))

  assert.deepEqual(verifyRuntimeLayout(dir, "darwin"), required)

  writeFileSync(
    join(dir, "manifest.json"),
    JSON.stringify({
      executables: required.filter((name) => name !== "nessa-terminal-helper"),
    }),
  )
  assert.throws(
    () => verifyRuntimeLayout(dir, "darwin"),
    /does not list required executable: nessa-terminal-helper/,
  )

  writeFileSync(join(dir, "manifest.json"), JSON.stringify({ executables: required }))
  if (process.platform !== "win32") {
    chmodSync(join(dir, "nessa-terminal-helper"), 0o644)
    assert.throws(
      () => verifyRuntimeLayout(dir, "darwin"),
      /not executable: nessa-terminal-helper/,
    )
    chmodSync(join(dir, "nessa-terminal-helper"), 0o755)
  }

  rmSync(join(dir, "nessa-terminal-helper"))
  assert.throws(
    () => verifyRuntimeLayout(dir, "darwin"),
    /missing required executable: nessa-terminal-helper/,
  )
})
