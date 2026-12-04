/** Bare Node, no `node_modules`, like the rule it tests. */
import assert from "node:assert/strict"
import test from "node:test"

import { importedPaths } from "./imported-paths.mjs"
import { sampleBoundaryViolations } from "./sample-boundary.mjs"

const refused = (path, text) => sampleBoundaryViolations(path, importedPaths(text))

test("production code reaching the sample is refused, however it imports", () => {
  for (const [path, text] of [
    [
      "src/desktop/dependencies.ts",
      'import { inMemorySource } from "./workspace/sample"',
    ],
    [
      "src/desktop/ui/desktop-window.tsx",
      'import { sampleChanges } from "../workspace/adapters/in-memory/sample-changes"',
    ],
    [
      "src/desktop/workspace/ui/panes/pane.tsx",
      'const m = await import("../../../widgets/fixture/sample-plugin")',
    ],
    ["src/desktop/main.tsx", 'import { samplePlugin } from "./widgets/sample"'],
  ])
    assert.equal(refused(path, text).length, 1, `${path}: ${text}`)
})

test("the sample's own composition, sample modules and tests may reach it", () => {
  for (const [path, text] of [
    [
      "src/desktop/sample-workspace.ts",
      'import { inMemorySource } from "./workspace/sample"',
    ],
    [
      "src/desktop/seeded-window.ts",
      'import { seededWorkspace } from "./workspace/sample"',
    ],
    [
      "src/desktop/workspace/sample.ts",
      'export { sampleChanges } from "./adapters/in-memory/sample-changes"',
    ],
    [
      "src/desktop/subagents/adapters/in-memory/sample-source.ts",
      'import { labsSamples } from "../../../workspace/adapters/in-memory/sample-labs"',
    ],
    [
      "src/desktop/dependencies.test.ts",
      'import { samplePlugin } from "./widgets/sample"',
    ],
    ["src/desktop/workspace/testing.ts", 'import { inMemorySource } from "./sample"'],
    ["src/desktop/main.tsx", 'const sample = await import("./sample-workspace")'],
    ["src/desktop/dependencies.ts", 'import { gatewaySource } from "./workspace"'],
  ])
    assert.deepEqual(refused(path, text), [], `${path}: ${text}`)
})
