#!/usr/bin/env node
import { pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./diff-plan-support.mjs"
import { filesystemTestsFor } from "./check-frontend-inputs.mjs"
import { inertPath } from "./documentation-only.mjs"
import {
  clientAreaOutputs,
  productOutputs,
  protocolOutputs,
  surfaceCatalogOutputs,
} from "./product-protocol/outputs.mjs"

const startsWith =
  (...prefixes) =>
  (path) =>
    prefixes.some((p) => path.startsWith(p))
const oneOf =
  (...names) =>
  (path) =>
    names.includes(path)
const either =
  (...tests) =>
  (path) =>
    tests.some((test) => test(path))

const FORMAT_CONFIG = oneOf("prettier.config.js", ".prettierignore")
const LINT_CONFIG = either(oneOf("eslint.config.js"), startsWith("scripts/eslint/"))
const TYPESCRIPT_CONFIG = oneOf(
  "tsconfig.json",
  "vite.config.ts",
  "vitest.config.ts",
  "nessa-ui-revision",
  "package.json",
  "pnpm-lock.yaml",
)
const PROTOCOL = either(
  startsWith(
    "protocol/",
    "crates/nessa-protocol/",
    "crates/nessa-contract-",
    "crates/nessa-product-values/",
    "scripts/product-protocol/",
  ),
  oneOf(
    "scripts/check-protocol.mjs",
    "scripts/check-product-protocol.mjs",
    "scripts/generate-protocol-types.mjs",
    "scripts/generate-product-protocol.mjs",
    ...Object.values(protocolOutputs).map(({ path }) => path),
    ...Object.values(productOutputs),
    ...surfaceCatalogOutputs,
    ...clientAreaOutputs,
  ),
)

export const ROWS = [
  { command: "push:files", owns: () => true },
  { command: "format:check", owns: FORMAT_CONFIG },
  { command: "lint", owns: LINT_CONFIG },
  {
    command: "frontend:changed",
    owns: either(
      startsWith("src/", "packages/", "verification/", "scripts/"),
      oneOf("package.json", "eslint.config.js", "prettier.config.js"),
      (path) => filesystemTestsFor([path]).length > 0,
    ),
  },
  {
    command: "scripts:changed",
    owns: (path) =>
      /\.(mjs|js|cjs)$/.test(path) &&
      (path.startsWith("scripts/") || path.startsWith("verification/")),
  },
  {
    command: "architecture:check",
    owns: either(
      startsWith("src/", "src-tauri/", "crates/", "packages/", "scripts/architecture/"),
      oneOf("scripts/check-architecture.mjs", "Cargo.toml", "tsconfig.json"),
    ),
  },
  { command: "protocol:check", owns: PROTOCOL },
  {
    command: "client:typecheck",
    owns: either(startsWith("packages/nessa-client/"), TYPESCRIPT_CONFIG),
  },
  {
    command: "typecheck",
    owns: either(
      (path) =>
        /\.(tsx?|mts|cts)$/.test(path) &&
        (path.startsWith("src/") ||
          path.startsWith("verification/") ||
          path.startsWith("packages/nessa-client/")),
      (path) => PROTOCOL(path) && /\.(tsx?|json)$/.test(path),
      TYPESCRIPT_CONFIG,
    ),
  },
  {
    command: "eval:typecheck",
    owns: either(
      (path) =>
        /\.(tsx?|m[jt]s)$/.test(path) &&
        (path.startsWith("verification/") || path.startsWith("packages/nessa-client/")),
      TYPESCRIPT_CONFIG,
    ),
  },
  { command: "rust:changed", owns: startsWith("crates/", "src-tauri/") },
]

export function pushPlan(paths) {
  const changed = paths.filter((path) => path.length > 0)
  const substantive = changed.filter((path) => !inertPath(path))
  const commands = ROWS.filter(({ command, owns }) =>
    command === "push:files" ? changed.length > 0 : substantive.some(owns),
  ).map(({ command }) => command)
  if (substantive.length === 0) {
    return {
      tier: "docs",
      commands,
      reason: "every path is Markdown; CI owns the rest",
    }
  }
  return {
    tier: "quick",
    commands,
    reason: "quick checks for the changed paths; CI runs every suite",
  }
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const argv = process.argv.slice(2)
  const base = argv[0] === "--" ? null : gitBase(gitOutput)
  if (argv[0] !== "--" && base === null) {
    process.stderr.write(
      "pre-push: no merge base with main or a build branch, so the changed paths are unknown. " +
        "Fetch main (`git fetch origin main`) and push again.\n",
    )
    process.exit(1)
  }
  const paths = argv[0] === "--" ? argv.slice(1) : changedPaths(gitOutput, base)
  process.stdout.write(`${JSON.stringify(pushPlan(paths))}\n`)
}
