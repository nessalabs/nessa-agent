import type { ClientGroups, SessionPlace } from "@nessa/client/internal"
import type { ChatPlaces } from "../../application/ports"
import { isMoving, type ChatPlace } from "../../model/chat-place"

export const MOVING_POLL_MS = 2_000
export const THERE_POLL_MS = 5_000
export const RESTING_POLL_MS = 30_000

type Calls = {
  readonly machines: Pick<
    ClientGroups["machines"],
    "listSessionPlaces" | "moveSessionPlace"
  >
}

export function chatPlaces({
  connected,
  after,
  onAttention,
}: {
  readonly connected: () => Promise<Calls>
  readonly after: (ms: number, run: () => void) => () => void
  readonly onAttention: (run: () => void) => () => void
}): ChatPlaces {
  const listeners = new Set<(places: readonly ChatPlace[]) => void>()
  let held: readonly ChatPlace[] = []
  let reading: Promise<readonly ChatPlace[]> | undefined
  let again = false
  let answeredMoves = 0
  let stop = () => {}
  let unattend = () => {}
  const look = () => void read().catch(() => {})

  const next = () => {
    stop()
    if (listeners.size === 0) return
    const pause = held.some(isMoving)
      ? MOVING_POLL_MS
      : held.some(({ work }) => work === "there")
        ? THERE_POLL_MS
        : RESTING_POLL_MS
    stop = after(pause, look)
  }
  const hear = (places: readonly ChatPlace[]) => {
    if (JSON.stringify(places) === JSON.stringify(held)) return
    held = places
    for (const listener of [...listeners]) listener(held)
  }
  const listed = async () => {
    const { machines } = await connected()
    do {
      again = false
      const since = answeredMoves
      const { items, complete } = await machines.listSessionPlaces()
      if (since !== answeredMoves) {
        again = true
        continue
      }
      const places = items.map(placeFrom)
      const named = new Set(places.map((place) => place.sessionId))
      const unnamed = held.filter((place) => !named.has(place.sessionId))
      hear(complete ? places : [...places, ...unnamed])
    } while (again)
    return held
  }
  const read = () => {
    if (reading) {
      again = true
      return reading
    }
    reading = listed().finally(() => {
      reading = undefined
      next()
    })
    return reading
  }

  return {
    current: () => held,
    read,
    subscribe(listener) {
      listeners.add(listener)
      if (listeners.size === 1) {
        unattend = onAttention(look)
        next()
      }
      return () => {
        listeners.delete(listener)
        if (listeners.size > 0) return
        stop()
        unattend()
      }
    },
    async move(sessionId, boxId) {
      const { machines } = await connected()
      const { place, stays } = await machines.moveSessionPlace({ sessionId, boxId })
      answeredMoves += 1
      if (place)
        hear([...held.filter((each) => each.sessionId !== sessionId), placeFrom(place)])
      await read().catch(() => held)
      return stays
    },
  }
}

function placeFrom({
  sessionId,
  work,
  boxId,
  trouble,
  told,
  folderAsk,
}: SessionPlace): ChatPlace {
  return { sessionId, work, boxId, trouble, told, folderAsk }
}
