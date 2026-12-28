import type { Keeping } from "../../application/kept"

const FIRST_WAIT_MS = 5_000
const LONGEST_WAIT_MS = 10 * 60_000

export interface Forgetting {
  look(): void
}

export function createForgetting({
  keeping: { keys, docs, copies },
  isGone,
  onForgetting,
  after,
}: {
  keeping: Keeping
  isGone: (gateway: string) => boolean
  onForgetting: (gateway: string) => void
  after: (ms: number, run: () => void) => () => void
}): Forgetting {
  const busy = new Set<string>()

  const forgetAll = async (gateway: string) => {
    await docs.forget(gateway)
    const all = await copies.all()
    const theirs = all.filter(({ scope }) => scope === gateway)
    await Promise.all(theirs.map((at) => copies.drop(at, at.key)))
    await keys.forget(gateway)
    await docs.forgot(gateway)
  }

  const attempt = (gateway: string, waitMs: number) => {
    forgetAll(gateway).then(
      () => busy.delete(gateway),
      (cause: unknown) => {
        console.error("What was kept of a removed gateway is not deleted yet", cause)
        after(waitMs, () => attempt(gateway, Math.min(waitMs * 2, LONGEST_WAIT_MS)))
      },
    )
  }

  const forget = (gateway: string) => {
    if (busy.has(gateway)) return
    busy.add(gateway)
    onForgetting(gateway)
    attempt(gateway, FIRST_WAIT_MS)
  }

  const lookAll = async () => {
    const [gateways, stored] = await Promise.all([docs.gateways(), copies.all()])
    const kept = new Set([...gateways, ...stored].map(({ scope }) => scope))
    gateways
      .filter(({ isForgotten }) => isForgotten)
      .forEach(({ scope }) => forget(scope))
    ;[...kept].filter(isGone).forEach(forget)
  }

  let looking = false
  let isAsked = false
  const look = () => {
    isAsked = true
    if (looking) return
    looking = true
    isAsked = false
    lookAll()
      .catch((cause: unknown) => {
        console.error("What is kept of removed gateways could not be read", cause)
      })
      .finally(() => {
        looking = false
        if (isAsked) look()
      })
  }

  return { look }
}

export function keepingFor(
  keeping: Keeping,
  mayKeep: (gateway: string) => boolean,
): Keeping {
  const { keys, docs } = keeping
  const isWritten = (gateway: string) =>
    docs.keepsKey(gateway).catch((cause: unknown) => {
      console.error("That a key is kept could not be written down", cause)
      return false
    })
  return {
    ...keeping,
    keys: {
      ...keys,
      keep: async (gateway, key) => {
        if (!mayKeep(gateway) || !(await isWritten(gateway))) return false
        if (!mayKeep(gateway)) return false
        return keys.keep(gateway, key)
      },
    },
    docs: {
      ...docs,
      add: async (at, change) => (mayKeep(at.scope) ? docs.add(at, change) : undefined),
    },
  }
}
