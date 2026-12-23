import type { Keeping } from "../../application/kept"

const FIRST_WAIT_MS = 5_000
const LONGEST_WAIT_MS = 10 * 60_000

export interface Forgetting {
  start(): void
  forget(gateway: string): void
}

export function createForgetting({
  keeping: { keys, docs, copies },
  after,
}: {
  keeping: Keeping
  after: (ms: number, run: () => void) => () => void
}): Forgetting {
  const forget = (gateway: string, waitMs = FIRST_WAIT_MS) => {
    const forgetAll = async () => {
      await docs.forget(gateway)
      const all = await copies.all()
      const theirs = all.filter(({ scope }) => scope === gateway)
      await Promise.all(theirs.map((at) => copies.drop(at, at.key)))
      await keys.forget(gateway)
      await docs.forgot(gateway)
    }
    forgetAll().catch((cause: unknown) => {
      console.error("What was kept of a removed gateway could not be deleted yet", cause)
      after(waitMs, () => forget(gateway, Math.min(waitMs * 2, LONGEST_WAIT_MS)))
    })
  }

  return {
    forget: (gateway) => forget(gateway),
    start: () => {
      docs.forgetting().then(
        (gateways) => gateways.forEach((gateway) => forget(gateway)),
        (cause: unknown) => {
          console.error("Which gateways were removed could not be read", cause)
        },
      )
    },
  }
}

export function keepingFor(
  keeping: Keeping,
  mayKeep: (gateway: string) => boolean,
): Keeping {
  const { keys, docs } = keeping
  return {
    ...keeping,
    keys: {
      ...keys,
      keep: async (gateway, key) => {
        const forgetting = await docs.forgetting()
        if (forgetting.includes(gateway) || !mayKeep(gateway)) return false
        return keys.keep(gateway, key)
      },
    },
    docs: {
      ...docs,
      add: async (at, change) => (mayKeep(at.scope) ? docs.add(at, change) : undefined),
    },
  }
}
