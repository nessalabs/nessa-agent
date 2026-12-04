#!/usr/bin/env node
/**
 * What the pre-push hook runs: quick checks scoped to the paths a branch
 * changes, each a `pnpm` script.
 *
 * The hook is a pre-flight, not a second CI. Required CI runs every suite on
 * every pull request (`cargo test`, vitest, the build, the stress and chaos
 * checks), and the hook used to repeat most of it: any path the old table did
 * not own fell back to the whole `pnpm check`, which is a cold Rust build plus
 * every test, 25 to 50 minutes in a cloud sandbox. So the rule here is the
 * opposite one: nothing falls back to a suite. A path no row owns adds no
 * check, and CI is where it is tested.
 *
 * What stays is what fails in seconds and used to break `main` when skipped:
 * committed build output and conflict markers, prose comments added
 * to source, formatting and lint on the
 * files that changed, the vitest files that import them, TypeScript, the
 * protocol drift check, the architecture contract, the tests beside a changed
 * script, and `rustfmt` plus clippy on the crates that changed (not their
 * dependents, and no tests).
 *
 *   node scripts/push-plan.mjs              prints the plan for this branch
 *   node scripts/push-plan.mjs -- <paths>   prints the plan for those paths
 */
import { pathToFileURL } from "node:url"

import { changedPaths, gitBase, gitOutput } from "./check-changed.mjs"
import { filesystemTestsFor } from "./check-frontend-inputs.mjs"
import { inertPath } from "./documentation-only.mjs"
import { productOutputs, protocolOutputs } from "./product-protocol/outputs.mjs"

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
  startsWith("protocol/", "crates/nessa-protocol/", "scripts/product-protocol/"),
  oneOf(
    "scripts/check-protocol.mjs",
    "scripts/check-product-protocol.mjs",
    "scripts/generate-protocol-types.mjs",
    "scripts/generate-product-protocol.mjs",
    ...Object.values(protocolOutputs).map(({ path }) => path),
    ...Object.values(productOutputs),
  ),
)

/**
 * The plan's rows, in the order they run: cheapest and most often wrong first,
 * so a push that is going to be refused is refused early. Each row is a
 * `pnpm` script and the test that selects it. The changed-file scripts
 * (`push:files`, `frontend:changed`, `scripts:changed`, `rust:changed`) read
 * the branch's paths themselves, the same way this plan does.
 */
export const ROWS = [
  { command: "push:files", owns: () => true },
  {
    command: "comments:changed",
    owns: (path) => /\.(rs|css|ts|tsx|mjs|js)$/.test(path),
  },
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
  { command: "rust:changed", owns: startsWith("crates/", "src-tauri/") },
]

/**
 * @param {string[]} paths repository paths the branch changes
 * @returns {{ tier: "docs" | "quick", commands: string[], reason: string }}
 */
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
  const paths =
    argv[0] === "--" ? argv.slice(1) : changedPaths(gitOutput, gitBase(gitOutput))
  process.stdout.write(`${JSON.stringify(pushPlan(paths))}\n`)
}
