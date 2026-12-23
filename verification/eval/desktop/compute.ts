import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import type { NessaClient } from "@nessa/client/internal"

type Instance = { readonly id: string; readonly tags: unknown }

export const LAMBDA_KEY = "eval-lambda-key"

export async function listenAsLambda({ lingers = false } = {}) {
  let made = 0
  let ending: Instance[] = []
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
      if (request.headers.authorization !== `Bearer ${LAMBDA_KEY}`) {
        const error = { code: "global/invalid-api-key", message: "no", suggestion: "" }
        answer(401, { error })
        return
      }
      const text = Buffer.concat(chunks).toString("utf8")
      const body = (text ? JSON.parse(text) : {}) as Record<string, unknown>
      const shown = (status: string) => (instance: Instance) => ({
        ...instance,
        status,
        ip: "203.0.113.7",
        region: { name: "us-west-1", description: "California" },
        instance_type: { name: "gpu_1x_a10" },
      })
      switch (`${request.method} ${request.url}`) {
        case "GET /api/v1/instances": {
          const data = [
            ...instances.map(shown("active")),
            ...ending.map(shown("terminating")),
          ]
          ending = []
          return answer(200, { data })
        }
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
          if (lingers) ending = instances.filter((instance) => ids.includes(instance.id))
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
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done))
  const { port } = server.address() as AddressInfo
  return {
    url: `http://127.0.0.1:${port}/api/v1`,
    running: () => instances.length,
    close: () => server.close(),
  }
}

export async function openVault(owner: Pick<NessaClient, "calls">) {
  const vault = await owner.calls.account.getVaultStatus()
  const passphrase = "eval-compute-vault-passphrase"
  if (vault.state === "unconfigured")
    await owner.calls.account.createVault({ passphrase })
  else if (vault.state === "locked") await owner.calls.account.unlockVault({ passphrase })
}
