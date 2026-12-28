import type { ClientGroups, NessaCloudStatus } from "@nessa/client/internal"
import type { Handovers } from "../../application/ports"
import {
  signedOut,
  type Handover,
  type HandoverAsk,
  type HandoverAsks,
} from "../../model/handover"
import { followedList } from "./followed-list"

export const SETTLING_POLL_MS = 2_000
export const HANDED_POLL_MS = 10_000
export const RESTING_POLL_MS = 60_000
export const MORE_ASKS = "There are more. Answer some of these to see them"
export const UNREAD_ASKS = "The invitations can’t be read right now"
export const ASKS_POLL_MS = 60_000

type Calls = {
  readonly machines: Pick<
    ClientGroups["machines"],
    | "listHandovers"
    | "listHandoverAsks"
    | "startHandover"
    | "acceptHandover"
    | "declineHandover"
    | "endHandover"
  >
  readonly cloud: Pick<ClientGroups["cloud"], "getStatus">
}

type Machines = Calls["machines"]
type SaidHandover = Awaited<ReturnType<Machines["listHandovers"]>>["items"][number]
type SaidAsk = Awaited<ReturnType<Machines["listHandoverAsks"]>>["items"][number]

export interface HandoverWorld {
  readonly connected: () => Promise<Calls>
  readonly after: (ms: number, run: () => void) => () => void
  readonly onAttention: (run: () => void) => () => void
  readonly onChanged: (run: () => void) => () => void
  readonly isVisible: () => boolean
}

export interface FollowedHandovers extends Handovers {
  readonly asks: Handovers["asks"] & {
    signedInAs(status: NessaCloudStatus): void
  }
}

export function handovers(world: HandoverWorld): FollowedHandovers {
  const { connected } = world
  const { answered, current, read, subscribe } = followedList({
    ask: async () => {
      const { machines } = await connected()
      const { items, complete } = await machines.listHandovers()
      return { items: items.map(handoverFrom), complete }
    },
    pause: pauseFor,
    after: world.after,
    onAttention: (run) => bothOff(world.onAttention(run), world.onChanged(run)),
    keepsUnnamed: false,
  })
  const asks = followedAsks(world)
  return {
    current,
    read,
    subscribe,
    asks,
    async start(sessionId, username) {
      const { machines } = await connected()
      const { handover, stays } = await machines.startHandover({ sessionId, username })
      await answered(handover && handoverFrom(handover))
      return stays
    },
    async end(sessionId, wish) {
      const { machines } = await connected()
      const { handover, stays } = await machines.endHandover({ sessionId, wish })
      await answered(handover && handoverFrom(handover))
      return stays
    },
    async accept(invitationId, projectId) {
      const { machines } = await connected()
      const { handover, stays } = await machines.acceptHandover({
        invitationId,
        projectId,
      })
      await answered(handover && handoverFrom(handover))
      if (stays === null || handover !== null) asks.answered(invitationId)
      return { sessionId: handover?.sessionId ?? null, stays }
    },
    async decline(invitationId) {
      const { machines } = await connected()
      const { stays } = await machines.declineHandover({ invitationId })
      if (stays === null) asks.answered(invitationId)
      return stays
    },
  }
}

function bothOff(one: () => void, other: () => void): () => void {
  return () => {
    one()
    other()
  }
}

function pauseFor(held: readonly Handover[]): number {
  if (held.some(({ stage }) => stage === "returning" || stage === "arriving"))
    return SETTLING_POLL_MS
  return held.some(({ stage }) => stage !== "over") ? HANDED_POLL_MS : RESTING_POLL_MS
}

function followedAsks({
  connected,
  after,
  onAttention,
  onChanged,
  isVisible,
}: HandoverWorld): FollowedHandovers["asks"] & {
  answered(invitationId: string): void
} {
  let listener: ((asks: HandoverAsks) => void) | undefined
  let held: HandoverAsks = signedOut
  let account: string | null = null
  let looks = 0
  let isDue = true
  let stop = () => {}

  const wait = () => {
    stop()
    if (listener)
      stop = after(ASKS_POLL_MS, () => {
        isDue = true
        attend()
      })
  }
  const hear = (heard: HandoverAsks) => {
    if (JSON.stringify(heard) === JSON.stringify(held)) return
    held = heard
    listener?.(held)
  }
  const belongTo = (now: string | null) => {
    if (now === account) return
    account = now
    hear(signedOut)
  }
  const look = async () => {
    const mine = ++looks
    isDue = false
    try {
      const { cloud, machines } = await connected()
      const status = await cloud.getStatus()
      if (mine !== looks) return
      belongTo(accountOf(status))
      if (account === null) {
        hear(signedOut)
        return
      }
      const { items, complete, trouble } = await machines.listHandoverAsks()
      if (mine !== looks) return
      hear({
        isSignedIn: true,
        items: trouble === null ? items.map(askFrom) : held.items,
        trouble: trouble ?? (complete ? null : MORE_ASKS),
      })
    } catch (error) {
      console.warn("Reading who hands a chat over failed", error)
      if (mine !== looks) return
      isDue = true
      hear({ ...held, trouble: UNREAD_ASKS })
    } finally {
      if (mine === looks) wait()
    }
  }
  const attend = () => {
    if (!isVisible()) return
    if (isDue || !held.isSignedIn) void look()
  }

  return {
    look,
    signedInAs(status) {
      if (accountOf(status) === account) return
      belongTo(accountOf(status))
      void look()
    },
    answered(invitationId) {
      const items = held.items.filter((ask) => ask.invitationId !== invitationId)
      hear({ ...held, items })
      void look()
    },
    follow(heard) {
      listener = heard
      const unattend = bothOff(
        onAttention(attend),
        onChanged(() => {
          isDue = true
          attend()
        }),
      )
      attend()
      return () => {
        listener = undefined
        isDue = true
        stop()
        unattend()
      }
    },
  }
}

function accountOf(status: NessaCloudStatus): string | null {
  return status.state === "connected" ? (status.account?.account ?? "") : null
}

function handoverFrom({
  sessionId,
  side,
  stage,
  username,
  trouble,
  told,
}: SaidHandover): Handover {
  return { sessionId, side, stage, username, trouble, told }
}

function askFrom({
  invitationId,
  username,
  title,
  bytes,
  askedAtMs,
}: SaidAsk): HandoverAsk {
  return { invitationId, username, title, bytes, askedAtMs }
}
