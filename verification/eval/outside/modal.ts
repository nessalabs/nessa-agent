import { json, objectOf, type Answers } from "./http.ts"
import { newId, type Kept, type Machine, type PretendMachines } from "./machines.ts"

export const MODAL_KEY = { id: "ak-local", secret: "as-local" } as const

type Refused = "keyRefused" | "quota" | "noRoom" | "notFound" | "rejected"

const refused = (kind: Refused, detail: string) => ({ error: { kind, detail } })

const told = ({ bytes, cut }: Kept) => ({ bytes: bytes.toString("base64"), cut })

export function modalCloud(machines: PretendMachines): Answers {
  const shown = (machine: Machine) => ({
    id: machine.id,
    state: machines.state(machine) === "ready" ? "ready" : "created",
    group: machine.tags.group,
    index: machine.tags.index,
    shape: machine.shape,
    region: machine.region,
    ask: machine.tags.ask,
    until: machine.tags.until,
  })
  const listed = () =>
    machines.running("modal").filter((machine) => machines.state(machine) !== "stopping")

  const answer = async (ask: Record<string, unknown>): Promise<object> => {
    const token = ask.token as { id?: unknown; secret?: unknown } | undefined
    if (token?.id !== MODAL_KEY.id || token.secret !== MODAL_KEY.secret)
      return refused("keyRefused", `The key here is ${MODAL_KEY.id}, ${MODAL_KEY.secret}`)
    switch (ask.op) {
      case "list":
        return {
          ok: listed()
            .filter(({ tags }) => ask.group === null || tags.group === ask.group)
            .map(shown),
        }
      case "start": {
        const before = listed().find(({ name }) => name === ask.name)
        if (before) return { ok: shown(before) }
        const tag = (name: string) => String(ask[name])
        const made = machines.make(
          {
            cloud: "modal",
            shape: tag("shape"),
            name: tag("name"),
            region: ask.region === null ? null : tag("region"),
            tags: {
              group: tag("group"),
              index: tag("index"),
              ask: tag("ask"),
              until: tag("until"),
            },
            endsAfterMs: Number(ask.timeMs),
          },
          `sb-${newId(11)}`,
        )
        return made === "full"
          ? refused("quota", "No more machines on this account")
          : { ok: shown(made) }
      }
      case "stop":
        for (const id of ask.ids as readonly string[]) machines.stop("modal", id)
        return { ok: null }
      case "run": {
        const machine = machines.find("modal", String(ask.id))
        if (machine === undefined) return refused("notFound", "There is no such machine")
        const ended = await machines.run(machine.id, {
          argv: ["sh", "-c", String(ask.script)],
          input: Buffer.from(String(ask.input), "base64"),
          timeMs: Number(ask.timeMs),
          keep: Number(ask.keep),
        })
        return {
          ok: {
            code: ended.code,
            stdout: told(ended.stdout),
            stderr: told(ended.stderr),
          },
        }
      }
      default:
        return refused("rejected", "Not part of the stand-in")
    }
  }

  return async ({ method, url, body }) =>
    method === "POST" && url.pathname === "/ask"
      ? json(200, await answer(objectOf(body)))
      : json(404, {})
}
