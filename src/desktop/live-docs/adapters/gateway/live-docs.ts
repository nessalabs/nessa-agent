import type { Outboxes } from "@nessalabs/nessa-sync-web"
import type { KeptAt, Keeping } from "../../application/kept"
import type { DocName, KeptDoc, LiveDocs, Lost } from "../../application/ports"
import { typingLock } from "../crypto/typing-lock"
import { createCourier } from "./courier"
import { createForgetting, keepingFor } from "./forgetting"
import { gatewayDocLink, type DocLink, type DocsConnection } from "./doc-link"
import { createRechecks } from "./rechecks"
import { gatewayDocSession, sendWhatIsLeft } from "./doc-session"
import type { Standings } from "./standings"

const NAME_ID = "name"

const nameOfPlace = ({ scope, stream, key }: KeptAt) =>
  JSON.stringify([scope, stream, key])

function nameIn(plain: Uint8Array): DocName | undefined {
  try {
    return JSON.parse(new TextDecoder().decode(plain)) as DocName
  } catch {
    return undefined
  }
}

export interface LastingNames extends Standings {
  lasting(gatewayId: string): string
  current(name: string): string | undefined
}

export interface LiveDocsOptions {
  readonly client: (gatewayId: string) => Promise<DocsConnection>
  readonly gateways: LastingNames
  readonly after: (ms: number, run: () => void) => () => void
  readonly retryMs: number
  readonly merge: (updates: Uint8Array[]) => Promise<Uint8Array>
  readonly words: (updates: Uint8Array[]) => Promise<string>
  readonly outboxes: Outboxes
  readonly notSaved: (lost: Lost) => Promise<void>
  readonly keeping?: Keeping
  readonly now: () => number
}

export function gatewayLiveDocs({
  client,
  gateways,
  after,
  retryMs,
  merge,
  words,
  outboxes,
  notSaved,
  keeping: onDisk,
  now,
}: LiveDocsOptions): LiveDocs {
  const links = new Map<string, DocLink>()
  const linkOf = (name: string) => {
    const held = links.get(name)
    if (held) return held
    const made = gatewayDocLink({
      connected: async () => {
        const gatewayId = gateways.current(name)
        if (gatewayId === undefined) throw new Error("This gateway is not set up here")
        return client(gatewayId)
      },
      isRemoved: () => gateways.current(name) === undefined,
      after,
      retryMs,
    })
    links.set(name, made)
    return made
  }
  const partsOf = (name: string, artifactId: string) => ({
    place: { scope: name, stream: artifactId },
    link: linkOf(name),
    outbox: () => outboxes.open({ scope: name, stream: artifactId }),
    lockOf: typingLock,
    after,
    merge,
    words,
  })
  const courier = createCourier({
    left: () => outboxes.left(),
    knows: (name) => gateways.current(name) !== undefined,
    send: ({ scope, stream }) => sendWhatIsLeft({ ...partsOf(scope, stream), notSaved }),
    after,
  })
  courier.look()
  const isHere = (name: string) => gateways.standing(name) === "here"
  const keeping = onDisk && keepingFor(onDisk, isHere)
  const rechecks =
    keeping && createRechecks({ keeping, linkOf, lockOf: typingLock, after })
  const forgetting =
    keeping &&
    createForgetting({
      keeping,
      isGone: (name) => gateways.standing(name) === "gone",
      onForgetting: (name) => rechecks?.stop(name),
      after,
    })
  rechecks?.start()
  forgetting?.look()
  gateways.onStandings(() => forgetting?.look())
  const lockAt = async (name: string) => {
    const secret = await keeping?.keys.read(name)
    return secret && typingLock(secret)
  }
  return {
    keepName: async (key, about) => {
      const place = { scope: gateways.lasting(key.gatewayId), stream: key.artifactId }
      const lock = await lockAt(place.scope)
      if (lock === undefined || keeping === undefined) return
      const plain = new TextEncoder().encode(
        JSON.stringify({ ...about, openedAtMs: now() }),
      )
      const name = await lock.seal(plain, place, NAME_ID)
      await keeping.docs.add({ ...place, key: lock.key }, { name })
      rechecks?.follow(place.scope)
    },
    kept: async () => {
      if (keeping === undefined) return []
      const [records, copies] = await Promise.all([
        keeping.docs.all(),
        keeping.copies.all(),
      ])
      const held = new Set(copies.map(nameOfPlace))
      const found = records
        .filter((record) => held.has(nameOfPlace(record)))
        .map(async ({ scope, stream, key, name }): Promise<KeptDoc | undefined> => {
          if (!isHere(scope)) return undefined
          const gatewayId = gateways.current(scope)
          const lock = await lockAt(scope)
          if (gatewayId === undefined || lock?.key !== key || !name) return undefined
          const plain = await lock.open(name, { scope, stream }, NAME_ID)
          const about = plain && nameIn(plain)
          return about && { gatewayId, artifactId: stream, about }
        })
      return (await Promise.all(found)).filter((one) => one !== undefined)
    },
    session: (key, host) => {
      const name = gateways.lasting(key.gatewayId)
      const session = gatewayDocSession({
        ...partsOf(name, key.artifactId),
        ...(keeping && isHere(name) ? { keeping } : {}),
        notSaved: (lost) => host.notSaved(lost),
        notLive: () => host.notLive(),
      })
      return {
        open: (listener) => {
          courier.look()
          return session.open(listener)
        },
      }
    },
  }
}
