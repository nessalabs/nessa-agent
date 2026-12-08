#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { readFileSync, writeFileSync } from "node:fs"
import { extname } from "node:path"
import { fileURLToPath } from "node:url"
import { Linter } from "eslint"
import tseslint from "typescript-eslint"

import { noProseComments } from "./eslint/no-prose-comments.mjs"

export const cleanRust = [
  "crates/nessa-issues/",
  "crates/nessa-deployment/",
  "crates/nessa-agent-launch/",
  "crates/nessa-sandbox/",
  "crates/nessa-aws-setup/",
  "crates/nessa-sandbox-runner/",
  "crates/nessa-protocol/src/sandbox_runner.rs",
  "crates/nessa-protocol/tests/sandbox_runner.rs",
  "crates/nessa-postgres/",
  "crates/nessa-secrets/",
  "crates/nessa-aws/",
  "crates/nessa-kms-aws/",
  "crates/nessa-cognito-aws/",
  "crates/nessa-server/src/composition/aws.rs",
  "crates/nessa-server/src/composition/stores/secrets.rs",
  "crates/nessa-server/src/composition/leader.rs",
  "crates/nessa-ssh-forward/",
  "crates/nessa-gateway/src/host_client/",
  "crates/nessa-host-core/",
  "crates/nessa-gateway/src/remote_gateways/",
  "crates/nessa-gateway/tests/host_client/",
  "crates/nessa-conversation/src/application/service/host_notes.rs",
  "crates/nessa-conversation/src/mcp_servers/owner_ask.rs",
  "crates/nessa-gateway/src/product/issue_source.rs",
  "crates/nessa-gateway/src/product/issues.rs",
  "crates/nessa-gateway/src/product/subscription/issues.rs",
  "crates/nessa-gateway/tests/product/github.rs",
  "crates/nessa-gateway/tests/product/issue_source.rs",
  "crates/nessa-gateway/tests/product/issues.rs",
  "crates/nessa-gateway/tests/product/socket/subscriptions/issues.rs",
  "crates/nessa-server/src/composition/issue_notes.rs",
  "crates/nessa-server/src/composition/issue_tools.rs",
  "crates/nessa-server/src/composition/issues.rs",
  "crates/nessa-server/tests/composition/issue_notes.rs",
  "crates/nessa-server/tests/composition/issue_tools.rs",
]

export const cleanCss = ["src/desktop/issues/", "src/desktop/teams/"]

export const cleanScripts = [
  "verification/desktop/scripts/lib/replica-pair.mjs",
  "verification/desktop/scripts/stress-steps/leaderKill.mjs",
  "verification/desktop/scripts/stress-steps/leaderZombie.mjs",
  "verification/desktop/scripts/two-replica.mjs",
  "src/desktop/issues/",
  "src/desktop/teams/",
  "src/desktop/settings/model/settings-catalogue.ts",
  "src/desktop/settings/model/settings-catalogue.test.ts",
  "src/desktop/settings/ui/settings-view.test.tsx",
  "src/desktop/workspace/application/usecases/navigation.test.ts",
  "packages/nessa-client/src/application/issue-error.ts",
  "packages/nessa-client/src/presentation/issue-api.ts",
  "packages/nessa-client/src/presentation/issue-feed.test.ts",
  "packages/nessa-client/src/protocol/issue-validate.ts",
  "scripts/architecture/logical-gateway.mjs",
  "scripts/architecture/phase-table.mjs",
  "scripts/architecture/phase-table.test.mjs",
  "scripts/architecture/teams-gateway-rules.mjs",
  "scripts/architecture/teams-gateway-rules.test.mjs",
  "scripts/source-comments.mjs",
  "scripts/source-comments.test.mjs",
  "scripts/state-docs/probes/issues-core.mjs",
  "scripts/state-docs/probes/issues-desktop.mjs",
  "scripts/state-docs/probes/issues-github.mjs",
  "scripts/state-docs/probes/issues-source.mjs",
  "scripts/state-docs/probes/model-egress.mjs",
  "scripts/state-docs/probes/sandbox-turn.mjs",
  "scripts/architecture/vendor-placement.mjs",
  "scripts/architecture/vendor-placement.test.mjs",
  "scripts/state-docs/model-copies.test.mjs",
  "scripts/state-docs/probes/deployment-leader.mjs",
  "verification/desktop/scripts/issues-board.mjs",
  "verification/desktop/scripts/issues-github.mjs",
  "verification/desktop/scripts/teams.mjs",
  "scripts/architecture/fixtures/phase-table/built-step.mjs",
  "scripts/architecture/fixtures/phase-table/placeholder-step.mjs",
  "scripts/state-docs/adversary-actions.test.mjs",
  "scripts/state-docs/probes/cell-routing.mjs",
  "scripts/state-docs/probes/connector-refresh.mjs",
  "scripts/state-docs/probes/cost-limits.mjs",
  "scripts/state-docs/probes/hosted-restore.mjs",
  "scripts/state-docs/probes/sandbox-lifecycle.mjs",
  "scripts/state-docs/probes/sandbox-runner.mjs",
  "scripts/state-docs/probes/team-profile.mjs",
  "verification/desktop/scripts/enterprise-chaos.mjs",
  "verification/desktop/scripts/stress-steps/attachmentGcVsHold.mjs",
  "verification/desktop/scripts/stress-steps/connectorRefresh.mjs",
  "verification/desktop/scripts/stress-steps/costLimitHard.mjs",
  "verification/desktop/scripts/stress-steps/costLimitLateUsage.mjs",
  "verification/desktop/scripts/stress-steps/costLimitLowered.mjs",
  "verification/desktop/scripts/stress-steps/egressBudget.mjs",
  "verification/desktop/scripts/stress-steps/egressFailover.mjs",
  "verification/desktop/scripts/stress-steps/egressLedger.mjs",
  "verification/desktop/scripts/stress-steps/egressTokenRefused.mjs",
  "verification/desktop/scripts/stress-steps/hostedRestore.mjs",
  "verification/desktop/scripts/stress-steps/nativeRouting.mjs",
  "verification/desktop/scripts/stress-steps/orgRetire.mjs",
  "verification/desktop/scripts/stress-steps/orgRouting.mjs",
  "verification/desktop/scripts/stress-steps/ownerTransferVsCreate.mjs",
  "verification/desktop/scripts/stress-steps/payerFixed.mjs",
  "verification/desktop/scripts/stress-steps/publicOrigin.mjs",
  "verification/desktop/scripts/stress-steps/replicaDrain.mjs",
  "verification/desktop/scripts/stress-steps/rosterSignIn.mjs",
  "verification/desktop/scripts/stress-steps/routerStalePlacement.mjs",
  "verification/desktop/scripts/stress-steps/sandboxAdopt.mjs",
  "verification/desktop/scripts/stress-steps/sandboxCrash.mjs",
  "verification/desktop/scripts/stress-steps/sandboxEgress.mjs",
  "verification/desktop/scripts/stress-steps/sandboxLifecycle.mjs",
  "verification/desktop/scripts/stress-steps/sandboxLostWake.mjs",
  "verification/desktop/scripts/stress-steps/sandboxSleep.mjs",
  "verification/desktop/scripts/stress-steps/sandboxTurn.mjs",
  "verification/desktop/scripts/stress-steps/schemaRefusal.mjs",
  "verification/desktop/scripts/stress-steps/teamConnectorsOnly.mjs",
  "verification/desktop/scripts/stress-steps/teamProfile.mjs",
  "verification/desktop/scripts/stress-steps/teammatePlantsAgentConfig.mjs",
  "verification/desktop/scripts/stress-steps/twoOrgAgents.mjs",
  "verification/desktop/scripts/stress-steps/twoOrgIsolation.mjs",
  "verification/desktop/scripts/stress-steps/twoOrgTelemetry.mjs",
  "verification/desktop/scripts/stress-steps/usageReconcile.mjs",
  "verification/desktop/scripts/stress-steps/usageSummary.mjs",
  "scripts/mcp-test-server/scenarios/enterprise.mjs",
  "scripts/mcp-test-server/scenarios/enterprise/",
  "scripts/mcp-test-server/scripted-model.mjs",
  "scripts/mcp-test-server/scripted-model.test.mjs",
  "verification/desktop/scripts/chaos-actions/",
  "verification/desktop/scripts/lib/enterprise-chaos-plan.mjs",
  "verification/desktop/scripts/lib/enterprise-chaos-plan.test.mjs",
  "verification/desktop/scripts/lib/enterprise-org.mjs",
  "verification/desktop/scripts/lib/fake-model-provider.mjs",
  "verification/desktop/scripts/lib/fake-model-provider.test.mjs",
  "verification/desktop/scripts/lib/fake-oauth-rotating.mjs",
  "verification/desktop/scripts/lib/fake-slack.mjs",
  "verification/desktop/scripts/lib/stress-fixtures.mjs",
  "verification/desktop/scripts/lib/stress-fixtures.test.mjs",
  "verification/desktop/scripts/stress-fixtures/",
  "verification/desktop/scripts/stress-steps/enterpriseSmoke.mjs",
  "verification/eval/",
  "scripts/architecture/eval-old-places.mjs",
  "scripts/architecture/eval-old-places.test.mjs",
  "scripts/mcp-test-server/scenarios/stress/",
  "verification/desktop/scripts/lib/stress-shared/",
  "verification/desktop/scripts/lib/selectors/",
]

export const eslintFiles = cleanScripts.map((path) =>
  path.endsWith("/") ? `${path}**/*.{ts,tsx,mjs,js}` : path,
)

const keptRust = /^\/\/\s*SAFETY:/u

function rustComments(text) {
  const found = []
  let i = 0
  const n = text.length
  while (i < n) {
    const c = text[i]
    const next = text[i + 1]
    if (c === "/" && next === "/") {
      const end = text.indexOf("\n", i)
      const stop = end === -1 ? n : end
      if (!keptRust.test(text.slice(i, stop))) found.push([i, stop])
      i = stop
    } else if (c === "/" && next === "*") {
      let depth = 1
      let j = i + 2
      while (j < n && depth > 0) {
        if (text[j] === "/" && text[j + 1] === "*") {
          depth += 1
          j += 2
        } else if (text[j] === "*" && text[j + 1] === "/") {
          depth -= 1
          j += 2
        } else j += 1
      }
      found.push([i, j])
      i = j
    } else if (
      (c === "r" || (c === "b" && next === "r")) &&
      /^b?r#*"/u.test(text.slice(i, i + 260)) &&
      !/[A-Za-z0-9_]/u.test(text[i - 1] ?? "")
    ) {
      const head = /^b?r(#*)"/u.exec(text.slice(i))
      const close = `"${head[1]}`
      const end = text.indexOf(close, i + head[0].length)
      i = end === -1 ? n : end + close.length
    } else if (c === '"') {
      let j = i + 1
      while (j < n && text[j] !== '"') j += text[j] === "\\" ? 2 : 1
      i = j + 1
    } else if (c === "'") {
      if (next === "\\") {
        const end = text.indexOf("'", i + 3)
        i = end === -1 ? n : end + 1
      } else if (
        text[i + 2] === "'" ||
        (next && next.codePointAt(0) > 0xffff && text[i + 3] === "'")
      ) {
        i = text.indexOf("'", i + 2) + 1
      } else i += 1
    } else i += 1
  }
  return found
}

function cssComments(text) {
  const found = []
  let i = 0
  const n = text.length
  while (i < n) {
    const c = text[i]
    if (c === "/" && text[i + 1] === "*") {
      const end = text.indexOf("*/", i + 2)
      const stop = end === -1 ? n : end + 2
      found.push([i, stop])
      i = stop
    } else if (c === '"' || c === "'") {
      let j = i + 1
      while (j < n && text[j] !== c) j += text[j] === "\\" ? 2 : 1
      i = j + 1
    } else i += 1
  }
  return found
}

function scriptComments(text, path) {
  const linter = new Linter({ configType: "flat" })
  const messages = linter.verify(
    text,
    [
      {
        files: ["**/*.ts", "**/*.tsx", "**/*.mjs", "**/*.js"],
        linterOptions: { noInlineConfig: true, reportUnusedDisableDirectives: "off" },
        languageOptions: {
          parser: tseslint.parser,
          ecmaVersion: "latest",
          sourceType: "module",
          parserOptions: { ecmaFeatures: { jsx: true } },
        },
        plugins: { nessa: { rules: { "no-prose-comments": noProseComments } } },
        rules: { "nessa/no-prose-comments": "error" },
      },
    ],
    { filename: path },
  )
  const fatal = messages.find((message) => message.fatal)
  if (fatal) throw new Error(`${path}: ${fatal.message}`)
  const prose = messages.filter((message) => message.ruleId === "nessa/no-prose-comments")
  const starts = [0]
  for (let i = 0; i < text.length; i += 1) if (text[i] === "\n") starts.push(i + 1)
  const offset = (line, column) => starts[line - 1] + column - 1
  const containers = emptyJsxContainers(text, path)
  return prose.map((message) =>
    widenToContainer(containers, [
      offset(message.line, message.column),
      offset(message.endLine, message.endColumn),
    ]),
  )
}

function emptyJsxContainers(text, path) {
  if (!path.endsWith(".tsx") && !path.endsWith(".jsx")) return []
  const { ast } = tseslint.parser.parseForESLint(text, {
    ecmaFeatures: { jsx: true },
    range: true,
  })
  const found = []
  const walk = (node) => {
    if (!node || typeof node.type !== "string") return
    if (
      node.type === "JSXExpressionContainer" &&
      node.expression.type === "JSXEmptyExpression"
    )
      found.push(node.range)
    for (const [key, value] of Object.entries(node)) {
      if (key === "parent") continue
      if (Array.isArray(value)) value.forEach(walk)
      else if (value && typeof value === "object") walk(value)
    }
  }
  walk(ast)
  return found
}

function widenToContainer(containers, [start, end]) {
  const container = containers.find(([from, to]) => from < start && end < to)
  return container ?? [start, end]
}

export function commentRanges(text, path) {
  const kind = extname(path)
  if (kind === ".rs") return rustComments(text)
  if (kind === ".css") return cssComments(text)
  if ([".ts", ".tsx", ".mjs", ".js"].includes(kind)) return scriptComments(text, path)
  throw new Error(`no comment lexer for ${path}`)
}

function lineOf(text, offset) {
  let line = 1
  for (let i = 0; i < offset; i += 1) if (text[i] === "\n") line += 1
  return line
}

export function strip(text, ranges, keepLine = () => true) {
  let out = text
  for (const [start, end] of [...ranges].sort((a, b) => b[0] - a[0])) {
    if (!keepLine(lineOf(text, start))) continue
    const lineStart = out.lastIndexOf("\n", start - 1) + 1
    const lineEnd = out.indexOf("\n", end)
    const stop = lineEnd === -1 ? out.length : lineEnd
    const before = out.slice(lineStart, start)
    const after = out.slice(end, stop)
    if (before.trim() === "" && after.trim() === "") {
      out = out.slice(0, lineStart) + out.slice(lineEnd === -1 ? stop : stop + 1)
    } else {
      out = out.slice(0, start).replace(/[ \t]+$/u, "") + out.slice(end)
    }
  }
  return out
}

function tracked(prefixes, kind) {
  return execFileSync("git", ["ls-files", "--", ...prefixes], { encoding: "utf8" })
    .split("\n")
    .filter((path) => path.endsWith(kind))
}

export function cleanFiles() {
  return [
    ...tracked(cleanRust, ".rs"),
    ...tracked(cleanCss, ".css"),
    ...[".ts", ".tsx", ".mjs", ".js"].flatMap((kind) => tracked(cleanScripts, kind)),
  ]
}

function addedLines(base, path) {
  const fork = execFileSync("git", ["merge-base", base, "HEAD"], {
    encoding: "utf8",
  }).trim()
  const diff = execFileSync("git", ["diff", "-U0", fork, "--", path], {
    encoding: "utf8",
  })
  const lines = new Set()
  for (const match of diff.matchAll(/^@@ -\S+ \+(\d+)(?:,(\d+))? @@/gmu)) {
    const start = Number(match[1])
    const count = match[2] === undefined ? 1 : Number(match[2])
    for (let line = start; line < start + count; line += 1) lines.add(line)
  }
  return lines
}

export function isDoc(text, [start]) {
  return /^(?:\/\/\/|\/\/!|\/\*\*)/u.test(text.slice(start, start + 3))
}

export function addedProse(text, path, added) {
  return commentRanges(text, path)
    .filter((range) => !isDoc(text, range))
    .map(([start]) => lineOf(text, start))
    .filter((line) => added.has(line))
}

function changedSources(base) {
  const fork = execFileSync("git", ["merge-base", base, "HEAD"], {
    encoding: "utf8",
  }).trim()
  return execFileSync("git", ["diff", "--name-only", "--diff-filter=AM", fork], {
    encoding: "utf8",
  })
    .split("\n")
    .filter((path) =>
      [".rs", ".css", ".ts", ".tsx", ".mjs", ".js"].includes(extname(path)),
    )
    .filter((path) => !path.includes("/generated/"))
}

function main(argv) {
  const [command, ...rest] = argv
  if (command === "check") {
    const failures = []
    const baseAt = rest.indexOf("--base")
    if (baseAt !== -1) {
      const base = rest[baseAt + 1]
      for (const path of changedSources(base)) {
        const text = readFileSync(path, "utf8")
        for (const line of addedProse(text, path, addedLines(base, path)))
          failures.push(`${path}:${line}`)
      }
    }
    for (const path of cleanFiles()) {
      const text = readFileSync(path, "utf8")
      for (const [start] of commentRanges(text, path))
        failures.push(`${path}:${lineOf(text, start)}`)
    }
    if (failures.length) {
      console.error(
        `Remove these source comments (CODING_STANDARDS.md, Source comments):\n${failures.join("\n")}`,
      )
      process.exitCode = 1
    }
    return
  }
  if (command === "fix") {
    const baseAt = rest.indexOf("--base")
    const base = baseAt === -1 ? null : rest[baseAt + 1]
    const paths =
      baseAt === -1
        ? rest
        : rest.filter((_, index) => index !== baseAt && index !== baseAt + 1)
    for (const path of paths.length ? paths : cleanFiles()) {
      const text = readFileSync(path, "utf8")
      const keep = base ? addedLines(base, path) : null
      const ranges = commentRanges(text, path)
      const next = strip(
        text,
        keep ? ranges.filter((range) => !isDoc(text, range)) : ranges,
        keep ? (line) => keep.has(line) : undefined,
      )
      if (next !== text) writeFileSync(path, next)
    }
    return
  }
  console.error(
    "usage: source-comments.mjs check [--base <ref>] | fix [--base <ref>] [paths...]",
  )
  process.exitCode = 2
}

if (process.argv[1] === fileURLToPath(import.meta.url)) main(process.argv.slice(2))
