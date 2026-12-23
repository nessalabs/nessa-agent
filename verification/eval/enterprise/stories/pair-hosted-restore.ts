import assert from "node:assert/strict"
import { randomBytes, randomUUID } from "node:crypto"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { gateway, mock, story, systemProcesses, waitFor } from "../../src/index.ts"
import {
  startPostgresDeployment,
  type DeploymentReplica,
  type PostgresDeployment,
} from "../postgres-deployment.ts"
import { newChat } from "../../src/client-steps.ts"

const suffix = (deployment: string) => deployment.replaceAll("-", "_")

function scratchName(postgres: string) {
  const name = `scratch_${randomBytes(6).toString("hex")}`
  const url = new URL(postgres)
  url.pathname = `/${name}`
  return { name, url: url.href }
}

async function copySchemasToScratch(
  cell: PostgresDeployment,
  scratch: { readonly name: string; readonly url: string },
  abort: AbortSignal,
) {
  await cell.sql(cell.postgres, `CREATE DATABASE ${scratch.name}`, abort)
  const dump = await systemProcesses().runUntil(
    {
      command: "bash",
      args: [
        "-c",
        'set -o pipefail; pg_dump --no-owner -n "$1" "$2" | sed "/^SET transaction_timeout = /d" | psql -v ON_ERROR_STOP=1 -q "$3" >/dev/null',
        "copy",
        `*_${suffix(cell.deployment)}`,
        cell.postgres,
        scratch.url,
      ],
      env: { PATH: process.env.PATH ?? "" },
      tag: "eval-pg-dump",
    },
    AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
  )
  assert.equal(dump.status, 0, `pg_dump to scratch failed: ${dump.stderr}`)
}

async function readable(
  cell: PostgresDeployment,
  replica: DeploymentReplica,
  conversationId: string,
): Promise<boolean> {
  const client = await cell.connect(replica)
  try {
    return await client.calls.sessions.get({ conversationId }).then(
      () => true,
      () => false,
    )
  } finally {
    client.close()
  }
}

async function createChat(
  cell: PostgresDeployment,
  replica: DeploymentReplica,
): Promise<string> {
  const client = await cell.connect(replica)
  try {
    const id = randomUUID()
    await newChat(client, { conversationId: id, agent: "claude" })
    return id
  } finally {
    client.close()
  }
}

function readClaudeLaunch(namespace: string): {
  readonly argv: readonly string[]
  readonly model: string
} {
  const raw = JSON.parse(readFileSync(join(namespace, "config.json"), "utf8")) as {
    agents?: {
      runtimes?: Record<
        string,
        { command?: string; stagedRuntime?: string[]; args?: string[]; model?: string }
      >
    }
  }
  const runtime = raw.agents?.runtimes?.claude
  assert.ok(runtime?.command && runtime.model, "claude runtime configured")
  return {
    argv: [runtime.command, ...(runtime.stagedRuntime ?? []), ...(runtime.args ?? [])],
    model: runtime.model,
  }
}

export default story(
  {
    rule: "DADM-006",
    scenario: "hosted-adopt-restore-from-scratch",
    needs: ["world.postgres", "agent.mock", "agent.mock.claude"],
    world: { gateway: gateway.postgres(), agents: { claude: mock.claude() } },
  },
  async ({ world, abort }) => {
    assert.ok(world.gateway, "world.gateway is available")
    const claudeLaunch = readClaudeLaunch(world.gateway.namespace)
    const cell = await startPostgresDeployment({ abort })
    const scratch = scratchName(cell.postgres)
    try {
      cell.configureClaude(claudeLaunch.argv, claudeLaunch.model)
      const provisioned = await cell.provision(abort)
      assert.equal(provisioned.status, 0, `provisioning failed: ${provisioned.text}`)

      const first = await cell.start("a", abort)
      await cell.leader([first], abort, 60_000)
      const kept = await createChat(cell, first)
      const signedIn = await cell.signIn(first, abort)
      assert.ok(
        signedIn === 204 || signedIn === 200,
        `browser sign-in before restore point answered ${signedIn}`,
      )
      await first.stop()

      await copySchemasToScratch(cell, scratch, abort)

      const second = await cell.start("b", abort)
      await cell.leader([second], abort, 60_000)
      const lost = await createChat(cell, second)
      await cell.signIn(second, abort)
      assert.equal(await readable(cell, second, kept), true)
      assert.equal(await readable(cell, second, lost), true)

      const adopt = (confirm: string) =>
        cell.command(
          [
            "deployment",
            "adopt-restore",
            "--source-url",
            scratch.url,
            "--confirm",
            confirm,
          ],
          abort,
        )

      const live = await adopt(cell.deployment)
      assert.notEqual(live.status, 0, "adopt-restore refused while gateway leads")
      assert.match(live.text, /another replica leads/)

      const before = second.epoch()
      const readRecords = (db: string) =>
        cell.sql(
          db,
          `SELECT public_id || ':' || tail FROM "r_${suffix(cell.deployment)}".es_names ORDER BY public_id`,
          abort,
        )
      const point = await readRecords(scratch.url)
      const later = await readRecords(cell.postgres)
      assert.notEqual(later, point)
      assert.ok(later.includes(lost))
      assert.equal(point.includes(lost), false)

      await second.stop()
      await waitFor(
        async () => {
          const held = await cell.sql(
            cell.postgres,
            `SELECT deadline >= clock_timestamp() FROM "d_${suffix(cell.deployment)}".deployment_lease`,
            abort,
          )
          return held !== "t"
        },
        (expired) => expired,
        AbortSignal.any([abort, AbortSignal.timeout(cell.ttlMs * 4 + 10_000)]),
        "deployment lease to expire before adopt-restore",
      )

      const stranger = await adopt(`${cell.deployment}-other`)
      assert.notEqual(stranger.status, 0, "adopt-restore refuses another deployment id")
      assert.match(stranger.text, /another deployment/)

      const restored = await adopt(cell.deployment)
      const at = Number(/was restored at epoch (\d+)/.exec(restored.text)?.[1])
      assert.equal(restored.status, 0, `adopt-restore failed: ${restored.text}`)
      assert.ok(at > before, `restored epoch ${at} is above ${before}`)
      const ended = Number(/(\d+) browser sessions ended/.exec(restored.text)?.[1])
      assert.equal(ended, 1, `restore ended 1 browser session: ${restored.text}`)

      const auditedRaw = await cell.sql(
        cell.postgres,
        `SELECT fields->>'epoch' || ' ' || initiator FROM "a_${suffix(cell.deployment)}".audit_events WHERE kind='deployment.restored' ORDER BY sequence`,
        abort,
      )
      const audited = auditedRaw
        .split("\n")
        .filter(Boolean)
        .map((line) => {
          const [epoch, initiator] = line.split(" ")
          return { epoch: Number(epoch), initiator }
        })
      assert.equal(audited.length, 1)
      assert.equal(audited[0]!.epoch, at)
      assert.match(audited[0]!.initiator ?? "", /^operator:.+/)

      const fence = Number(
        await cell.sql(
          cell.postgres,
          `SELECT fence FROM "r_${suffix(cell.deployment)}".es_store`,
          abort,
        ),
      )
      assert.ok(fence >= at, `record store fence ${fence} >= restore epoch ${at}`)
      assert.equal(await readRecords(cell.postgres), point)

      const third = await cell.start("c", abort)
      await cell.leader([third], abort, 60_000)
      assert.ok(third.epoch() > at, `restored deployment leads above ${at}`)
      assert.equal(await readable(cell, third, kept), true)
    } finally {
      try {
        await cell.close()
      } finally {
        await cell
          .sql(
            cell.postgres,
            `DROP DATABASE IF EXISTS ${scratch.name} WITH (FORCE)`,
            AbortSignal.timeout(30_000),
          )
          .catch(() => {})
      }
    }
  },
)
