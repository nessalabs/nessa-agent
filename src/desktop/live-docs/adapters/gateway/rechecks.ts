import type { DocsKeepResult } from "@nessa/client/internal"
import type { Lock } from "@nessalabs/nessa-sync-web"
import type { KeptAt, Keeping } from "../../application/kept"
import { isAccessOver } from "./access-over"
import type { DocLink } from "./doc-link"
import type { GatewayDocs } from "./gateway-docs"
import { UNUSED_NUMBERS } from "./kept-copy"

const FIRST_WAIT_MS = 5_000
const LONGEST_WAIT_MS = 10 * 60_000
export const COPY_COMES_MS = 30_000

export interface Rechecks {
  start(): void
  follow(gateway: string): void
  stop(gateway: string): void
}

const nameOf = ({ scope, stream, key }: KeptAt) => JSON.stringify([scope, stream, key])

export function createRechecks({
  keeping: { keys, docs, copies },
  linkOf,
  lockOf,
  after,
}: {
  keeping: Keeping
  linkOf: (gateway: string) => DocLink
  lockOf: (secret: Uint8Array) => Promise<Lock>
  after: (ms: number, run: () => void) => () => void
}): Rechecks {
  const followed = new Map<string, () => void>()

  const withoutCopy = async (gateway: string) => {
    const [records, stored] = await Promise.all([docs.all(), copies.all()])
    const held = new Set(stored.map(nameOf))
    return records.filter((one) => one.scope === gateway && !held.has(nameOf(one)))
  }

  const ask = async (gateway: string, from: GatewayDocs, isCurrent: () => boolean) => {
    const secret = await from.personKey()
    if (!isCurrent()) return true
    await keys.keep(gateway, secret)
    const { key } = await lockOf(secret)
    const [stored, records] = await Promise.all([copies.all(), docs.all()])
    const numbers = new Map(records.map((one) => [nameOf(one), one.numbers.length]))
    const theirs = stored.filter((at) => at.scope === gateway && at.key === key)
    let isAnswered = true
    for (const at of theirs) {
      if (!isCurrent()) return true
      const has = numbers.get(nameOf(at)) ?? UNUSED_NUMBERS
      const missing = Math.max(0, UNUSED_NUMBERS - has)
      let kept: DocsKeepResult
      try {
        kept = await from.keep(at.stream, missing)
      } catch (cause) {
        if (!isAccessOver(cause)) isAnswered = false
        else if (isCurrent()) await Promise.all([copies.drop(at, at.key), docs.drop(at)])
        continue
      }
      if (!isCurrent()) return true
      await docs.update(at, { canWrite: kept.canWrite, numbers: kept.writers })
    }
    return isAnswered
  }

  const sweep = async (gateway: string, before: readonly KeptAt[]) => {
    const earlier = new Set(before.map(nameOf))
    const now = await withoutCopy(gateway)
    await Promise.all(
      now.filter((one) => earlier.has(nameOf(one))).map((one) => docs.drop(one)),
    )
  }

  const follow = (gateway: string) => {
    if (followed.has(gateway)) return
    let turn = 0
    const waits = new Set<() => void>()
    const wait = (ms: number, run: () => void) => {
      const stop = after(ms, () => {
        waits.delete(stop)
        run()
      })
      waits.add(stop)
    }
    const next = () => {
      waits.forEach((stop) => stop())
      waits.clear()
      turn += 1
      return turn
    }
    const attempt = (from: GatewayDocs, mine: number, waitMs: number) => {
      const again = () => {
        if (mine !== turn) return
        wait(waitMs, () => attempt(from, mine, Math.min(waitMs * 2, LONGEST_WAIT_MS)))
      }
      ask(gateway, from, () => mine === turn).then(
        (isAnswered) => {
          if (!isAnswered) again()
        },
        (cause: unknown) => {
          console.error("Whether kept documents may stay could not be asked", cause)
          again()
        },
      )
    }
    const tidy = async (mine: number) => {
      const before = await withoutCopy(gateway)
      if (before.length === 0 || mine !== turn) return
      wait(COPY_COMES_MS, () => {
        sweep(gateway, before).catch((cause: unknown) => {
          console.error("What has no copy here could not be deleted", cause)
        })
      })
    }
    const stop = linkOf(gateway).follow((from) => {
      const mine = next()
      if (from === undefined) return
      attempt(from, mine, FIRST_WAIT_MS)
      tidy(mine).catch((cause: unknown) => {
        console.error("What is kept here could not be read", cause)
      })
    })
    followed.set(gateway, () => {
      stop()
      next()
    })
  }

  const start = () => {
    Promise.all([docs.all(), copies.all()])
      .then((all) => all.flat().forEach(({ scope }) => follow(scope)))
      .catch((cause: unknown) => {
        console.error("What is kept here could not be read", cause)
      })
  }

  return {
    start,
    follow,
    stop: (gateway) => {
      followed.get(gateway)?.()
      followed.delete(gateway)
    },
  }
}
