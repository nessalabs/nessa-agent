import assert from "node:assert/strict"
import test from "node:test"

import { checkFrontend } from "./check-frontend-changed.mjs"

const files = [
  "src/new file.ts",
  "src/deleted.ts",
  "src/new file.test.ts",
  "scripts/pre-push.mjs",
  "packages/github-webhooks/src/worker.ts",
  "verification/desktop/scripts/smoke.mjs",
]

test("format and lint receive existing owned files; the related graph also receives deletions", () => {
  const seen = []
  const status = checkFrontend(
    files,
    (tool, args) => {
      seen.push([tool, args.filter((arg) => arg.startsWith("./"))])
      return 0
    },
    (file) => file !== "src/deleted.ts",
  )
  assert.equal(status, 0)
  assert.deepEqual(seen, [
    [
      "prettier",
      [
        "./src/new file.ts",
        "./src/new file.test.ts",
        "./scripts/pre-push.mjs",
        "./packages/github-webhooks/src/worker.ts",
        "./verification/desktop/scripts/smoke.mjs",
      ],
    ],
    [
      "eslint",
      [
        "./src/new file.ts",
        "./src/new file.test.ts",
        "./packages/github-webhooks/src/worker.ts",
        "./verification/desktop/scripts/smoke.mjs",
      ],
    ],
    ["vitest", ["./src/new file.ts", "./src/deleted.ts", "./src/new file.test.ts"]],
  ])
})

test("a nonzero formatter, lint or related-test command refuses the local check", () => {
  for (const [index, fail] of ["prettier", "eslint", "vitest"].entries()) {
    const seen = []
    assert.equal(
      checkFrontend(
        files,
        (tool) => {
          seen.push(tool)
          return tool === fail ? 3 : 0
        },
        () => true,
      ),
      3,
    )
    assert.deepEqual(seen, ["prettier", "eslint", "vitest"].slice(0, index + 1))
  }
})
