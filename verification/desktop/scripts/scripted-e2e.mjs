#!/usr/bin/env node
/**
 * One signed-out command for native resize and gateway-backed checks (#510). It builds
 * `nessa-server`, starts each check with the scripted agent, and runs it in
 * Chromium and WebKit. stdout is one verdict line. The short summary for a
 * pull request body is printed on stderr and written to `pr-summary.md` in
 * the evidence directory.
 *
 *   pnpm test:e2e:scripted
 *   pnpm test:e2e:scripted -- --mode prod --evidence /tmp/scripted-e2e
 *   pnpm test:e2e:scripted -- --channel bundled
 *
 * `--mode prod` previews a production build for the checks that can run
 * against one. `mcp-apps-gateway` needs the dev server's sandbox meta, so a
 * production run lists it as not run and does not count that as could-not-run.
 * Exit 0 pass, 1 fail, 2 could-not-run.
 *
 * It does not need a harness's node_modules or an owner credential. Live
 * provider checks (`pnpm agent:e2e`) are separate.
 */
import { spawn, spawnSync } from "node:child_process"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { parseArgs } from "node:util"
import { fileURLToPath } from "node:url"

import { defaultChannel } from "./lib/cli.mjs"
import {
  exitOf,
  overallVerdict,
  prSummary,
  relevantLines,
  verdictLine,
} from "./lib/scripted-evidence.mjs"

const repoRoot = join(dirname(fileURLToPath(import.meta.url)), "../../..")

const help = `test:e2e:scripted — gateway-backed eval checks, signed out

Usage: node verification/desktop/scripts/scripted-e2e.mjs [--mode dev|prod] [--evidence <dir>] [--agent claude|codex] [--channel <name>]

Builds nessa-server, then runs eval stories for APPREV-001, MCPHOST-001, and GWPAIR-001.
stdout is one JSON verdict line. The summary is on stderr and in
<evidence>/pr-summary.md.
`

function refuse(message) {
  process.stderr.write(`test:e2e:scripted: ${message}\n`)
  process.stdout.write(
    verdictLine({ verdict: "could-not-run", evidence: "", summary: "" }),
  )
  process.exit(2)
}

function child(args) {
  return new Promise((resolve) => {
    const proc = spawn(process.execPath, args, {
      cwd: repoRoot,
      stdio: ["ignore", "pipe", "pipe"],
    })
    proc.stdout.on("data", (chunk) => process.stderr.write(chunk))
    proc.stderr.on("data", (chunk) => process.stderr.write(chunk))
    proc.on("error", () => resolve(2))
    proc.on("exit", (code) => resolve(code ?? 2))
  })
}

function readJson(path) {
  try {
    return JSON.parse(readFileSync(path, "utf8"))
  } catch {
    return null
  }
}

const evalRules = ["APPREV-001", "MCPHOST-001", "GWPAIR-001"]

let values
try {
  ;({ values } = parseArgs({
    args: process.argv.slice(2).filter((arg, index) => !(index === 0 && arg === "--")),
    options: {
      help: { type: "boolean", short: "h", default: false },
      mode: { type: "string", default: "dev" },
      evidence: { type: "string" },
      agent: { type: "string", default: "claude" },
      channel: { type: "string", default: defaultChannel },
    },
    allowPositionals: false,
  }))
} catch (error) {
  refuse(error.message)
}
if (values.help) {
  process.stdout.write(help)
  process.exit(0)
}
if (
  !["dev", "prod"].includes(values.mode) ||
  !["claude", "codex"].includes(values.agent) ||
  !["chrome", "bundled"].includes(values.channel)
) {
  refuse(
    "--mode is dev or prod, --agent is claude or codex, and --channel is chrome or bundled",
  )
}

const evidence =
  values.evidence ?? `${tmpdir()}/nessa-scripted-e2e-${Date.now().toString(36)}`
mkdirSync(evidence, { recursive: true })

process.stderr.write("building nessa-server…\n")
const build = spawnSync("cargo", ["build", "-p", "nessa-server"], {
  cwd: repoRoot,
  stdio: ["ignore", "pipe", "pipe"],
})
if (build.stdout?.length) process.stderr.write(build.stdout)
if (build.stderr?.length) process.stderr.write(build.stderr)
if (build.status !== 0) {
  const summary = join(evidence, "pr-summary.md")
  const text = prSummary({
    verdict: "could-not-run",
    checks: evalRules.map((name) => ({
      name,
      skipped: "not run: the gateway did not build",
    })),
    lines: ["cargo build -p nessa-server failed"],
  })
  writeFileSync(summary, text)
  process.stderr.write(text)
  process.stdout.write(verdictLine({ verdict: "could-not-run", evidence, summary }))
  process.exit(2)
}

const evalDir = join(evidence, "eval")
mkdirSync(evalDir, { recursive: true })
const status = await child([
  join(repoRoot, "verification/eval/src/run.ts"),
  ...evalRules.flatMap((rule) => ["--only", rule]),
  "--out",
  evalDir,
])
const ran = [
  {
    name: evalRules.join(","),
    status,
    engines: { chromium: status === 0 ? "passed" : "failed" },
    document: readJson(join(evalDir, "results.json")),
    gatewayLog: existsSync(join(evalDir, "gateway.log"))
      ? readFileSync(join(evalDir, "gateway.log"), "utf8")
      : "",
  },
]

const verdict = overallVerdict(ran)
const lines = ran.flatMap((check) =>
  relevantLines({
    results: check.document?.results ?? [],
    gatewayLog: check.gatewayLog,
    verdict,
  }),
)
const summary = join(evidence, "pr-summary.md")
const text = prSummary({ verdict, checks: ran, lines })
writeFileSync(summary, text)
process.stderr.write(`\n${text}`)
process.stdout.write(verdictLine({ verdict, evidence, summary }))
process.exit(exitOf(verdict))
