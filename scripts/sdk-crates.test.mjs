import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { packageGroups, workspaceMembers, workspacePackages } from "./rust-packages.mjs"
import { SDK_CRATES } from "./sdk-crates.mjs"

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8")
const selected = (command) =>
  [...command.matchAll(/-p (nessa-[a-z-]+)/g)].map((match) => match[1])

test("the SDK crates are nessa-sdk and every crate it re-exports", () => {
  const manifest = read("crates/nessa-sdk/Cargo.toml")
  const dependencies = manifest.split("[dependencies]\n")[1].split("\n[")[0]
  const names = [...dependencies.matchAll(/^(nessa-[a-z-]+) = /gm)].map(
    (match) => match[1],
  )
  assert.deepEqual([...SDK_CRATES].sort(), [...names, "nessa-sdk"].sort())
})

test("every command over the SDK selects all of its crates", () => {
  const { scripts } = JSON.parse(read("package.json"))
  for (const name of ["sdk:fmt:check", "sdk:clippy", "sdk:test"])
    assert.match(scripts[name], /^node scripts\/rust-packages\.mjs sdk cargo /, name)
  const coverage = read("scripts/check-sdk-domain-coverage.sh")
  assert.deepEqual(
    selected(/^CARGO_TARGET_DIR=.*cargo llvm-cov.*$/m.exec(coverage)[0]),
    SDK_CRATES,
  )
  const { tested, sdk } = packageGroups(workspacePackages())
  assert.deepEqual(sdk, SDK_CRATES)
  for (const name of SDK_CRATES) assert.ok(tested.includes(name), name)
})

test("[EMBED-020|test|one-user] only nessa-server and its backup crate build on nessa-sdk", () => {
  const users = workspaceMembers().filter((dir) =>
    /^nessa-sdk\b|^\[.*dependencies\.nessa-sdk\]|package\s*=\s*"nessa-sdk"/m.test(
      read(`${dir}/Cargo.toml`),
    ),
  )
  assert.deepEqual(users, ["crates/nessa-server", "crates/nessa-server-backup"])
})
