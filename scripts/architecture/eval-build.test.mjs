import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import test from "node:test"
import { cargoFailures, EVAL_ACTION, evalBuildFailures, workflowFailures } from "./eval-build.mjs"

test("only a feature named eval turns on the active control or the sim clock", () => {
  assert.deepEqual(cargoFailures("crates/a/Cargo.toml", '[features]\neval = ["nessa-eval-control/active"]\n'), [])
  assert.deepEqual(
    cargoFailures("crates/nessa-eval-control/Cargo.toml", '[features]\nactive = ["nessa-timer/sim-clock"]\n'),
    [],
  )
  assert.equal(
    cargoFailures("crates/a/Cargo.toml", '[features]\ndefault = ["nessa-eval-control/active"]\n').length,
    1,
  )
  assert.equal(
    cargoFailures("crates/a/Cargo.toml", '[features]\nfast = ["x", "nessa-timer/sim-clock"]\n[dependencies]\n').length,
    1,
  )
  assert.equal(
    cargoFailures(
      "crates/a/Cargo.toml",
      '[dependencies]\nnessa-eval-control = { path = "../nessa-eval-control", features = ["active"] }\n',
    ).length,
    1,
  )
  assert.deepEqual(
    cargoFailures("crates/a/Cargo.toml", '[dependencies]\nnessa-timer = { path = "../nessa-timer", features = ["runtime"] }\n'),
    [],
  )
})

test("only the eval-world action builds nessa-server with eval", () => {
  const build = "cargo build -p nessa-server --features nessa-server/terminals,nessa-server/eval"
  assert.deepEqual(workflowFailures(EVAL_ACTION, build), [])
  assert.equal(workflowFailures(".github/workflows/eval.yml", build).length, 1)
  assert.deepEqual(workflowFailures(".github/workflows/eval.yml", "nessa-server/terminals"), [])
})

test("the repository keeps both rules", () => {
  const files = execFileSync("git", ["ls-files", "--cached", "--others", "--exclude-standard"], {
    encoding: "utf8",
  })
    .split("\n")
    .filter((file) => file === "Cargo.toml" || file.endsWith("/Cargo.toml") || file.startsWith(".github/"))
  assert.deepEqual(evalBuildFailures(files, (path) => readFileSync(path, "utf8")), [])
})
