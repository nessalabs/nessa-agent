import type { Handovers } from "../../application/ports"
import type { Handover, HandoverAsk, HandoverAsks } from "../../model/handover"

export const sampleHandedChat = "frost"
const secondChat = "trace-ids"

const quiet = { trouble: null, told: null } as const

function given(stage: Handover["stage"], said: Partial<Handover> = {}): Handover {
  return {
    sessionId: sampleHandedChat,
    side: "given",
    stage,
    username: "alex",
    ...quiet,
    ...said,
  }
}

function received(stage: Handover["stage"], said: Partial<Handover> = {}): Handover {
  return { ...given(stage, said), side: "received", username: "saurav" }
}

interface Scene {
  readonly chats: readonly Handover[]
  readonly asks?: readonly Omit<HandoverAsk, "askedAtMs">[]
  readonly trouble?: string
}

const waiting: NonNullable<Scene["asks"]> = [
  {
    invitationId: "sample-invitation-1",
    username: "maya",
    title: "Trim the onboarding checklist",
    bytes: 2_310_000,
  },
  {
    invitationId: "sample-invitation-2",
    username: "saurav",
    title: null,
    bytes: 184_000,
  },
]

const scenes: Readonly<Record<string, Scene>> = {
  ready: { chats: [] },
  asked: { chats: [given("asked")] },
  theirs: { chats: [given("theirs")] },
  returning: { chats: [given("returning")] },
  stuck: {
    chats: [
      given("returning", {
        told: "alex’s copy could not be opened. Take it back to go on without it",
      }),
    ],
  },
  offline: { chats: [given("theirs", { trouble: "Nessa Cloud can’t be reached" })] },
  arriving: { chats: [received("arriving")] },
  here: { chats: [received("here")] },
  "going-back": { chats: [received("returning")] },
  over: { chats: [received("over")] },
  "taken-back": { chats: [received("over", { told: "saurav took this chat back" })] },
  invitations: {
    chats: [
      given("theirs"),
      { ...given("asked"), sessionId: secondChat, username: "maya" },
      { ...received("arriving"), sessionId: "sample-arriving" },
    ],
    asks: waiting,
  },
  trouble: { chats: [], asks: waiting, trouble: "Nessa Cloud can’t be reached" },
}

export function sampleHandovers(
  search: string,
): ((timers: { readonly now: () => number }) => Handovers) | undefined {
  const name = new URLSearchParams(search).get("handover")
  if (name === null) return undefined
  if (!Object.hasOwn(scenes, name))
    throw new Error(
      `No sample is named handover=${name}. Pick one of: ${Object.keys(scenes).join(", ")}`,
    )
  return ({ now }) => played(scenes[name], now())
}

function played(scene: Scene, startedAt: number): Handovers {
  let chats = scene.chats
  let asks: HandoverAsks = {
    isSignedIn: true,
    items: (scene.asks ?? []).map((ask, at) => ({
      ...ask,
      askedAtMs: startedAt - (at * 26 + 1) * 300_000,
    })),
    trouble: scene.trouble ?? null,
  }
  const chatsHeard = new Set<(chats: readonly Handover[]) => void>()
  const asksHeard = new Set<(asks: HandoverAsks) => void>()
  const hold = (next: readonly Handover[]) => {
    chats = next
    for (const tell of chatsHeard) tell(chats)
  }
  const answered = (invitationId: string) => {
    asks = {
      ...asks,
      items: asks.items.filter((ask) => ask.invitationId !== invitationId),
    }
    for (const tell of asksHeard) tell(asks)
  }
  return {
    current: () => chats,
    read: async () => {
      hold(chats)
      return chats
    },
    subscribe: (listener) => {
      chatsHeard.add(listener)
      return () => chatsHeard.delete(listener)
    },
    asks: {
      look: async () => {},
      follow: (listener) => {
        asksHeard.add(listener)
        listener(asks)
        return () => asksHeard.delete(listener)
      },
    },
    start: async (sessionId, username) => {
      if (username === "cyd") return "nobody on Nessa is called cyd"
      hold([...chats, { ...given("asked"), sessionId, username }])
      return null
    },
    end: async (sessionId, wish) => {
      hold(
        wish === "hand_back"
          ? chats.map((each) =>
              each.sessionId === sessionId ? { ...each, stage: "returning" } : each,
            )
          : chats.filter((each) => each.sessionId !== sessionId),
      )
      return null
    },
    accept: async (invitationId) => {
      const ask = asks.items.find((each) => each.invitationId === invitationId)
      if (!ask) return { sessionId: null, stays: "that chat is no longer offered" }
      answered(invitationId)
      hold([
        ...chats,
        {
          ...received("arriving"),
          sessionId: `sample-${invitationId}`,
          username: ask.username,
        },
      ])
      return { sessionId: `sample-${invitationId}`, stays: null }
    },
    decline: async (invitationId) => {
      answered(invitationId)
      return null
    },
  }
}
