import assert from "node:assert/strict"
import { randomBytes } from "node:crypto"
import { existsSync } from "node:fs"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { postgresUrl } from "../../src/gateway-env.ts"
import { story, systemProcesses, waitFor } from "../../src/index.ts"
import {
  judgeTenancyHistory,
  type TenancyAttempt,
  type TenancyRow,
} from "../tenancy-race.ts"

const BIN = join(repoRoot, "target/debug/examples/tenancy_chaos")
const WRITERS = 4
const STEPS = 150
const KILL_AFTER = 20
const WRITER_TIMEOUT_MS = 120_000
const CLEANUP_TIMEOUT_MS = 30_000

function parseJsonLines<T>(text: string): T[] {
  const parsed: T[] = []
  for (const line of text.split("\n")) {
    const trimmed = line.trim()
    if (trimmed !== "null" && !trimmed.startsWith("{")) continue
    try {
      parsed.push(JSON.parse(trimmed) as T)
    } catch {
      continue
    }
  }
  return parsed
}

async function runChaos<T>(args: readonly string[], abort: AbortSignal): Promise<T> {
  const result = await systemProcesses().runUntil(
    {
      command: BIN,
      args,
      env: { PATH: process.env.PATH ?? "" },
      tag: "eval-tenancy-chaos",
    },
    AbortSignal.any([abort, AbortSignal.timeout(WRITER_TIMEOUT_MS)]),
  )
  assert.equal(
    result.status,
    0,
    `tenancy_chaos ${args[0]} exited ${result.status}: ${result.stderr.slice(-400)}`,
  )
  const lines = parseJsonLines<T>(result.stdout)
  const tail = lines.at(-1)
  assert.ok(tail !== undefined, `tenancy_chaos ${args[0]} printed no JSON output`)
  return tail
}

export default story(
  {
    rule: "TENANCY-003",
    scenario: "tenancy-race-postgres-and-roles",
    needs: ["world.postgres"],
  },
  async ({ seed, abort }) => {
    assert.ok(
      existsSync(BIN),
      "build tenancy_chaos first (cargo build -p nessa-postgres --example tenancy_chaos)",
    )
    const pg = postgresUrl(process.env)
    assert.ok(pg, "NESSA_POSTGRES_URL is set")

    const tag = randomBytes(5).toString("hex")
    const name = `race_${tag}`
    const cell = `race-${tag}`
    const deployments = [`acme-${tag}`, `beta-${tag}`] as const
    const processes = systemProcesses()

    try {
      const opened = await runChaos<{ readonly url: string }>(["open", pg, name], abort)
      const url = opened.url
      await runChaos<unknown>(["read", url, cell, deployments[0]], abort)

      for (const deployment of deployments) {
        let killed = 0
        let writer0Done = false
        const writer0Abort = new AbortController()
        const deadline = AbortSignal.any([abort, AbortSignal.timeout(WRITER_TIMEOUT_MS)])
        const runs = Array.from({ length: WRITERS }, (_, writer) => {
          const signal =
            writer === 0 ? AbortSignal.any([deadline, writer0Abort.signal]) : deadline
          const run = processes.runUntil(
            {
              command: BIN,
              args: [
                "write",
                url,
                cell,
                deployment,
                `org-${deployment}`,
                String(1 + writer + 7 * (seed % 1000)),
                String(STEPS),
              ],
              env: { PATH: process.env.PATH ?? "" },
              tag: `eval-tenancy-writer-${writer}`,
            },
            signal,
          )
          if (writer === 0) {
            return run.then((result) => {
              writer0Done = true
              return result
            })
          }
          return run
        })

        await waitFor(
          async () => {
            if (writer0Done) return true
            const current = await runChaos<TenancyRow | null>(
              ["read", url, cell, deployment],
              deadline,
            )
            return (current?.revision ?? 0) >= KILL_AFTER
          },
          (ready) => ready,
          deadline,
          "tenancy race to reach kill threshold revision",
        )
        if (!writer0Done) {
          killed = 1
          writer0Abort.abort()
        }

        const results = await Promise.all(runs)
        for (const [writer, result] of results.entries()) {
          const ok = result.status === 0 || (writer === 0 && killed === 1)
          assert.ok(
            ok,
            `writer ${writer} of ${deployment} exited ${String(result.status)}: ${result.stderr.slice(-400)}`,
          )
        }

        const attempts = results.flatMap((result) =>
          parseJsonLines<TenancyAttempt>(result.stdout),
        )
        const last = await runChaos<TenancyRow | null>(
          ["read", url, cell, deployment],
          abort,
        )
        assert.deepEqual(
          judgeTenancyHistory(attempts, last, killed),
          [],
          `${deployment} tenancy history holds`,
        )
        const conflicts = attempts.filter((each) => each.answer === "conflict").length
        assert.ok(conflicts > 0, `${deployment}: at least one put lost a race`)
      }

      for (const deployment of deployments) {
        await runChaos<unknown>(["schema", url, deployment], abort)
      }
      const tenants = await Promise.all(
        deployments.map((deployment, at) =>
          runChaos<{
            readonly leaked: number
            readonly wrongUser: number
            readonly own: number
            readonly denied: number
            readonly rows: number
          }>(["tenant", url, deployment, deployments[1 - at]!, "40"], abort),
        ),
      )
      for (const [at, tenant] of tenants.entries()) {
        assert.equal(tenant.leaked, 0, `${deployments[at]} leaked no other schema`)
        assert.equal(tenant.wrongUser, 0, `${deployments[at]} used its own role`)
        assert.equal(tenant.own, 160)
        assert.equal(tenant.denied, 160)
        assert.equal(tenant.rows, 160)
      }
    } finally {
      await runChaos<unknown>(
        ["close", pg, name, ...deployments],
        AbortSignal.timeout(CLEANUP_TIMEOUT_MS),
      ).catch(() => {})
    }
  },
)
