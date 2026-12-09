import assert from "node:assert/strict"
import { existsSync } from "node:fs"
import test from "node:test"

import { checkFrontend } from "./check-frontend-changed.mjs"

const files = [
  "src/new file.ts",
  "src/deleted.ts",
  "src/new file.test.ts",
  "scripts/pre-push.mjs",
  "packages/github-webhooks/src/worker.ts",
  "verification/desktop/scripts/run-all.mjs",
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
        "./verification/desktop/scripts/run-all.mjs",
      ],
    ],
    [
      "eslint",
      [
        "./src/new file.ts",
        "./src/new file.test.ts",
        "./packages/github-webhooks/src/worker.ts",
        "./verification/desktop/scripts/run-all.mjs",
      ],
    ],
    ["vitest", ["./src/desktop/styles.test.ts"]],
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

test("filesystem inputs select their test files explicitly, even when the inputs were deleted", () => {
  const checked = []
  const status = checkFrontend(
    [
      "src/desktop/styles.css",
      "src/desktop/workspace/ui/transcript/approval-card.css",
      "src/desktop/widgets/app/sandbox/proxy.html",
      "src/composition/browser.tsx",
      "crates/nessa-conversation/tests/fixtures/thread-report.json",
    ],
    (tool, [mode, ...args]) => {
      assert.equal(tool, "vitest")
      checked.push(mode)
      if (mode !== "run") return 0
      assert.deepEqual(args, [
        "--config",
        "vitest.config.ts",
        "./src/desktop/styles.test.ts",
        "./src/desktop/split-panes/ui/stylesheet.test.ts",
        "./src/desktop/ui/header-sliver.test.ts",
        "./src/desktop/workspace/ui/chrome/chrome.test.ts",
        "./src/desktop/workspace/ui/layouts/layouts.test.tsx",
        "./src/desktop/workspace/ui/layouts/list-measure-hold.test.tsx",
        "./src/desktop/workspace/ui/layouts/sidebar-row.test.ts",
        "./src/desktop/workspace/ui/transcript/approval-request.test.tsx",
        "./src/composition/browser-surface.test.ts",
        "./src/desktop/widgets/app/sandbox/serve.test.ts",
        "./src/desktop/workspace/model/thread-report.test.ts",
      ])
      for (const file of args.slice(2)) assert.equal(existsSync(file), true, file)
      return 0
    },
    () => false,
  )
  assert.equal(status, 0)
  assert.deepEqual(checked, ["run", "related"])
})

test("a source scan runs the desktop styles test without adding the CSS-only suites", () => {
  for (const file of [
    "src/desktop/view.tsx",
    "verification/desktop/scripts/example.mjs",
  ]) {
    const status = checkFrontend(
      [file],
      (tool, args) => {
        assert.equal(tool, "vitest")
        assert.deepEqual(args, [
          "run",
          "--config",
          "vitest.config.ts",
          "./src/desktop/styles.test.ts",
        ])
        return 4
      },
      () => false,
    )
    assert.equal(status, 4)
  }
})
