import assert from "node:assert/strict"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { gateway, story, waitFor } from "../../src/index.ts"
import { COMPUTE_AUDIT, auditRecords, type AuditRecord } from "../records/audit.ts"

type Instance = { readonly id: string; readonly tags: unknown }

const KEY = "eval-lambda-key"

function standInForLambda() {
  let made = 0
  let instances: Instance[] = [
    {
      id: "i0",
      tags: [
        { key: "nessa-group", value: "left" },
        { key: "nessa-index", value: "0" },
        { key: "nessa-until", value: "1" },
        { key: "nessa-ask", value: "0123456789abcdef" },
      ],
    },
  ]
  const server = createServer((request, response) => {
    const chunks: Buffer[] = []
    request.on("data", (chunk: Buffer) => chunks.push(chunk))
    request.on("end", () => {
      const answer = (status: number, body: unknown) =>
        response
          .writeHead(status, { "content-type": "application/json" })
          .end(JSON.stringify(body))
      if (request.headers.authorization !== `Bearer ${KEY}`) {
        const error = { code: "global/invalid-api-key", message: "no", suggestion: "" }
        answer(401, { error })
        return
      }
      const text = Buffer.concat(chunks).toString("utf8")
      const body = (text ? JSON.parse(text) : {}) as Record<string, unknown>
      const shown = (instance: Instance) => ({
        ...instance,
        status: "active",
        ip: "203.0.113.7",
        region: { name: "us-west-1", description: "California" },
        instance_type: { name: "gpu_1x_a10" },
      })
      switch (`${request.method} ${request.url}`) {
        case "GET /api/v1/instances":
          return answer(200, { data: instances.map(shown) })
        case "GET /api/v1/instance-types":
          return answer(200, {
            data: {
              gpu_1x_a10: {
                instance_type: {
                  name: "gpu_1x_a10",
                  description: "1x A10",
                  gpu_description: "A10 (24 GB PCIe)",
                  price_cents_per_hour: 75,
                  specs: { vcpus: 30, memory_gib: 200, storage_gib: 1400, gpus: 1 },
                },
                regions_with_capacity_available: [
                  { name: "us-west-1", description: "California" },
                ],
              },
            },
          })
        case "POST /api/v1/ssh-keys":
          return answer(200, {
            data: { id: "k1", name: body.name, public_key: "p", private_key: "PRIVATE" },
          })
        case "POST /api/v1/instance-operations/launch": {
          made += 1
          instances = [...instances, { id: `i${made}`, tags: body.tags }]
          return answer(200, { data: { instance_ids: [`i${made}`] } })
        }
        case "POST /api/v1/instance-operations/terminate": {
          const ids = body.instance_ids as readonly string[]
          instances = instances.filter((instance) => !ids.includes(instance.id))
          return answer(200, { data: { terminated_instances: [] } })
        }
        default:
          return answer(404, {
            error: { code: "global/not-found", message: "", suggestion: "" },
          })
      }
    })
  })
  return { server, running: () => instances.length }
}

export default story(
  {
    rule: "COMPUTE-020",
    scenario: "a-group-is-rented-and-given-back",
    needs: ["world.local", "records.read"],
    world: { gateway: gateway.local(), records: [auditRecords] },
  },
  async ({ world, people, abort }) => {
    const lambda = standInForLambda()
    await new Promise<void>((done) => lambda.server.listen(0, "127.0.0.1", done))
    const { port } = lambda.server.address() as AddressInfo
    try {
      await world.server.restart({
        env: { NESSA_COMPUTE_LAMBDA_API: `http://127.0.0.1:${port}/api/v1` },
      })
      const owner = await people.owner.client()
      const vault = await owner.vault.status()
      const passphrase = "eval-compute-vault-passphrase"
      if (vault.state === "unconfigured") await owner.vault.setup(passphrase)
      else if (vault.state === "locked") await owner.vault.unlock(passphrase)

      const cloud = "lambda" as const
      const refused = await owner.compute
        .connect({ cloud, key: "wrong" })
        .catch((error: { refusal?: string }) => error.refusal)
      assert.equal(refused, "compute_key_refused")
      const connected = await owner.compute.connect({ cloud, key: KEY })
      assert.deepEqual(
        connected.accounts.map((account) => [account.cloud, account.connected]),
        [
          ["modal", false],
          ["lambda", true],
        ],
      )

      await waitFor(
        () => lambda.running(),
        (running) => running === 0,
        abort,
        "a machine whose time was up before to be ended",
      )

      const [offer] = (await owner.compute.offers({ cloud })).offers
      assert.equal(offer?.centsPerHour, 75)
      const ask = { cloud, group: "sweep", size: 1, shape: "gpu_1x_a10", seconds: 3600 }
      const started = await owner.compute.start(ask)
      assert.equal(started.machines.length, 1)
      const again = await owner.compute.start(ask)
      assert.deepEqual(again.machines[0]?.id, started.machines[0]?.id)
      assert.equal(lambda.running(), 1)

      assert.equal((await owner.compute.stop({ cloud, group: "sweep" })).stopped, 1)
      assert.equal(lambda.running(), 0)
      assert.deepEqual((await owner.compute.groups({ cloud })).groups, [])

      const records = (await world.records.read<AuditRecord>(COMPUTE_AUDIT)).map(
        ({ value }) => value,
      )
      const actions = records.map((record) => record.action)
      for (const action of ["connect_failed", "connected", "start_asked", "stopped"])
        assert.ok(actions.includes(action), `${action} is recorded`)
      assert.ok(
        records.some((record) => record.cause === "time_up" && record.group === "left"),
        "the sweep records what it ended",
      )
      assert.ok(!JSON.stringify(records).includes(KEY), "the key is in no record")
    } finally {
      lambda.server.close()
    }
  },
)
