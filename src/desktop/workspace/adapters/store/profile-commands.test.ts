import { describe, expect, it } from "vitest"
import type { ChatProfiles } from "../../model/team-chat-profile"
import { fakeSource, ready, settle, summary, testIndex } from "../../testing"
import {
  chooseAccess,
  newSession,
  openSession,
  pickProfile,
  readChatProfiles,
  resendMessage,
  sendMessage,
} from "./commands"
import { workspaceActions } from "./slice"

const reviewer = {
  id: "pf_one",
  name: "Reviewer",
  agent: "claude",
  model: "opus",
  access: "ask",
} as const
const builder = {
  id: "pf_two",
  name: "Builder",
  agent: "codex",
  model: "gpt-5",
  access: "auto",
} as const

function teamSource(answers: (() => Promise<ChatProfiles>)[]) {
  const base = testIndex()
  const source = fakeSource({
    ...base,
    channels: [
      ...base.channels,
      {
        id: "team",
        name: "team",
        sectionId: "labs",
        private: false,
        topic: "",
        owner: { kind: "group", id: "g_team" },
      },
    ],
    sessions: [...base.sessions, summary("t", "team", 500)],
  })
  const asked: unknown[][] = []
  return Object.assign(source, {
    asked,
    profiles: (sessionId: string, channelId?: string) => {
      asked.push([sessionId, channelId])
      const next = answers.shift()
      return next ? next() : Promise.reject(new Error("no answer"))
    },
  })
}

const sentWith = (source: ReturnType<typeof teamSource>) =>
  source.calls
    .filter((call) => call[0] === "send")
    .map((call) => (call[1] as { profileId?: string }).profileId)

describe("team chat profiles in the store", () => {
  it("sends a team chat's only profile with its turn", async () => {
    const source = teamSource([async () => ({ profiles: [reviewer] })])
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "t", text: "Go" }))
    await settle()
    expect(sentWith(source)).toEqual(["pf_one"])
    expect(source.calls.find((call) => call[0] === "send")?.[1]).toMatchObject({
      profileIfUnbound: true,
      profileRequestId: expect.any(String),
    })
  })

  it("refreshes the binding after the gateway skips an implicit default", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer] }),
      async () => ({ profiles: [reviewer, builder], bound: builder.id }),
    ])
    source.send = async (message) => {
      expect(message.profileIfUnbound).toBe(true)
      message.onProfileBindingResult?.(false)
    }
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "t", text: "Go" }))
    await settle()
    expect(source.asked.at(-1)).toEqual(["t", undefined])
    expect(store.getState().workspace.chatProfiles.t).toMatchObject({
      value: { bound: builder.id },
    })
  })

  it("sends the picked profile over the bound one", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder], bound: "pf_one" }),
    ])
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    store.dispatch(pickProfile({ sessionId: "t", profileId: "pf_two" }))
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "t", text: "Go" }))
    await settle()
    expect(sentWith(source)).toEqual(["pf_two"])
    expect(source.calls.find((call) => call[0] === "send")?.[1]).toMatchObject({
      profileIfUnbound: false,
    })
  })

  it("sends a chat the last read shows bound as it is, so a teammate's change stands", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder], bound: "pf_one" }),
    ])
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "t", text: "Go" }))
    await settle()
    expect(sentWith(source)).toEqual([undefined])
  })

  it("takes a bind the gateway took as the chat's binding and lets the pick go", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder] }),
      async () => ({ profiles: [reviewer, builder], bound: builder.id }),
    ])
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    store.dispatch(pickProfile({ sessionId: "t", profileId: "pf_two" }))
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "t", text: "One" }),
    )
    await settle()
    const workspace = store.getState().workspace
    expect(workspace.profilePicks.t).toBeUndefined()
    expect(workspace.chatProfiles.t).toMatchObject({ value: { bound: "pf_two" } })
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "t", text: "Two" }),
    )
    await settle()
    expect(sentWith(source)).toEqual(["pf_two", undefined])
  })

  it("takes a bind the gateway took even when the turn after it fails", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder] }),
      async () => ({ profiles: [reviewer, builder], bound: builder.id }),
    ])
    const send = source.send
    source.send = (message) => {
      message.onProfileBindingResult?.(true)
      return Promise.reject(new Error("lost"))
    }
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    store.dispatch(pickProfile({ sessionId: "t", profileId: "pf_two" }))
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "t", text: "One" }),
    )
    await settle()
    source.send = send
    const workspace = store.getState().workspace
    expect(workspace.profilePicks.t).toBeUndefined()
    expect(workspace.chatProfiles.t).toMatchObject({ value: { bound: "pf_two" } })
  })

  it.each(["Retry", "Send"])(
    "%s after a lost binding reply refreshes the original picker request",
    async (action) => {
      const source = teamSource([
        async () => ({ profiles: [reviewer, builder] }),
        async () => ({ profiles: [reviewer, builder], bound: builder.id }),
      ])
      const requests: (string | undefined)[] = []
      source.send = async (message) => {
        requests.push(message.profileRequestId)
        if (requests.length === 1) throw new Error("binding reply lost")
        message.onProfileBindingResult?.(true)
      }
      const { store } = await ready(source)
      store.dispatch(openSession({ sessionId: "t" }))
      await store.dispatch(readChatProfiles("t"))
      store.dispatch(pickProfile({ sessionId: "t", profileId: reviewer.id }))
      const send = {
        initiator: "person" as const,
        sessionId: "t",
        messageId: "lost-reply",
      }
      await store.dispatch(sendMessage({ ...send, text: "Go" }))
      if (action === "Retry") await store.dispatch(resendMessage(send))
      else
        await store.dispatch(
          sendMessage({ sessionId: "t", initiator: "person", text: "New message" }),
        )
      await settle()
      expect(requests).toEqual([expect.any(String), requests[0]])
      expect(store.getState().workspace.profilePicks.t).toBeUndefined()
      expect(store.getState().workspace.chatProfiles.t).toMatchObject({
        value: { bound: builder.id },
      })
      store.dispatch(pickProfile({ sessionId: "t", profileId: reviewer.id }))
      await store.dispatch(
        sendMessage({ initiator: "person", sessionId: "t", text: "Again" }),
      )
      expect(requests).toHaveLength(3)
      expect(requests[2]).toEqual(expect.any(String))
      expect(requests[2]).not.toBe(requests[0])
    },
  )

  it("binds a pick again when the bind's answer was lost, and a pick of the bound profile", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder], bound: "pf_one" }),
    ])
    const send = source.send
    source.send = () => Promise.reject(new Error("lost"))
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    store.dispatch(pickProfile({ sessionId: "t", profileId: "pf_two" }))
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "t", text: "One" }),
    )
    await settle()
    source.send = send
    expect(store.getState().workspace.profilePicks.t?.profileId).toBe("pf_two")
    store.dispatch(pickProfile({ sessionId: "t", profileId: "pf_one" }))
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "t", text: "Two" }),
    )
    await settle()
    expect(sentWith(source).at(-1)).toBe("pf_one")
  })

  it("keeps the last good read and the pick when a read fails", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder], bound: "pf_one" }),
      () => Promise.reject(new Error("down")),
    ])
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    store.dispatch(pickProfile({ sessionId: "t", profileId: "pf_two" }))
    await store.dispatch(readChatProfiles("t"))
    expect(store.getState().workspace.chatProfiles.t).toMatchObject({
      kind: "read",
      value: { bound: "pf_one" },
    })
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "t", text: "Go" }))
    await settle()
    expect(sentWith(source)).toEqual(["pf_two"])
  })

  it("starts a new team chat on its profile's agent and model", async () => {
    const source = teamSource([async () => ({ profiles: [builder] })])
    const { store } = await ready(source)
    const draftId = store.dispatch(newSession({ channelId: "team" }))
    if (!draftId) throw new Error("no draft")
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Go" }),
    )
    await settle()
    const sent = source.calls.find((call) => call[0] === "send")?.[1]
    expect(sent).toMatchObject({
      profileId: "pf_two",
      model: { provider: "openai", modelId: "gpt-5" },
      start: { channelId: "team", access: "auto" },
    })
  })

  it("starts a new team chat on its profile when a newer read takes over the first", async () => {
    let answerFirst: (value: ChatProfiles) => void = () => {}
    let answerSecond: (value: ChatProfiles) => void = () => {}
    const source = teamSource([
      () => new Promise<ChatProfiles>((resolve) => (answerFirst = resolve)),
      () => new Promise<ChatProfiles>((resolve) => (answerSecond = resolve)),
    ])
    const { store } = await ready(source)
    const draftId = store.dispatch(newSession({ channelId: "team" }))
    if (!draftId) throw new Error("no draft")
    const sending = store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Go" }),
    )
    await settle()
    const newer = store.dispatch(readChatProfiles(draftId))
    answerFirst({ profiles: [reviewer] })
    await settle()
    expect(source.calls.some((call) => call[0] === "send")).toBe(false)
    answerSecond({ profiles: [builder] })
    await newer
    await sending
    await settle()
    const sent = source.calls.find((call) => call[0] === "send")?.[1]
    expect(sent).toMatchObject({
      profileId: "pf_two",
      model: { provider: "openai", modelId: "gpt-5" },
    })
  })

  it("never starts a new team chat without a profile to start on", async () => {
    const source = teamSource([async () => ({ profiles: [reviewer, builder] })])
    const { store } = await ready(source)
    const draftId = store.dispatch(newSession({ channelId: "team" }))
    if (!draftId) throw new Error("no draft")
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Go" }),
    )
    await settle()
    expect(source.calls.some((call) => call[0] === "send")).toBe(false)
  })

  it("starts a new team chat at its profile's access over a held choice", async () => {
    const source = teamSource([async () => ({ profiles: [builder] })])
    const { store } = await ready(source)
    const draftId = store.dispatch(newSession({ channelId: "team" }))
    if (!draftId) throw new Error("no draft")
    await store.dispatch(
      chooseAccess({ sessionId: draftId, mode: "full", initiator: "person" }),
    )
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: draftId, text: "Go" }),
    )
    await settle()
    const sent = source.calls.find((call) => call[0] === "send")?.[1]
    expect(sent).toMatchObject({ start: { access: "auto" } })
    expect(store.getState().workspace.accessChoices[draftId]).toBeUndefined()
  })

  it("keeps a binding the window made when a later read goes by channel", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder] }),
      async () => ({ profiles: [reviewer, builder], bound: builder.id }),
    ])
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    store.dispatch(pickProfile({ sessionId: "t", profileId: "pf_two" }))
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "t", text: "One" }),
    )
    await settle()
    store.dispatch(workspaceActions.chatProfilesAsked({ sessionId: "t", token: "late" }))
    store.dispatch(
      workspaceActions.chatProfilesAnswered({
        sessionId: "t",
        token: "late",
        read: { kind: "read", value: { profiles: [reviewer, builder] } },
        byChannel: true,
      }),
    )
    expect(store.getState().workspace.chatProfiles.t).toMatchObject({
      value: { bound: "pf_two" },
    })
  })

  it("leaves the binding unconfirmed when refresh fails after a reply", async () => {
    const source = teamSource([
      async () => ({ profiles: [reviewer, builder], bound: reviewer.id }),
      async () => {
        throw new Error("binding refresh failed")
      },
    ])
    const { store } = await ready(source)
    store.dispatch(openSession({ sessionId: "t" }))
    await store.dispatch(readChatProfiles("t"))
    store.dispatch(pickProfile({ sessionId: "t", profileId: builder.id }))
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "t", text: "Go" }))
    await settle()
    expect(store.getState().workspace.profilePicks.t).toBeUndefined()
    expect(store.getState().workspace.chatProfiles.t).toMatchObject({ kind: "failed" })
    await store.dispatch(
      sendMessage({ initiator: "person", sessionId: "t", text: "Again" }),
    )
    expect(sentWith(source)).toEqual([builder.id, undefined])
  })

  it("keeps reading by conversation when an unpublished chat's binding refresh fails", async () => {
    const source = teamSource([])
    const { store } = await ready(source)
    const draftId = store.dispatch(newSession({ channelId: "team" }))
    if (!draftId) throw new Error("no draft")
    store.dispatch(
      workspaceActions.profileBindingAnswered({ sessionId: draftId, requestId: "bind" }),
    )
    await store.dispatch(readChatProfiles(draftId, true))
    await store.dispatch(readChatProfiles(draftId))
    expect(source.asked.slice(-2)).toEqual([
      [draftId, undefined],
      [draftId, undefined],
    ])
  })

  it("keeps a conversation read in flight when a draft asks by channel", async () => {
    const source = teamSource([])
    const { store } = await ready(source)
    const draftId = store.dispatch(newSession({ channelId: "team" }))
    if (!draftId) throw new Error("no draft")
    let resolveBinding: (value: ChatProfiles) => void = () => {}
    source.profiles = (sessionId, channelId) => {
      source.asked.push([sessionId, channelId])
      return new Promise((resolve) => {
        resolveBinding = resolve
      })
    }
    const conversationRead = store.dispatch(readChatProfiles(draftId, true))
    const channelRead = store.dispatch(readChatProfiles(draftId))
    expect(source.asked.at(-1)).toEqual([draftId, undefined])
    resolveBinding({ profiles: [reviewer, builder], bound: builder.id })
    await Promise.all([conversationRead, channelRead])
    expect(store.getState().workspace.chatProfiles[draftId]).toMatchObject({
      value: { bound: builder.id },
    })
  })

  it("keeps the newer read when an older one answers last", async () => {
    let answerOld: (value: ChatProfiles) => void = () => {}
    const source = teamSource([
      () => new Promise<ChatProfiles>((resolve) => (answerOld = resolve)),
      async () => ({ profiles: [builder] }),
    ])
    const { store } = await ready(source)
    const older = store.dispatch(readChatProfiles("t"))
    await store.dispatch(readChatProfiles("t"))
    answerOld({ profiles: [reviewer] })
    await older
    expect(store.getState().workspace.chatProfiles.t).toEqual({
      kind: "read",
      value: { profiles: [builder] },
    })
  })

  it("reads nothing and sends no profile for a chat outside a team", async () => {
    const source = teamSource([async () => ({ profiles: [reviewer] })])
    const { store } = await ready(source)
    await store.dispatch(readChatProfiles("a"))
    await store.dispatch(sendMessage({ initiator: "person", sessionId: "a", text: "Go" }))
    await settle()
    expect(source.asked).toEqual([])
    expect(sentWith(source)).toEqual([undefined])
  })
})
