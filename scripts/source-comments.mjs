#!/usr/bin/env node
import { execFileSync } from "node:child_process"
import { existsSync, readFileSync, writeFileSync } from "node:fs"
import { extname } from "node:path"
import { fileURLToPath } from "node:url"
import { Linter } from "eslint"
import tseslint from "typescript-eslint"

import { rustCommentRanges } from "./architecture/without-comments.mjs"
import { noProseComments } from "./eslint/no-prose-comments.mjs"
import { SDK_CRATES } from "./sdk-crates.mjs"

export const cleanRust = [
  "crates/nessa-acp/",
  "crates/nessa-device-pairing/",
  "crates/nessa-peer-gateways/",
  "crates/nessa-protocol/",
  "crates/nessa-backup/",
  "crates/nessa-auth/",
  "crates/nessa-gateway-desk/",
  "crates/nessa-mcp-servers/",
  "crates/nessa-local-storage/",
  "crates/nessa-auth-adapters/",
  "crates/nessa-app-package/",
  "crates/nessa-webhooks/",
  "crates/nessa-relay/",
  "crates/nessa-mcp-client/",
  "crates/nessa-images/",
  "crates/nessa-mcp-authorization/",
  "crates/nessa-github-access/",
  "crates/nessa-installed-apps/",
  "crates/nessa-data/",
  "crates/nessa-mcp/",
  "crates/nessa-changes/",
  "crates/nessa-desktop-notices/",
  "crates/nessa-webhook-delivery/",
  "crates/nessa-vault/",
  "crates/nessa-github/",
  "crates/nessa-workspace-windows/",
  "crates/nessa-browser-sessions/",
  "crates/nessa-device-client/",
  "crates/nessa-browser-session-store/",
  "crates/nessa-agent-credentials/",
  "crates/nessa-mcp-auth-core/",
  "crates/nessa-github-https/",
  "crates/nessa-changes-git/",
  "crates/nessa-product-codecs/",
  "crates/nessa-telemetry/",
  "crates/nessa-processes/",
  "crates/nessa-gateway-cloud/",
  "crates/nessa-keychain/",
  "crates/nessa-sdk/",
  "crates/nessa-deployment-core/",
  "crates/nessa-timer/",
  "crates/nessa-mcp-protocol/",
  "crates/nessa-types/",
  "crates/nessa-cloud-contract/",
  "crates/nessa-conversation/",
  "crates/nessa-conversation-stores/",
  "crates/nessa-conversation-local/",
  "crates/nessa-agent-core/",
  "crates/nessa-agent-domain/",
  "crates/nessa-agent-engine/",
  "crates/nessa-agent-ports/",
  "crates/nessa-agent-tools/",
  "crates/nessa-attachments/",
  "crates/nessa-client-core/",
  "crates/nessa-conversation-core/",
  "crates/nessa-projection/",
  "crates/nessa-projection-core/",
  "crates/nessa-session-records/",
  "crates/nessa-session-store/",
  "crates/nessa-session-view/",
  "crates/nessa-issues/",
  "crates/nessa-cloud-client/",
  "crates/nessa-cloud-client-core/",
  "crates/nessa-copies-core/",
  "crates/nessa-copies/",
  "crates/nessa-handover-core/",
  "crates/nessa-builders/",
  "crates/nessa-builders-core/",
  "crates/nessa-docs/",
  "crates/nessa-docs-core/",
  "crates/nessa-shared-docs/",
  "crates/nessa-shared-docs-core/",
  "crates/nessa-github-provider/",
  "crates/nessa-server/src/composition/github_issue_provider.rs",
  "crates/nessa-server/src/composition/host_registry.rs",
  "crates/nessa-catalog/",
  "crates/nessa-compute/",
  "crates/nessa-simulators/",
  "crates/nessa-simulators-apple/",
  "crates/nessa-workflows/",
  "crates/nessa-workflows-core/",
  "crates/nessa-workflows-keel/",
  "crates/nessa-lambda-client/",
  "crates/nessa-deployment/",
  "crates/nessa-agent-launch/",
  "crates/nessa-sandbox/",
  "crates/nessa-aws-setup/",
  "crates/nessa-sandbox-runner/",
  "crates/nessa-postgres/",
  "crates/nessa-secrets/",
  "crates/nessa-aws/",
  "crates/nessa-kms-aws/",
  "crates/nessa-cognito-aws/",
  "crates/nessa-server/src/composition/aws.rs",
  "crates/nessa-server/src/composition/stores/secrets.rs",
  "crates/nessa-server/src/composition/leader.rs",
  "crates/nessa-ssh-forward/",
  "crates/nessa-https-archives/",
  "crates/nessa-gateway-host/src/cli/entrypoint/host.rs",
  "crates/nessa-gateway-follows/",
  "crates/nessa-gateway-frame-core/",
  "crates/nessa-gateway-frame/",
  "crates/nessa-gateway-machines/src/lib.rs",
  "crates/nessa-gateway-people/",
  "crates/nessa-gateway-live/",
  "crates/nessa-gateway-simulators/",
  "crates/nessa-gateway-sessions/",
  "crates/nessa-gateway-work/",
  "crates/nessa-host-core/",
  "crates/nessa-host-release/",
  "crates/nessa-login-shell/",
  "crates/nessa-gateway-machines/src/remote_gateways/",
  "crates/nessa-gateway/src/product/issue_access.rs",
  "crates/nessa-gateway/tests/product/issue_access.rs",
  "crates/nessa-gateway/tests/product/socket/subscriptions/issues.rs",
  "crates/nessa-server/src/composition/issue_notes.rs",
  "crates/nessa-server/src/composition/issue_tools.rs",
  "crates/nessa-server/src/composition/issues.rs",
  "crates/nessa-server/tests/composition/issue_notes.rs",
  "crates/nessa-server/tests/composition/issue_tools.rs",
]

export const cleanCss = [
  "src/desktop/issues/",
  "src/desktop/teams/",
  "src/desktop/toasts/",
]

export const cleanScripts = [
  "packages/modal-client/",
  "packages/simulator-helper/",
  "src/desktop/issues/",
  "src/desktop/toasts/",
  "src/desktop/teams/",
  "src/desktop/settings/model/pages/",
  "src/desktop/settings/model/settings-catalogue.ts",
  "src/desktop/settings/model/settings-catalogue.test.ts",
  "src/desktop/settings/model/settings-shape.ts",
  "src/desktop/settings/ui/about-tab.tsx",
  "src/desktop/settings/ui/accounts-tab.tsx",
  "src/desktop/settings/ui/advanced-tab.tsx",
  "src/desktop/settings/ui/appearance-tab.tsx",
  "src/desktop/settings/ui/chat-tab.tsx",
  "src/desktop/settings/ui/privacy-tab.tsx",
  "src/desktop/settings/ui/security-tab.tsx",
  "src/desktop/settings/ui/settings-section.tsx",
  "src/desktop/settings/ui/settings-tabs.tsx",
  "src/desktop/settings/ui/settings-view.test.tsx",
  "src/desktop/settings/ui/setup-tab.tsx",
  "src/desktop/settings/ui/workspace-tab.tsx",
  "src/desktop/workspace/application/usecases/navigation.test.ts",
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
  "verification/eval/",
  "scripts/architecture/eval-old-places.mjs",
  "scripts/architecture/eval-old-places.test.mjs",
]

export const eslintFiles = cleanScripts.map((path) =>
  path.endsWith("/") ? `${path}**/*.{ts,tsx,mjs,js}` : path,
)

const keptRust = /^\/\/\s*SAFETY:/u

function rustComments(text) {
  return rustCommentRanges(text).filter(
    ([start, end]) => !keptRust.test(text.slice(start, end)),
  )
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

const shellDirective = /^(?:#!|#\s*shellcheck\b)/u

function quotedEnd(text, i, quote) {
  let j = i + 1
  const n = text.length
  while (j < n && text[j] !== quote) j += text[j] === "\\" && quote !== "'" ? 2 : 1
  return j + 1
}

function heredocEnd(text, i, loose) {
  const match = /^<<(-?)\s*(['"]?)([A-Za-z_][A-Za-z0-9_]*)\2/u.exec(text.slice(i))
  if (!match) return null
  const marker = match[3]
  const trimClose = loose || match[1] === "-"
  let j = text.indexOf("\n", i)
  if (j === -1) return text.length
  j += 1
  while (j < text.length) {
    const end = text.indexOf("\n", j)
    const stop = end === -1 ? text.length : end
    const line = text.slice(j, stop)
    if ((trimClose ? line.trim() : line) === marker) return end === -1 ? stop : end + 1
    if (end === -1) return text.length
    j = end + 1
  }
  return text.length
}

function lineComment(text, i, found, keep = () => false) {
  const end = text.indexOf("\n", i)
  const stop = end === -1 ? text.length : end
  if (!keep(text.slice(i, stop).trimStart())) found.push([i, stop])
  return end === -1 ? text.length : end + 1
}

function hclComments(text) {
  const found = []
  let i = 0
  const n = text.length
  while (i < n) {
    const c = text[i]
    const next = text[i + 1]
    if (c === '"') i = quotedEnd(text, i, '"')
    else if (c === "<" && next === "<") i = heredocEnd(text, i, true) ?? i + 1
    else if (c === "/" && next === "/") i = lineComment(text, i, found)
    else if (c === "#")
      i = lineComment(text, i, found, (line) => shellDirective.test(line))
    else if (c === "/" && next === "*") {
      const end = text.indexOf("*/", i + 2)
      const stop = end === -1 ? n : end + 2
      found.push([i, stop])
      i = stop
    } else i += 1
  }
  return found
}

function shellHeredocEnd(text, i) {
  if (text[i] !== "<" || text[i + 1] !== "<") return null
  let j = i + 2
  let dashed = false
  if (text[j] === "-") {
    dashed = true
    j += 1
  }
  while (text[j] === " " || text[j] === "\t") j += 1
  if (j >= text.length || text[j] === "\n") return null
  let marker = ""
  let quoted = false
  while (j < text.length) {
    const c = text[j]
    if (c === "'") {
      quoted = true
      j += 1
      while (j < text.length && text[j] !== "'") {
        marker += text[j]
        j += 1
      }
      j += 1
      continue
    }
    if (c === '"') {
      quoted = true
      j += 1
      while (j < text.length && text[j] !== '"') {
        if (text[j] === "\\" && j + 1 < text.length) {
          marker += text[j + 1]
          j += 2
        } else {
          marker += text[j]
          j += 1
        }
      }
      j += 1
      continue
    }
    if (c === "\\" && j + 1 < text.length && text[j + 1] !== "\n") {
      quoted = true
      marker += text[j + 1]
      j += 2
      continue
    }
    if (/[\s;&|()<>`]/u.test(c)) break
    marker += c
    j += 1
  }
  if (marker === "" || (!quoted && !/[A-Za-z_]/u.test(marker))) return null
  let line = text.indexOf("\n", i)
  if (line === -1) return text.length
  line += 1
  while (line < text.length) {
    const end = text.indexOf("\n", line)
    const stop = end === -1 ? text.length : end
    const content = text.slice(line, stop)
    if ((dashed ? content.trim() : content) === marker) return end === -1 ? stop : end + 1
    if (end === -1) return text.length
    line = end + 1
  }
  return text.length
}

function shellComments(text) {
  const found = []
  let i = 0
  const n = text.length
  while (i < n) {
    const c = text[i]
    const next = text[i + 1]
    if (c === "'" || c === '"') i = quotedEnd(text, i, c)
    else if (c === "<" && next === "<" && text[i + 2] === "<") i += 3
    else if (c === "<" && next === "<") i = shellHeredocEnd(text, i) ?? i + 2
    else if (c === "#" && (i === 0 || /[\s;|&()<>`]/u.test(text[i - 1])))
      i = lineComment(text, i, found, (line) => shellDirective.test(line))
    else i += 1
  }
  return found
}

function cedarComments(text) {
  const found = []
  let i = 0
  const n = text.length
  while (i < n) {
    const c = text[i]
    if (c === '"') i = quotedEnd(text, i, '"')
    else if (c === "/" && text[i + 1] === "/") i = lineComment(text, i, found)
    else i += 1
  }
  return found
}

export function commentRanges(text, path) {
  const kind = extname(path)
  if (kind === ".rs") return rustComments(text)
  if (kind === ".css") return cssComments(text)
  if ([".ts", ".tsx", ".mjs", ".js"].includes(kind)) return scriptComments(text, path)
  if (kind === ".sh") return shellComments(text)
  if (kind === ".hcl") return hclComments(text)
  if (kind === ".cedar") return cedarComments(text)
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
    .filter((path) => path.endsWith(kind) && existsSync(path))
}

export const isGenerated = (path) =>
  /\/generated\/|(?:^|\/)[^/]*generated[^/]*$/u.test(path)

export function cleanFiles() {
  return [
    ...tracked(cleanRust, ".rs"),
    ...tracked(cleanCss, ".css"),
    ...[".ts", ".tsx", ".mjs", ".js"].flatMap((kind) => tracked(cleanScripts, kind)),
  ].filter((path) => !isGenerated(path))
}

function addedLines(base, path) {
  const fork = execFileSync("git", ["merge-base", base, "HEAD"], {
    encoding: "utf8",
  }).trim()
  const diff = execFileSync("git", ["diff", "--histogram", "-U0", fork, "--", path], {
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

const crateOf = (path) => /^crates\/[^/]+\//u.exec(path)?.[0] ?? null

export function commentBlocks(text, path) {
  const lines = text.split("\n")
  const commented = new Set()
  for (const [start, end] of commentRanges(text, path)) {
    const last = end > start ? end - 1 : start
    for (let line = lineOf(text, start); line <= lineOf(text, last); line += 1)
      commented.add(line)
  }
  const blocks = []
  let block = null
  for (const line of commented) {
    if (block?.at(-1) === line - 1) block.push(line)
    else blocks.push((block = [line]))
  }
  return blocks.map((at) => {
    const about = (lines[at.at(-1)] ?? "")
      .trim()
      .replace(/^pub(?:\([^)]*\))? |\b(?:super|self|crate)::/gu, "")
    const item =
      /^(?:async |const |unsafe )*(?:fn|struct|enum|trait|type|const|static|mod) \w+|^\w+:(?!:)/u
    return {
      lines: at,
      key: [
        ...at.map((line) => lines[line - 1].trim()),
        item.exec(about)?.[0] ?? about.slice(0, 16),
      ].join("\n"),
    }
  })
}

function blocksOfCrate(base, crate) {
  const git = (...args) =>
    execFileSync("git", args, { encoding: "utf8", maxBuffer: 1 << 28 })
  const fork = git("merge-base", base, "HEAD").trim()
  const changed = (filter) =>
    git("diff", "--name-only", "--no-renames", filter, fork, "--", `${crate}*.rs`)
      .split("\n")
      .filter(Boolean)
  const count = (texts) => {
    const counts = new Map()
    for (const [path, text] of texts)
      for (const { key } of commentBlocks(text, path))
        counts.set(key, (counts.get(key) ?? 0) + 1)
    return counts
  }
  return {
    before: count(
      changed("--diff-filter=MD").map((path) => [path, git("show", `${fork}:${path}`)]),
    ),
    after: count(
      changed("--diff-filter=AM").map((path) => [path, readFileSync(path, "utf8")]),
    ),
  }
}

export function withoutMoved(text, path, lines, { before, after }) {
  const moved = new Set(
    commentBlocks(text, path)
      .filter(({ key }) => (after.get(key) ?? 0) <= (before.get(key) ?? 0))
      .flatMap((block) => block.lines),
  )
  return lines.filter((line) => !moved.has(line))
}

export function isDoc(text, [start, end]) {
  const comment = text.slice(start, end)
  if (comment.startsWith("///")) return comment[3] !== "/"
  if (comment.startsWith("//!")) return true
  if (comment.startsWith("/**"))
    return comment.length > 4 && comment[3] !== "*" && comment[3] !== "/"
  if (comment.startsWith("/*!")) return true
  return false
}

const readCache = new Map()

function readCached(path) {
  if (readCache.has(path)) return readCache.get(path)
  let text = ""
  try {
    text = readFileSync(path, "utf8")
  } catch {
    text = ""
  }
  readCache.set(path, text)
  return text
}

function skipRustCommentOrLiteral(text, i) {
  const n = text.length
  const c = text[i]
  const next = text[i + 1]
  if (c === "/" && next === "/") {
    const end = text.indexOf("\n", i)
    return end === -1 ? n : end
  }
  if (c === "/" && next === "*") {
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
    return j
  }
  if (
    (c === "r" || (c === "b" && next === "r")) &&
    /^b?r#*"/u.test(text.slice(i, i + 260)) &&
    !/[A-Za-z0-9_]/u.test(text[i - 1] ?? "")
  ) {
    const head = /^b?r(#*)"/u.exec(text.slice(i))
    const close = `"${head[1]}`
    const end = text.indexOf(close, i + head[0].length)
    return end === -1 ? n : end + close.length
  }
  if (c === '"') {
    let j = i + 1
    while (j < n && text[j] !== '"') j += text[j] === "\\" ? 2 : 1
    return j + 1
  }
  if (c === "'") {
    if (next === "\\") {
      const end = text.indexOf("'", i + 3)
      return end === -1 ? n : end + 1
    }
    if (
      text[i + 2] === "'" ||
      (next && next.codePointAt(0) > 0xffff && text[i + 3] === "'")
    ) {
      const end = text.indexOf("'", i + 2)
      return end === -1 ? n : end + 1
    }
  }
  return i
}

function readBracket(text, i) {
  const start = i
  let depth = 1
  const n = text.length
  while (i < n && depth > 0) {
    const skipped = skipRustCommentOrLiteral(text, i)
    if (skipped !== i) {
      i = skipped
      continue
    }
    if (text[i] === "[") depth += 1
    else if (text[i] === "]") {
      depth -= 1
      if (depth === 0) return { body: text.slice(start, i), end: i + 1 }
    }
    i += 1
  }
  return null
}

function attributeDeniesMissingDocs(body) {
  let i = 0
  const n = body.length
  const ident = () => {
    while (i < n && /[\s,]/u.test(body[i])) i += 1
    const start = i
    while (i < n && /[A-Za-z0-9_]/u.test(body[i])) i += 1
    return body.slice(start, i)
  }
  if (ident() !== "deny") return false
  while (i < n && /\s/u.test(body[i])) i += 1
  if (body[i] !== "(") return false
  i += 1
  while (i < n) {
    while (i < n && /[\s,]/u.test(body[i])) i += 1
    if (body[i] === ")") return false
    const skipped = skipRustCommentOrLiteral(body, i)
    if (skipped !== i) {
      i = skipped
      continue
    }
    let item = ident()
    while (body[i] === ":" && body[i + 1] === ":") {
      i += 2
      item = `${item}::${ident()}`
    }
    if (item === "missing_docs") return true
    while (i < n && body[i] !== "," && body[i] !== ")") {
      const skipped = skipRustCommentOrLiteral(body, i)
      i = skipped !== i ? skipped : i + 1
    }
  }
  return false
}

const identChar = (c) => c !== undefined && /[A-Za-z0-9_]/u.test(c)

function outerMissingDocs(text) {
  const modules = new Set()
  const docs = new Set()
  let i = 0
  let depth = 0
  let pending = false
  let bodyDenied = false
  let pendingMod = ""
  let group = []
  const n = text.length
  const finishItem = (hasBody) => {
    if (pending) {
      for (const at of group) docs.add(at)
      if (!hasBody && pendingMod) modules.add(pendingMod)
    }
    group = []
    pending = false
    pendingMod = ""
  }
  while (i < n) {
    const skipped = skipRustCommentOrLiteral(text, i)
    if (skipped !== i) {
      if (isDoc(text, [i, skipped])) {
        if (depth === 0) group.push(i)
        else if (bodyDenied) docs.add(i)
      }
      i = skipped
      continue
    }
    if (depth === 0 && text[i] === "#" && text[i + 1] === "[") {
      const read = readBracket(text, i + 2)
      if (!read) break
      if (attributeDeniesMissingDocs(read.body)) pending = true
      i = read.end
      continue
    }
    if (depth === 0 && text[i] === "#" && text[i + 1] === "!" && text[i + 2] === "[") {
      const read = readBracket(text, i + 3)
      if (!read) break
      i = read.end
      continue
    }
    if (text[i] === "{") {
      if (depth === 0) {
        bodyDenied = pending
        finishItem(true)
      }
      depth += 1
      i += 1
      continue
    }
    if (text[i] === "}") {
      if (depth > 0) {
        depth -= 1
        if (depth === 0) bodyDenied = false
      }
      i += 1
      continue
    }
    if (depth === 0 && text[i] === ";") {
      finishItem(false)
      i += 1
      continue
    }
    if (
      depth === 0 &&
      text.startsWith("mod", i) &&
      text[i - 1] !== "#" &&
      !identChar(text[i - 1]) &&
      !identChar(text[i + 3])
    ) {
      i += 3
      while (i < n && /\s/u.test(text[i])) i += 1
      const nameAt = i
      while (identChar(text[i])) i += 1
      pendingMod = text.slice(nameAt, i)
      continue
    }
    i += 1
  }
  return { modules, docs }
}

export function moduleDeniesMissingDocs(text) {
  let i = 0
  let depth = 0
  const n = text.length
  while (i < n) {
    const skipped = skipRustCommentOrLiteral(text, i)
    if (skipped !== i) {
      i = skipped
      continue
    }
    if (depth === 0 && text[i] === "#" && text[i + 1] === "!" && text[i + 2] === "[") {
      const read = readBracket(text, i + 3)
      if (!read) return false
      if (attributeDeniesMissingDocs(read.body)) return true
      i = read.end
      continue
    }
    if (text[i] === "{") depth += 1
    else if (text[i] === "}" && depth > 0) depth -= 1
    i += 1
  }
  return false
}

function rustModuleChain(normalized) {
  const crate = /^(crates\/[^/]+|src-tauri)\//.exec(normalized)
  if (!crate) return []
  const root = `${crate[1]}/src`
  if (!normalized.startsWith(`${root}/`)) return []
  const parts = normalized.slice(root.length + 1).split("/")
  const file = parts.pop()
  const stem = file.slice(0, -3)
  const dirs = parts
  const names =
    stem === "mod" || stem === "lib" || stem === "main" ? [...dirs] : [...dirs, stem]
  return names.map((name, index) => {
    const parentDirs = names.slice(0, index)
    const files =
      parentDirs.length === 0
        ? [`${root}/lib.rs`, `${root}/main.rs`]
        : [`${root}/${parentDirs.join("/")}.rs`, `${root}/${parentDirs.join("/")}/mod.rs`]
    return { name, files }
  })
}

export const documentedByGate = [
  "packages/nessa-client/src/entrances/connected-client.ts",
  "packages/nessa-client/src/entrances/node.ts",
]

export function keepsDocumentation(path, text, read = readCached) {
  const normalized = path.replaceAll("\\", "/")
  if (SDK_CRATES.some((name) => normalized.startsWith(`crates/${name}/`))) return true
  if (documentedByGate.includes(normalized)) return true
  if (!normalized.endsWith(".rs")) return false
  if (moduleDeniesMissingDocs(text)) return true
  if (!/^(crates\/[^/]+|src-tauri)\//.exec(normalized)) return false
  for (const { name, files } of rustModuleChain(normalized)) {
    for (const file of files) {
      const source = read(file)
      if (moduleDeniesMissingDocs(source) || outerMissingDocs(source).modules.has(name))
        return true
    }
  }
  return false
}

export function proseRanges(text, path) {
  const keepDoc = keepsDocumentation(path, text)
  const required = keepDoc || !path.endsWith(".rs") ? null : outerMissingDocs(text).docs
  return commentRanges(text, path).filter(
    (range) => !(isDoc(text, range) && (keepDoc || required?.has(range[0]))),
  )
}

export function addedProse(text, path, added) {
  const lines = []
  const seen = new Set()
  for (const range of proseRanges(text, path)) {
    const last = range[1] > range[0] ? range[1] - 1 : range[0]
    for (let line = lineOf(text, range[0]); line <= lineOf(text, last); line += 1) {
      if (added.has(line) && !seen.has(line)) {
        seen.add(line)
        lines.push(line)
      }
    }
  }
  return lines
}

export function stripAddedProse(text, path, added) {
  return strip(text, proseRanges(text, path), (line) => added.has(line))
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
      [".rs", ".css", ".ts", ".tsx", ".mjs", ".js", ".sh", ".hcl", ".cedar"].includes(
        extname(path),
      ),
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
      const blocksIn = new Map()
      for (const path of changedSources(base)) {
        const text = readFileSync(path, "utf8")
        const crate = path.endsWith(".rs") ? crateOf(path) : null
        const found = addedProse(text, path, addedLines(base, path))
        if (crate && found.length && !blocksIn.has(crate))
          blocksIn.set(crate, blocksOfCrate(base, crate))
        const added =
          crate && found.length
            ? withoutMoved(text, path, found, blocksIn.get(crate))
            : found
        for (const line of added) failures.push(`${path}:${line}`)
      }
    }
    for (const path of cleanFiles()) {
      const text = readFileSync(path, "utf8")
      for (const [start] of proseRanges(text, path))
        failures.push(`${path}:${lineOf(text, start)}`)
    }
    if (failures.length) {
      console.error(
        `Remove these source comments (CODING_STANDARDS.md, Source comments). Put the rationale in the owning documentation and the invariant in a test. A \`///\`, \`//!\`, or \`/**\` comment is kept only in crates/nessa-sdk and the crates it re-exports, or where a module denies missing_docs; a shell, Packer, or Cedar comment is not:\n${failures.join("\n")}`,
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
      const next = keep
        ? stripAddedProse(text, path, keep)
        : strip(text, proseRanges(text, path))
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
