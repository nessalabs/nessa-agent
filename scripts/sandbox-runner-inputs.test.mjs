import assert from "node:assert/strict"
import test from "node:test"

import { FILES_API_LIMIT, readWorkspace, workspaceGraph } from "./ci-plan.mjs"
import { FIXED_INPUTS, runnerInputs, touchesRunner } from "./sandbox-runner-inputs.mjs"

const manifest = (name, ...paths) =>
  `[package]\nname = "${name}"\n\n[dependencies]\n${paths
    .map((path, index) => `d${index} = { path = "${path}" }`)
    .join("\n")}\n`

const graph = workspaceGraph([
  {
    dir: "crates/nessa-sandbox-runner",
    manifest: manifest("nessa-sandbox-runner", "../a"),
    text: "",
  },
  { dir: "crates/a", manifest: manifest("a", "../b"), text: "" },
  { dir: "crates/b", manifest: manifest("b"), text: "" },
  { dir: "crates/read", manifest: manifest("read"), text: "" },
  { dir: "crates/unrelated", manifest: manifest("unrelated", "../a"), text: "" },
])

test("the runner's inputs are its transitive path dependencies and the fixed build inputs", () => {
  assert.deepEqual(runnerInputs(graph), [
    "crates/a/",
    "crates/b/",
    "crates/nessa-sandbox-runner/",
    ...FIXED_INPUTS,
  ])
})

test("a crate whose sources the runner reads by path is an input", () => {
  const reading = workspaceGraph([
    {
      dir: "crates/nessa-sandbox-runner",
      manifest: manifest("nessa-sandbox-runner"),
      text: "../read/src/x.rs",
    },
    { dir: "crates/read", manifest: manifest("read"), text: "" },
  ])
  assert.ok(runnerInputs(reading).includes("crates/read/"))
})

test("a change runs the workflow only when it touches an input", () => {
  const inputs = runnerInputs(graph)
  for (const filename of [
    "crates/b/src/lib.rs",
    "Cargo.lock",
    "deploy/sandbox-image/Dockerfile",
  ])
    assert.equal(touchesRunner([{ filename }], inputs), true, filename)
  for (const filename of [
    "crates/unrelated/src/lib.rs",
    "Cargo.lock.bak",
    "crates/bb/src/lib.rs",
  ])
    assert.equal(touchesRunner([{ filename }], inputs), false, filename)
  assert.equal(
    touchesRunner(
      [{ filename: "crates/elsewhere/x.rs", previous_filename: "crates/b/x.rs" }],
      inputs,
    ),
    true,
  )
})

test("a file list cut at the API limit runs the workflow", () => {
  const files = Array.from({ length: FILES_API_LIMIT }, (_, index) => ({
    filename: `docs/${index}.md`,
  }))
  assert.equal(touchesRunner(files, runnerInputs(graph)), true)
})

test("the real workspace's runner inputs exist and include the runner's own crates", () => {
  const inputs = runnerInputs(readWorkspace("."))
  for (const crate of [
    "nessa-sandbox-runner",
    "nessa-protocol",
    "nessa-timer",
    "nessa-agent-install",
  ])
    assert.ok(inputs.includes(`crates/${crate}/`), crate)
})
