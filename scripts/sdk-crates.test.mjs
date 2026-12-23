import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"
import { RUST_TEST_PACKAGES } from "./ci-plan.mjs"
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
    assert.deepEqual(selected(scripts[name]), SDK_CRATES, name)
  const coverage = read("scripts/check-sdk-domain-coverage.sh")
  assert.deepEqual(
    selected(/^CARGO_TARGET_DIR=.*cargo llvm-cov.*$/m.exec(coverage)[0]),
    SDK_CRATES,
  )
  for (const name of SDK_CRATES)
    assert.ok(RUST_TEST_PACKAGES.includes(name), `${name} is missing from ci-plan`)
})
