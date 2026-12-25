import type { Copy, Lock, Place, Shown } from "@nessalabs/nessa-sync-web"
import type { Keeping } from "../../application/kept"
import type { Remembered } from "../../model/delivery"
import type { GatewayDocs } from "./gateway-docs"

export const UNUSED_NUMBERS = 4
const NO_WRITER = 0

export interface KeptCopy extends Pick<Copy, "look" | "heard" | "arrived"> {
  remembered(): Promise<Remembered | undefined>
  letIn(
    shown: Shown,
    whole: Uint8Array,
    given: { canWrite: boolean; startsOver: boolean; from: GatewayDocs },
  ): void
  joined(): void
  mayWrite(canWrite: boolean): void
  typed(): void
  onStale(listener: () => void): void
  shutOut(): void
  close(): void
}

export async function keptCopy(
  { copies, docs, merge }: Keeping,
  place: Place,
  lock: Lock,
): Promise<KeptCopy> {
  const at = { ...place, key: lock.key }
  const together = await merge()
  const copy = copies.open(place, lock, together)
  let unused: number | undefined
  let isOver = false
  const later = (what: string, run: Promise<unknown>) => {
    run.catch((cause: unknown) => console.error(what, cause))
  }

  const putBack = () => {
    if (unused === undefined) return
    const numbers = [unused]
    unused = undefined
    later("An unused writer number could not be put back", docs.update(at, { numbers }))
  }

  const fill = async (from: GatewayDocs, canWrite: boolean) => {
    const record = await docs.add(at, { canWrite })
    if (record === undefined) return
    const missing = canWrite ? UNUSED_NUMBERS - record.numbers.length : 0
    if (missing <= 0 || isOver) return
    const { writers } = await from.keep(place.stream, missing)
    if (!isOver) await docs.update(at, { numbers: writers })
  }

  return {
    look: () => copy.look(),
    heard: (bytes) => copy.heard(bytes),
    arrived: (changes) => copy.arrived(changes),
    remembered: async () => {
      const { pieces, unsent } = await copy.look()
      if (pieces === undefined || pieces.length === 0) return undefined
      const taken = await docs.takeNumber(at)
      unused = taken.number
      return {
        writer: unused ?? NO_WRITER,
        canWrite: taken.canWrite && unused !== undefined,
        state: together([...pieces, ...unsent.map(({ bytes }) => bytes)]),
      }
    },
    letIn: (shown, whole, { canWrite, startsOver, from }) => {
      copy.letIn(shown, whole, { startsOver })
      later("What typing offline needs could not be kept", fill(from, canWrite))
    },
    joined: putBack,
    mayWrite: (canWrite) => {
      later(
        "Whether a document may be written was not kept",
        docs.update(at, { canWrite }),
      )
    },
    typed: () => {
      unused = undefined
    },
    onStale: (listener) => {
      copy.onChange(() => {
        if (copy.view().isStale) listener()
      })
    },
    shutOut: () => {
      isOver = true
      later("A refused document could not be deleted here", copy.shutOut())
      later("A refused document's name could not be deleted here", docs.drop(at))
      later("A refused document could not be closed", copy.close())
    },
    close: () => {
      isOver = true
      putBack()
      later("The last of a document could not be kept", copy.close())
    },
  }
}
