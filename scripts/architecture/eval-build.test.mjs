import assert from "node:assert/strict"
import { execFileSync } from "node:child_process"
import { readFileSync } from "node:fs"
import test from "node:test"
import {
  cargoFailures,
  EVAL_ACTION,
  evalBuildFailures,
  simWriterFailures,
  workflowFailures,
} from "./eval-build.mjs"

test("only a feature named eval turns on the active control or the sim clock", () => {
  assert.deepEqual(
    cargoFailures(
      "crates/a/Cargo.toml",
      '[features]\neval = ["nessa-eval-control/active"]\n',
    ),
    [],
  )
  assert.deepEqual(
    cargoFailures(
      "crates/nessa-eval-control/Cargo.toml",
      '[features]\nactive = ["nessa-timer/sim-clock"]\n',
    ),
    [],
  )
  assert.equal(
    cargoFailures(
      "crates/a/Cargo.toml",
      '[features]\ndefault = ["nessa-eval-control/active"]\n',
    ).length,
    1,
  )
  assert.equal(
    cargoFailures(
      "crates/a/Cargo.toml",
      '[features]\nfast = ["x", "nessa-timer/sim-clock"]\n[dependencies]\n',
    ).length,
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
    cargoFailures(
      "crates/a/Cargo.toml",
      '[dependencies]\nnessa-timer = { path = "../nessa-timer", features = ["runtime"] }\n',
    ),
    [],
  )
})

test("a feature that reaches eval through another feature is refused too", () => {
  assert.deepEqual(
    cargoFailures(
      "crates/nessa-server/Cargo.toml",
      '[features]\neval = ["nessa-data/eval"]\ndefault = ["fast"]\nfast = ["eval"]\n',
    ),
    [
      "crates/nessa-server/Cargo.toml: feature default enables eval; only a feature named eval may (docs/design/eval-suite.md, Eval binary)",
      "crates/nessa-server/Cargo.toml: feature fast enables eval; only a feature named eval may (docs/design/eval-suite.md, Eval binary)",
    ],
  )
  assert.equal(
    workflowFailures(
      ".github/workflows/x.yml",
      "run: cargo build -p nessa-server --all-features\n",
    ).length,
    1,
  )
  assert.equal(
    workflowFailures(
      ".github/workflows/x.yml",
      "run: cargo test --workspace --all-features\n",
    ).length,
    1,
  )
  assert.deepEqual(
    workflowFailures(
      ".github/workflows/x.yml",
      "run: cargo test -p nessa-app-package --all-features\n",
    ),
    [],
  )
})

test("the guard also reads the eval features of nessa-server and nessa-data, table-form dependencies and grouped imports", () => {
  assert.equal(
    cargoFailures("src-tauri/Cargo.toml", '[features]\ndefault = ["nessa-data/eval"]\n')
      .length,
    1,
  )
  assert.equal(
    cargoFailures(
      "crates/a/Cargo.toml",
      '[dependencies.nessa-timer]\npath = "../nessa-timer"\nfeatures = ["sim-clock"]\n',
    ).length,
    1,
  )
  assert.equal(
    simWriterFailures("crates/a/src/lib.rs", "use nessa_timer::clock::{now, sim};")
      .length,
    1,
  )
})

test("only the eval-world action builds nessa-server with eval", () => {
  const build =
    "cargo build -p nessa-server --features nessa-server/terminals,nessa-server/eval"
  assert.deepEqual(workflowFailures(EVAL_ACTION, build), [])
  assert.equal(workflowFailures(".github/workflows/eval.yml", build).length, 1)
  assert.deepEqual(
    workflowFailures(".github/workflows/eval.yml", "nessa-server/terminals"),
    [],
  )
})

test("only the eval control crate moves the sim clock", () => {
  const writes = "nessa_timer::clock::sim::apply(totals);"
  assert.deepEqual(
    simWriterFailures("crates/nessa-eval-control/src/control.rs", writes),
    [],
  )
  assert.equal(simWriterFailures("crates/nessa-gateway/src/lib.rs", writes).length, 1)
  assert.deepEqual(
    simWriterFailures("crates/nessa-gateway/src/lib.rs", "clock::now()"),
    [],
  )
})

test("the repository keeps every rule", () => {
  const files = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard"],
    {
      encoding: "utf8",
    },
  )
    .split("\n")
    .filter(
      (file) =>
        file === "Cargo.toml" ||
        file.endsWith("/Cargo.toml") ||
        file.startsWith(".github/") ||
        (file.startsWith("crates/") && file.endsWith(".rs")),
    )
  assert.deepEqual(
    evalBuildFailures(files, (path) => readFileSync(path, "utf8")),
    [],
  )
})

test("the action, the contract and the world name one eval build command", async () => {
  const { EVAL_BUILD_COMMAND } =
    await import("../../verification/eval/src/gateway-env.ts")
  const action = readFileSync(EVAL_ACTION, "utf8")
  assert.ok(
    action.includes(EVAL_BUILD_COMMAND),
    `${EVAL_ACTION} does not run ${EVAL_BUILD_COMMAND}`,
  )
  const contract = readFileSync("docs/design/eval-suite.md", "utf8").replace(/\s+/g, " ")
  assert.ok(
    contract.includes(`\`${EVAL_BUILD_COMMAND}\``),
    "docs/design/eval-suite.md names another build command",
  )
})
