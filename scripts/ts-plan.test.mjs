import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

import { formatOutputs, planTs } from "./ts-plan.mjs"

test("--all and empty file lists fall back to full suite", () => {
  const expected = {
    mode: "all",
    relatedFiles: [],
    runWebhooks: true,
    runClient: true,
  }
  assert.deepEqual(planTs([], { all: true }), expected)
  assert.deepEqual(
    planTs(["src/desktop/model/check-reachable.ts"], { all: true }),
    expected,
  )
  assert.deepEqual(planTs([]), expected)
  assert.deepEqual(planTs(["", "  "]), expected)
})

test("global config, protocol, scripts, workflow, and unknown root files fall back to mode=all", () => {
  for (const file of [
    "package.json",
    "pnpm-lock.yaml",
    "vitest.config.ts",
    "vite.config.ts",
    "tsconfig.json",
    "eslint.config.js",
    "prettier.config.js",
    "nessa-ui-revision",
    "protocol/gateway.schema.json",
    "scripts/ts-plan.mjs",
    ".github/workflows/local-auth.yml",
    "src/test/match-media.ts",
    "packages/nessa-client/package.json",
    "packages/nessa-client/tsconfig.json",
    "catalog/agents.json",
    "unknown-root.toml",
  ]) {
    const plan = planTs([file])
    assert.equal(plan.mode, "all", file)
    assert.equal(plan.runWebhooks, true, file)
    assert.equal(plan.runClient, true, file)
  }
})

test("paths with whitespace or shell metacharacters fail closed to mode=all", () => {
  for (const file of ["src/file with spaces.ts", "src/foo;bar.ts", "src/$HOME.ts"]) {
    assert.equal(planTs([file]).mode, "all", file)
  }
})

test("src changes select mode=related with related files and no webhooks or client flag", () => {
  const plan = planTs(["./src/clock/clock.ts", "src/desktop/model/check-reachable.ts"])
  assert.deepEqual(plan, {
    mode: "related",
    relatedFiles: [
      "src/clock/clock.ts",
      "src/desktop/model/check-reachable.ts",
      "src/desktop/styles.test.ts",
    ],
    runWebhooks: false,
    runClient: false,
  })
})

test("desktop CSS and fixture changes include filesystem-reading tests", () => {
  const cssPlan = planTs(["src/desktop/styles.css"])
  assert.equal(cssPlan.mode, "related")
  assert.ok(cssPlan.relatedFiles.includes("src/desktop/styles.css"))
  assert.ok(cssPlan.relatedFiles.includes("src/desktop/styles.test.ts"))

  const fixturePlan = planTs([
    "crates/nessa-conversation/tests/fixtures/thread-report.json",
  ])
  assert.equal(fixturePlan.mode, "related")
  assert.deepEqual(fixturePlan.relatedFiles, [
    "src/desktop/workspace/model/thread-report.test.ts",
  ])
})

test("packages/nessa-client and packages/github-webhooks set their targeted flags", () => {
  const clientPlan = planTs(["packages/nessa-client/src/index.ts"])
  assert.deepEqual(clientPlan, {
    mode: "related",
    relatedFiles: ["packages/nessa-client/src/index.ts"],
    runWebhooks: false,
    runClient: true,
  })

  const webhooksPlan = planTs(["packages/github-webhooks/src/verify.ts"])
  assert.deepEqual(webhooksPlan, {
    mode: "related",
    relatedFiles: [],
    runWebhooks: true,
    runClient: false,
  })
})

test("inert Rust and doc changes produce empty related_files without running webhooks or client", () => {
  const plan = planTs([
    "crates/nessa-server/src/lib.rs",
    "docs/ARCHITECTURE.md",
    "README.md",
  ])
  assert.deepEqual(plan, {
    mode: "related",
    relatedFiles: [],
    runWebhooks: false,
    runClient: false,
  })
})

test("formatOutputs emits GITHUB_OUTPUT key=value lines", () => {
  const text = formatOutputs(planTs(["src/clock/clock.ts"]))
  assert.equal(
    text,
    [
      "mode=related",
      "related_files=src/clock/clock.ts",
      "run_webhooks=false",
      "run_client=false",
      "",
    ].join("\n"),
  )
})

test("CLI reads file list, supports --all, and appends to GITHUB_OUTPUT", () => {
  const dir = mkdtempSync(join(tmpdir(), "ts-plan-"))
  try {
    const listPath = join(dir, "changed.txt")
    const outputPath = join(dir, "github-output.txt")
    writeFileSync(listPath, "src/clock/clock.ts\npackages/github-webhooks/src/a.ts\n")
    writeFileSync(outputPath, "")

    const res = spawnSync(
      process.execPath,
      ["scripts/ts-plan.mjs", "--github-output", listPath],
      {
        cwd: new URL("..", import.meta.url),
        env: { ...process.env, GITHUB_OUTPUT: outputPath },
        encoding: "utf8",
      },
    )
    assert.equal(res.status, 0, res.stderr)
    assert.match(res.stdout, /^mode=related$/m)
    assert.match(res.stdout, /^related_files=src\/clock\/clock\.ts$/m)
    assert.match(res.stdout, /^run_webhooks=true$/m)
    assert.match(res.stdout, /^run_client=false$/m)
    assert.equal(readFileSync(outputPath, "utf8"), res.stdout)

    const allRes = spawnSync(process.execPath, ["scripts/ts-plan.mjs", "--all"], {
      cwd: new URL("..", import.meta.url),
      encoding: "utf8",
    })
    assert.equal(allRes.status, 0, allRes.stderr)
    assert.match(allRes.stdout, /^mode=all$/m)
    assert.match(allRes.stdout, /^run_webhooks=true$/m)
    assert.match(allRes.stdout, /^run_client=true$/m)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})
