import { DocErrorCode, NessaDocError, type DocsApi } from "@nessa/client"
import type { Lock } from "@nessalabs/nessa-sync-web"
import type { KeptAt, Keeping } from "../../application/kept"
import type { DocLink } from "./doc-link"
import { UNUSED_NUMBERS } from "./kept-copy"

export interface Rechecks {
  start(): void
  follow(gateway: string): void
  forget(gateway: string): void
}

export function createRechecks({
  keeping: { keys, docs, copies },
  linkOf,
  lockOf,
}: {
  keeping: Keeping
  linkOf: (gateway: string) => DocLink
  lockOf: (secret: Uint8Array) => Promise<Lock>
}): Rechecks {
  const followed = new Map<string, () => void>()

  const everything = async (): Promise<readonly KeptAt[]> => {
    const all = [...(await docs.all()), ...(await copies.all())]
    const named = all.map(({ scope, stream, key }) => ({ scope, stream, key }))
    return [...new Map(named.map((one) => [JSON.stringify(one), one])).values()]
  }

  const drop = async (at: KeptAt) => {
    await Promise.all([copies.drop(at, at.key), docs.drop(at)])
  }

  const ask = async (gateway: string, from: DocsApi, isCurrent: () => boolean) => {
    const secret = await from.personKey()
    await keys.keep(gateway, secret)
    const { key } = await lockOf(secret)
    const theirs = (await everything()).filter(
      (at) => at.scope === gateway && at.key === key,
    )
    const numbers = new Map(
      (await docs.all()).map((one) => [
        JSON.stringify([one.scope, one.stream, one.key]),
        one.numbers.length,
      ]),
    )
    for (const at of theirs) {
      if (!isCurrent()) return
      const has = numbers.get(JSON.stringify([at.scope, at.stream, at.key])) ?? 0
      try {
        const missing = Math.max(0, UNUSED_NUMBERS - has)
        const { canWrite, writers } = await from.keep(at.stream, missing)
        if (!isCurrent()) return
        await docs.add(at, { canWrite, numbers: writers })
      } catch (cause) {
        if (isRefused(cause) && isCurrent()) await drop(at)
        else if (!(cause instanceof NessaDocError)) throw cause
      }
    }
  }

  const follow = (gateway: string) => {
    if (followed.has(gateway)) return
    let turn = 0
    const stop = linkOf(gateway).follow((from) => {
      turn += 1
      const mine = turn
      if (from === undefined) return
      ask(gateway, from, () => mine === turn).catch((cause: unknown) => {
        console.error("Whether kept documents may stay could not be asked", cause)
      })
    })
    followed.set(gateway, stop)
  }

  const start = () => {
    everything()
      .then((all) => all.forEach(({ scope }) => follow(scope)))
      .catch((cause: unknown) => {
        console.error("What is kept here could not be read", cause)
      })
  }

  return {
    start,
    follow,
    forget: (gateway) => {
      followed.get(gateway)?.()
      followed.delete(gateway)
      const forgotten = async () => {
        await keys.forget(gateway)
        const all = await everything()
        await Promise.all(all.filter(({ scope }) => scope === gateway).map(drop))
      }
      forgotten().catch((cause: unknown) => {
        console.error("What was kept of a removed gateway could not be deleted", cause)
      })
    },
  }
}

function isRefused(cause: unknown): boolean {
  return cause instanceof NessaDocError && cause.refusal === DocErrorCode.ArtifactNotFound
}
