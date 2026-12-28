import { json, objectOf, type Answer, type Answers } from "./http.ts"
import { newId, type Machine, type PretendMachines } from "./machines.ts"
import type { PriceList } from "./prices.ts"

export const LAMBDA_KEY = "local-lambda-key"
const NETWORK = "203.0.113"
const REGIONS = [
  { name: "us-west-1", description: "California" },
  { name: "us-east-1", description: "Virginia" },
]

export const addressOf = ({ place }: Machine): string => `${NETWORK}.${place}`

const refused = (status: number, code: string, message: string): Answer =>
  json(status, { error: { code, message, suggestion: "" } })

type Tag = { readonly key: string; readonly value: string }

export function lambdaCloud(machines: PretendMachines, prices: () => PriceList): Answers {
  const shown = (machine: Machine) => {
    const state = machines.state(machine)
    const status =
      state === "starting" ? "booting" : state === "ready" ? "active" : "terminating"
    return {
      id: machine.id,
      name: machine.name,
      status,
      ip: addressOf(machine),
      region: REGIONS.find(({ name }) => name === machine.region) ?? REGIONS[0],
      instance_type: { name: machine.shape },
      tags: Object.entries(machine.tags).map(([key, value]) => ({ key, value })),
    }
  }

  const types = () =>
    Object.fromEntries(
      prices()
        .prices.filter(({ cloud }) => cloud === "lambda")
        .map((price) => {
          const {
            shape,
            microsPerHour,
            gpu = "",
            gpus = 0,
            cpus = 30,
            memoryGib = 200,
          } = price
          const instance_type = {
            name: shape,
            description: `${gpus}x ${gpu}`,
            gpu_description: gpu,
            price_cents_per_hour: Math.round(microsPerHour / 10_000),
            specs: { vcpus: cpus, memory_gib: memoryGib, storage_gib: 1400, gpus },
          }
          return [shape, { instance_type, regions_with_capacity_available: REGIONS }]
        }),
    )

  const launch = (body: Record<string, unknown>): Answer => {
    const shape = String(body.instance_type_name)
    if (!Object.hasOwn(types(), shape))
      return refused(400, "global/invalid-parameters", `There is no ${shape}`)
    const tags = Array.isArray(body.tags) ? (body.tags as readonly Tag[]) : []
    const made = machines.make(
      {
        cloud: "lambda",
        shape,
        name: String(body.name ?? ""),
        region: String(body.region_name),
        tags: Object.fromEntries(tags.map(({ key, value }) => [key, value])),
        endsAfterMs: null,
      },
      newId(16),
    )
    return made === "full"
      ? refused(
          400,
          "instance-operations/launch/insufficient-capacity",
          "No room for one more machine",
        )
      : json(200, { data: { instance_ids: [made.id] } })
  }

  const terminate = (body: Record<string, unknown>): Answer => {
    const ids = Array.isArray(body.instance_ids) ? body.instance_ids.map(String) : []
    if (ids.some((id) => machines.find("lambda", id) === undefined))
      return refused(404, "global/object-does-not-exist", "There is no such machine")
    const terminated = ids.map((id) => {
      const machine = machines.find("lambda", id) as Machine
      machines.stop("lambda", id)
      return shown(machine)
    })
    return json(200, { data: { terminated_instances: terminated } })
  }

  const ssh = async (body: Record<string, unknown>): Promise<Answer> => {
    const machine = machines
      .running("lambda")
      .find((one) => addressOf(one) === body.address && machines.state(one) === "ready")
    if (machine === undefined)
      return refused(404, "global/not-found", "Nobody answers there")
    const ended = await machines.run(machine.id, {
      argv: ["bash", "-c", String(body.command)],
      input: Buffer.from(String(body.input ?? ""), "base64"),
      timeMs: 24 * 60 * 60 * 1000,
      keep: 8 * 1024 * 1024,
    })
    return json(200, {
      code: ended.code,
      stdout: ended.stdout.bytes.toString("base64"),
      stderr: ended.stderr.bytes.toString("base64"),
    })
  }

  return ({ method, url, headers, body }) => {
    if (method === "POST" && url.pathname === "/ssh") return ssh(objectOf(body))
    if (headers.authorization !== `Bearer ${LAMBDA_KEY}`)
      return refused(401, "global/invalid-api-key", `The key here is ${LAMBDA_KEY}`)
    switch (`${method} ${url.pathname}`) {
      case "GET /api/v1/instances":
        return json(200, { data: machines.running("lambda").map(shown) })
      case "GET /api/v1/instance-types":
        return json(200, { data: types() })
      case "POST /api/v1/ssh-keys":
        return json(200, {
          data: {
            id: newId(16),
            name: objectOf(body).name,
            public_key: "ssh-ed25519 PRETEND",
            private_key: "PRETEND",
          },
        })
      case "POST /api/v1/instance-operations/launch":
        return launch(objectOf(body))
      case "POST /api/v1/instance-operations/terminate":
        return terminate(objectOf(body))
      default:
        return refused(404, "global/not-found", "Not part of the stand-in")
    }
  }
}
