import { randomInt } from "node:crypto"
import { mkdirSync, writeFileSync } from "node:fs"
import { dirname, resolve, sep } from "node:path"
import { json, objectOf, type Answer, type Asked } from "./http.ts"
import type { Machine, PretendMachines } from "./machines.ts"

const LETTERS = "23456789abcdefghjkmnpqrstuvwxyz"
const SHARED = "/tmp/nessa-"
const LONGEST_SECONDS = 600
const MOST_OUTPUT = 1024 * 1024

const newBoatId = () =>
  `bx_${Array.from({ length: 8 }, () => LETTERS[randomInt(LETTERS.length)]).join("")}`

const refused = (status: number, code: string, message: string): Answer =>
  json(status, {
    ok: false,
    type: "sandbox.error",
    status,
    code,
    error: { code, message, status },
    requestId: "local",
  })

export function boatMachines(machines: PretendMachines) {
  const asked = new Map<string, string>()
  const states = {
    starting: "provisioning",
    ready: "ready",
    stopping: "archiving",
    gone: "archived",
  } as const
  const shown = (machine: Machine) => ({
    id: machine.id,
    name: machine.name,
    labels: machine.tags,
    state: states[machines.state(machine)],
    type: machine.shape,
  })

  const create = ({ headers, body }: Asked): Answer => {
    const key = String(headers["idempotency-key"] ?? "")
    const before = machines.find("boat", asked.get(key) ?? "")
    if (key !== "" && before) return json(200, { ok: true, sandbox: shown(before) })
    const wanted = objectOf(body)
    const seconds = Number(wanted.ttlSeconds)
    const made = machines.make(
      {
        cloud: "boat",
        shape: String(wanted.type ?? "default"),
        name: String(wanted.name ?? ""),
        region: null,
        tags: (wanted.labels ?? {}) as Readonly<Record<string, string>>,
        endsAfterMs: seconds > 0 ? seconds * 1000 : null,
      },
      newBoatId(),
    )
    if (made === "full")
      return refused(429, "limit_reached", "No more machines on this account")
    asked.set(key, made.id)
    return json(200, {
      ok: true,
      type: "sandbox.created",
      status: "provisioning",
      sandbox: shown(made),
    })
  }

  const list = ({ url }: Asked): Answer => {
    const [key, value] = (url.searchParams.get("label") ?? "").split("=")
    const sandboxes = machines
      .running("boat")
      .filter(({ tags }) => key === "" || tags[key] === value)
      .map(shown)
    return json(200, { ok: true, sandboxes })
  }

  const write = (machine: Machine, body: string): Answer => {
    const { path, content, encoding } = objectOf(body)
    const home = machines.homeOf(machine.id)
    const file = resolve(home, String(path))
    if (!file.startsWith(home + sep) && !file.startsWith(SHARED))
      return refused(403, "not_allowed", "That path is outside the machine")
    const bytes = Buffer.from(String(content), encoding === "base64" ? "base64" : "utf8")
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, bytes, { mode: 0o600 })
    return json(200, {
      ok: true,
      type: "file.written",
      path,
      encoding,
      size: bytes.length,
    })
  }

  const command = async (machine: Machine, body: string): Promise<Answer> => {
    const asking = objectOf(body)
    const seconds = Math.min(Number(asking.timeoutSeconds ?? 60), LONGEST_SECONDS)
    const ended = await machines.run(machine.id, {
      argv: ["bash", "-c", String(asking.command)],
      input: Buffer.alloc(0),
      timeMs: seconds * 1000,
      keep: MOST_OUTPUT,
    })
    return json(200, {
      ok: true,
      type: "command.finished",
      success: ended.code === 0,
      exitCode: ended.code,
      stdout: ended.stdout.bytes.toString("utf8"),
      stderr: ended.stderr.bytes.toString("utf8"),
      timedOut: ended.timedOut,
    })
  }

  return async (request: Asked): Promise<Answer | undefined> => {
    const at = /^\/api\/v1\/sandboxes(?:\/([^/]+)(\/files|\/commands)?)?$/.exec(
      request.url.pathname,
    )
    if (at === null) return undefined
    const [, id, rest = ""] = at
    if (id === undefined)
      return request.method === "POST"
        ? create(request)
        : request.method === "GET"
          ? list(request)
          : undefined
    const machine = machines.find("boat", id)
    if (machine === undefined)
      return refused(404, "not_found", "There is no such machine")
    switch (`${request.method} ${rest}`) {
      case "GET ":
        return json(200, { ok: true, sandbox: shown(machine) })
      case "DELETE ":
        machines.stop("boat", id)
        return json(200, {
          ok: true,
          operation: {
            id: `delete-${id}`,
            kind: "sandbox",
            targetId: id,
            reason: "asked",
            status: "pending",
            attemptCount: 0,
            requestedAt: new Date(machine.madeAtMs).toISOString(),
          },
        })
    }
    if (machines.state(machine) !== "ready")
      return refused(409, "boat_starting", "The machine is not ready")
    switch (`${request.method} ${rest}`) {
      case "PUT /files":
        return write(machine, request.body)
      case "POST /commands":
        return command(machine, request.body)
      default:
        return undefined
    }
  }
}
