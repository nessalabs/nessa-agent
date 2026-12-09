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

function parseJsonLines<T>(text: string): T[] {
  const parsed: T[] = []
  for (const line of text.split("\n")) {
    const trimmed = line.trim()
    if (!trimmed.startsWith("{")) continue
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
        const children = Array.from({ length: WRITERS }, (_, writer) =>
          processes.spawn({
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
          }),
        )

        try {
          const killer = children[0]!
          await waitFor(
            async () =>
              killer.exitStatus() !== undefined ||
              parseJsonLines<TenancyAttempt>(killer.output()).length >= KILL_AFTER,
            (ready) => ready,
            AbortSignal.any([abort, AbortSignal.timeout(WRITER_TIMEOUT_MS)]),
            "first writer to emit kill threshold lines",
          )
          if (killer.exitStatus() === undefined && killer.pid > 0) {
            killed = 1
            processes.signalGroup(killer.pid, "SIGKILL")
          }

          const statuses = await Promise.all(children.map((child) => child.exited))
          for (const [writer, status] of statuses.entries()) {
            const ok = status.code === 0 || (writer === 0 && status.signal === "SIGKILL")
            assert.ok(
              ok,
              `writer ${writer} of ${deployment} exited ${status.code ?? status.signal}: ${children[writer]!.output().slice(-400)}`,
            )
          }

          const attempts = children.flatMap((child) =>
            parseJsonLines<TenancyAttempt>(child.output()),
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
        } finally {
          for (const child of children) {
            if (child.exitStatus() === undefined && child.pid > 0) {
              processes.signalGroup(child.pid, "SIGKILL")
              await child.exited
            }
          }
        }
      }

      for (const deployment of deployments) {
        await runChaos<unknown>(["schema", url, deployment], abort)
      }
      const tenants = await Promise.all(
        deployments.map((deployment, at) =>
          runChaos<{
            readonly leaked: boolean
            readonly wrongUser: boolean
            readonly own: number
            readonly denied: number
            readonly rows: number
          }>(["tenant", url, deployment, deployments[1 - at]!, "40"], abort),
        ),
      )
      for (const [at, tenant] of tenants.entries()) {
        assert.equal(tenant.leaked, false, `${deployments[at]} leaked no other schema`)
        assert.equal(tenant.wrongUser, false, `${deployments[at]} used its own role`)
        assert.equal(tenant.own, 160)
        assert.equal(tenant.denied, 160)
        assert.equal(tenant.rows, 160)
      }
    } finally {
      await runChaos<unknown>(["close", pg, name, ...deployments], abort).catch(() => {})
    }
  },
)
