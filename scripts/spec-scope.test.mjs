import assert from "node:assert/strict"
import test from "node:test"

import { boundPages, checkedCrates, outputs, scope } from "./spec-scope.mjs"

const crates = ["nessa-host-core"]
const pages = ["host-remote-remote-operation"]

test("a change to a checked crate, its tests or the nextest profile runs rule evidence without every model", () => {
  for (const file of [
    "crates/nessa-host-core/src/client/operation.rs",
    "crates/nessa-host-core/tests/client/operation.rs",
    ".config/nextest.toml",
  ]) {
    assert.deepEqual(
      scope([file], crates, pages),
      {
        models: false,
        evidence: true,
        probes: "--page=host-remote-remote-operation",
      },
      file,
    )
  }
})

test("a rule file, a proof or the evidence scripts run rule evidence", () => {
  for (const file of [
    "design/features/host/update-run.md",
    "crates/other/src/step_proofs.rs",
    "scripts/spec-evidence.sh",
    "scripts/spec-scope.mjs",
  ]) {
    assert.equal(scope([file], crates, pages).evidence, true, file)
  }
})

test("a state page or model script runs every model and every control, then rule evidence", () => {
  for (const file of [
    "docs/state/services/host/remote/remote-operation.md",
    "scripts/state-docs/check.mjs",
  ]) {
    assert.deepEqual(
      scope([file], crates, pages),
      { models: true, evidence: true, probes: "--registered" },
      file,
    )
  }
})

test("a crate with no rule checks and an unrelated file run neither", () => {
  assert.deepEqual(
    scope(["crates/nessa-gateway/src/lib.rs", "README.md"], crates, pages),
    {
      models: false,
      evidence: false,
      probes: "--page=host-remote-remote-operation",
    },
  )
})

test("with no bound model page the controls fall back to every registered one", () => {
  assert.equal(scope([".config/nextest.toml"], crates, []).probes, "--registered")
})

test("this repository's checked crates and bound pages include the host run", () => {
  assert.ok(checkedCrates(process.cwd()).includes("nessa-host-core"))
  assert.ok(boundPages(process.cwd()).includes("host-remote-remote-operation"))
})

test("outputs are one key per line for GITHUB_OUTPUT", () => {
  assert.equal(
    outputs({ models: false, evidence: true, probes: "--page=a --page=b" }),
    "models=false\nevidence=true\nprobes=--page=a --page=b\n",
  )
})

test("a change to a replayed implementation source triggers evidence without every model", () => {
  assert.deepEqual(
    scope(["src/desktop/workspace/model/chat-details.ts"], crates, pages),
    {
      models: false,
      evidence: true,
      probes: "--page=host-remote-remote-operation",
    },
  )
})
