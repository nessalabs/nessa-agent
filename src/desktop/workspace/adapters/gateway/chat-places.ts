import type { ClientGroups, SessionPlace } from "@nessa/client/internal"
import type { ChatPlaces } from "../../application/ports"
import { isMoving, type ChatPlace } from "../../model/chat-place"
import { followedList } from "./followed-list"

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
  const { answered, ...list } = followedList({
    ask: async () => {
      const { machines } = await connected()
      const { items, complete } = await machines.listSessionPlaces()
      return { items: items.map(placeFrom), complete }
    },
    pause: (held) =>
      held.some(isMoving)
        ? MOVING_POLL_MS
        : held.some(({ work }) => work === "there")
          ? THERE_POLL_MS
          : RESTING_POLL_MS,
    after,
    onAttention,
    keepsUnnamed: true,
  })
  return {
    ...list,
    async move(sessionId, boxId) {
      const { machines } = await connected()
      const { place, stays } = await machines.moveSessionPlace({ sessionId, boxId })
      await answered(place && placeFrom(place))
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
