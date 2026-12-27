#!/usr/bin/env node
import { appendFileSync, readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

import { filesystemTestsFor } from "./check-frontend-inputs.mjs"

const SAFE_PATH = /^[A-Za-z0-9._/@+-]+$/
const GLOBAL_PATTERNS = [
  /^src\/test\//,
  /^packages\/nessa-client\/(package\.json|tsconfig(\.[^/]+)?\.json)$/,
]
const INERT_PREFIXES = [
  "crates/",
  "src-tauri/",
  "docs/",
  "design/",
  "deploy/",
  "verification/",
]
const INERT_ROOT_FILES = /^([^/]+\.md|LICENSE)$/
const CROSS_BOUNDARY_TESTS = {
  "deploy/aws/cdk/template/nessa.template.json": [
    "src/desktop/devices/adapters/hosted-return.test.ts",
  ],
  "crates/nessa-compute/src/infrastructure/modal/helper.mjs": [
    "packages/modal-client/src/helper.test.ts",
  ],
  "crates/nessa-compute/tests/fixtures/modal-calls.json": [
    "packages/modal-client/src/answer.test.ts",
  ],
  "crates/nessa-simulators-apple/src/helper.mjs": [
    "packages/simulator-helper/src/helper.test.ts",
  ],
  "crates/nessa-simulators-apple/tests/stand-in/serve-sim/dist/middleware.js": [
    "packages/simulator-helper/src/helper.test.ts",
  ],
  "crates/nessa-conversation/tests/fixtures/artifact-kinds.json": [
    "src/desktop/workspace/model/artifact-kinds.test.ts",
  ],
  "crates/nessa-conversation/tests/fixtures/named-file-nudge.json": [
    "src/conversation/model/named-file-nudge.test.ts",
  ],
  "crates/nessa-host-core/src/client/cause.rs": [
    "src/desktop/workspace/model/ssh-hosts.test.ts",
  ],
  "src-tauri/src/agent_credentials/infrastructure/fixtures/invalid-credential-audit-failed.json":
    ["src/host/window.test.ts", "src/onboarding/ui/agent-api-key-form.test.tsx"],
}

function allPlan() {
  return {
    mode: "all",
    relatedFiles: [],
    runWebhooks: true,
    runClient: true,
  }
}

function normalizePath(raw) {
  return raw.trim().replace(/^\.\//, "")
}

export function planTs(changedFiles, { all = false } = {}) {
  if (all) return allPlan()
  const paths = changedFiles.map(normalizePath).filter(Boolean)
  if (paths.length === 0) return allPlan()

  const related = new Set()
  let runWebhooks = false
  let runClient = false

  for (const file of paths) {
    if (!SAFE_PATH.test(file)) return allPlan()
    if (GLOBAL_PATTERNS.some((pattern) => pattern.test(file))) return allPlan()

    if (file.startsWith("src/")) {
      related.add(file)
      for (const testFile of filesystemTestsFor([file])) related.add(testFile)
      continue
    }

    if (file.startsWith("packages/nessa-client/")) {
      runClient = true
      related.add(file)
      continue
    }

    if (file.startsWith("packages/github-webhooks/")) {
      runWebhooks = true
      continue
    }

    if (file.startsWith("packages/modal-client/")) {
      related.add(file)
      continue
    }

    if (
      INERT_PREFIXES.some((prefix) => file.startsWith(prefix)) ||
      INERT_ROOT_FILES.test(file)
    ) {
      for (const testFile of filesystemTestsFor([file])) related.add(testFile)
      if (Object.hasOwn(CROSS_BOUNDARY_TESTS, file)) {
        for (const testFile of CROSS_BOUNDARY_TESTS[file]) related.add(testFile)
      }
      continue
    }

    return allPlan()
  }

  return {
    mode: "related",
    relatedFiles: [...related].sort(),
    runWebhooks,
    runClient,
  }
}

export function formatOutputs(plan) {
  return [
    `mode=${plan.mode}`,
    `related_files=${plan.relatedFiles.join(" ")}`,
    `run_webhooks=${plan.runWebhooks}`,
    `run_client=${plan.runClient}`,
    "",
  ].join("\n")
}

async function readStdin() {
  let text = ""
  process.stdin.setEncoding("utf8")
  for await (const chunk of process.stdin) text += chunk
  return text
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const args = process.argv.slice(2)
  let all = false
  let githubOutput = false
  let listFile = null

  for (const arg of args) {
    if (arg === "--all") all = true
    else if (arg === "--github-output") githubOutput = true
    else if (arg.startsWith("-")) {
      process.stderr.write(
        "usage: ts-plan.mjs [--all] [--github-output] [changed-files.txt]\n",
      )
      process.exit(2)
    } else if (listFile === null) listFile = arg
    else {
      process.stderr.write(
        "usage: ts-plan.mjs [--all] [--github-output] [changed-files.txt]\n",
      )
      process.exit(2)
    }
  }

  let files = []
  if (!all) {
    const raw = listFile ? readFileSync(listFile, "utf8") : await readStdin()
    files = raw.split("\n").filter((line) => line.trim() !== "")
  }

  const output = formatOutputs(planTs(files, { all }))
  process.stdout.write(output)
  if (githubOutput) {
    const target = process.env.GITHUB_OUTPUT
    if (!target) throw new Error("GITHUB_OUTPUT is not set")
    appendFileSync(target, output)
  }
}
