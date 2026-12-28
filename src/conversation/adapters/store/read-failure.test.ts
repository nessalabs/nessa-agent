import { answeringClient, losing } from "@nessa/client/testing"
import { AttachmentResource } from "./slice"
import {
  SessionErrorCode,
  Refusal,
  following,
  type SessionViewFollowed,
  type FollowOptions,
} from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import {
  FakeFollowGateway,
  FakeFollowTiming,
} from "../../../../packages/nessa-client/src/ports/follow-link-fake"
import { makeStore } from "../../../store"
import { createDependencies } from "../../../composition/dependencies"
import type { ConversationView } from "../../application/view"
import {
  ConversationReadFailedError,
  type ConversationFollower,
} from "../../application/ports"
import { textContent, type MessageContent } from "../../model"
import { conversationNotice } from "../../ui/notification"
import { gatewayEffects, type ChatConnection } from "../gateway/effects"
import { scenarioEffects } from "../scenario/effects"
import {
  attachFiles,
  bindConversation,
  controlConversation,
  followConversation,
  sendDraft,
  setDraft,
  unfollowConversation,
} from "./slice"

const refusal = (code: string, message: string) =>
  new Refusal("sessions.followView", code, "no", { message, listed: true })

const view = (conversationId: string): ConversationView => ({
  sessionId: conversationId,
  artifacts: [],
  notes: [],
  agent: "claude",
  model: "claude-sonnet-5",
  approvalMode: "ask",
  approvalModes: [
    { id: "ask", name: "Provider asks", description: "Provider asks where required." },
  ],
  title: null,
  revision: "1",
  messages: [],
  pending: [],
  reviewsWaiting: [],
  questionsWaiting: [],
  permissions: [],
  questions: [],
  tools: [],
  capabilities: {
    queue: true,
    steer: true,
    resume: true,
    permissions: true,
    imageInput: false,
    agentFeatures: {
      permissionDenial: "unknown",
      nativeHookSuppression: "unknown",
      nativeHooks: "off",
      compactionReporting: "unsupported_not_implemented",
      modelSwitchReporting: "unsupported_not_implemented",
      permissionDeferral: "unsupported_not_implemented",
      elicitationForwarding: "unknown",
      preToolPolicy: "unsupported_not_implemented",
      policyEndTurn: "unsupported",
      policyCloseSession: "unsupported",
      incomingElicitation: "unsupported",
    },
  },
  lifecycle: { phase: "attached" },
  truncated: false,
  queueComplete: true,
  transcriptState: "complete",
  unreadable: [],
  unreadableTruncated: false,
})

const viewing = (read: () => Promise<ConversationView>) => ({
  followView(_conversationId: string, options?: FollowOptions) {
    const link = new FakeFollowGateway<SessionViewFollowed, unknown>()
    link.whenOpened = () =>
      void read().then(
        (view) => {
          const cursor = { incarnation: "i", position: view.revision }
          link.tell({
            whole: true,
            change: { cursor, view: view as unknown as SessionViewFollowed["view"] },
          })
        },
        (refusal: unknown) => link.end({ again: false, refusal }),
      )
    return following(link, new FakeFollowTiming(), options)
  },
})

const never = () => new Promise<void>(() => {})

function reading(read: () => Promise<ConversationView>) {
  const client = { sessions: viewing(read) } as unknown as ChatConnection
  const store = makeStore(
    createDependencies({
      conversation: gatewayEffects(
        () => client,
        never,
        () => 0,
      ),
    }),
  )
  store.dispatch(
    bindConversation({ id: "c0", serverId: "00000000-0000-4000-8000-000000000001" }),
  )
  return store
}

async function refreshed(cause: unknown) {
  const store = reading(() => Promise.reject(cause))
  await store.dispatch(followConversation("c0"))
  return store.getState().conversation.conversations[0]!
}

it.each([false, true])(
  "keeps a bound unavailable draft before any admission and resumes after a valid follow (steering=%s)",
  async (steering) => {
    const effects = scenarioEffects("echo")
    await effects.create("00000000-0000-4000-8000-000000000001")
    const create = vi.fn(effects.create)
    const send = vi.fn(effects.submit)
    const followers: ConversationFollower[] = []
    let unavailable = false
    const store = makeStore(
      createDependencies({
        canChoosePaths: true,
        conversation: {
          ...effects,
          create,
          submit: send,
          follow(id, follower) {
            followers.push(follower)
            return effects.follow(id, {
              view(view) {
                if (unavailable)
                  follower.failed(
                    "unavailable",
                    new ConversationReadFailedError("unavailable"),
                  )
                else follower.view(view)
              },
              failed: follower.failed,
            })
          },
        },
      }),
    )
    store.dispatch(
      bindConversation({ id: "c0", serverId: "00000000-0000-4000-8000-000000000001" }),
    )
    await store.dispatch(followConversation("c0"))
    const draft: MessageContent = [
      ...textContent("Keep this draft"),
      {
        type: "file",
        placementId: "notes",
        upload: { status: "not-started" },
        resource: AttachmentResource.create({
          name: "notes.txt",
          mimeType: "text/plain",
          size: 1,
          previewUrl: "blob:notes",
          path: "/tmp/notes.txt",
        }),
      },
    ]
    store.dispatch(
      attachFiles({
        conversationId: "c0",
        files: draft.filter((part) => part.type === "file").map((file) => file.resource),
      }),
    )
    store.dispatch(setDraft({ id: "c0", draft }))
    unavailable = true
    followers
      .at(-1)!
      .failed("unavailable", new ConversationReadFailedError("unavailable"))
    const before = store.getState().conversation.conversations[0]!
    expect(before.readError).toBe("unavailable")
    try {
      const declined = await store.dispatch(
        sendDraft({ id: "c0", content: before.draft, connected: true, steering }),
      )
      expect({
        create: create.mock.calls.length,
        submit: send.mock.calls.length,
        steer: 0,
      }).toEqual({ create: 0, submit: 0, steer: 0 })
      expect(declined.meta.requestStatus).toBe("rejected")
      expect(declined.payload).toEqual({ kind: "view-unavailable" })
      const retained = store.getState().conversation.conversations[0]!
      expect(retained.draft).toBe(before.draft)
      expect(retained.remote).toBe(before.remote)
      expect(retained.serverConversationId).toBe(before.serverConversationId)
      expect(retained.selection).toBe(before.selection)
      expect(retained.turns).toBe(before.turns)
      expect(retained.phase).toBe(before.phase)
      expect(followers).toHaveLength(2)

      unavailable = false
      await store.dispatch(followConversation("c0"))
      expect(store.getState().conversation.conversations[0]!.readError).toBeUndefined()
      const accepted = await store.dispatch(
        sendDraft({ id: "c0", content: before.draft, connected: true, steering }),
      )
      expect(accepted.meta.requestStatus).toBe("fulfilled")
      expect(create).toHaveBeenCalledTimes(1)
      expect(send).toHaveBeenCalledTimes(1)
      expect(send.mock.calls[0]![0].mode).toBe(steering ? "steering" : "queued")
      expect(send.mock.calls[0]![0]).toMatchObject({
        sessionId: "00000000-0000-4000-8000-000000000001",
        text: "Keep this draft",
        files: [{ path: "/tmp/notes.txt" }],
      })
      expect(store.getState().conversation.conversations[0]!.draft).toEqual([])
    } finally {
      await store.dispatch(unfollowConversation("c0"))
    }
  },
)

it("still explains a configuration change when the gateway sends a sentence, not its code", async () => {
  const tab = await refreshed(
    refusal(
      SessionErrorCode.SessionSetupChanged,
      "This conversation was created against a different agent configuration.",
    ),
  )
  expect(tab.readError).toBe("configuration-changed")
  expect(conversationNotice(tab)).toEqual({
    title: "Conversation setup changed",
    description: "This chat uses an older setup. Start a new chat.",
    retry: null,
  })
})

it("shows no code for a gateway outage, and promises no recovery it cannot make", async () => {
  for (const code of [SessionErrorCode.Busy, SessionErrorCode.AgentStartupDeadline]) {
    const tab = await refreshed(refusal(code, code))
    expect(tab.readError).toBe("unavailable")
    const notice = conversationNotice(tab)
    expect(notice).toMatchObject({
      title: "Conversation not refreshed",
      retry: { kind: "refresh" },
    })
    expect(notice?.description).not.toMatch(/catch(es)? up|in a moment|shortly|soon/)
    expect(JSON.stringify(notice)).not.toContain(code)
  }
})

it("does not reinterpret a code this build has never heard of, or claim a cause for it", async () => {
  const tab = await refreshed(refusal("conversation_quiesced", "session_setup_changed"))
  expect(tab.readError).toBe("unavailable")
  const notice = conversationNotice(tab)
  expect(notice).toMatchObject({
    title: "Conversation not refreshed",
    retry: { kind: "refresh" },
  })
  expect(notice?.description).toBe("This chat may be out of date. Retrying.")
  expect(JSON.stringify(notice)).not.toContain("conversation_")
})

it("says the same for a read that never reached a gateway answer", async () => {
  const tab = await refreshed(new Error("socket closed"))
  expect(tab.readError).toBe("unavailable")
  expect(conversationNotice(tab)?.description).not.toContain("socket closed")
})

it("lets the next view clear the read failure, notice and all", async () => {
  const read = vi
    .fn()
    .mockRejectedValueOnce(refusal(SessionErrorCode.Busy, "busy right now"))
    .mockResolvedValueOnce(view("00000000-0000-4000-8000-000000000001"))
  const store = reading(read as () => Promise<ConversationView>)
  await store.dispatch(followConversation("c0"))
  expect(store.getState().conversation.conversations[0]!.readError).toBe("unavailable")
  await store.dispatch(followConversation("c0"))
  const tab = store.getState().conversation.conversations[0]!
  expect(tab.readError).toBeUndefined()
  expect(conversationNotice(tab)).toBeNull()
})

function closedWithFailingRead(readCause: unknown) {
  const { client: answering } = answeringClient({
    "sessions.create": ({ sessionId: conversationId }) => ({ sessionId: conversationId }),
    "sessions.close": () => {
      throw losing()
    },
  })
  const client = {
    ...answering,
    sessions: { ...answering.sessions, ...viewing(() => Promise.reject(readCause)) },
  } as unknown as ChatConnection
  const store = makeStore(
    createDependencies({
      conversation: gatewayEffects(
        () => client,
        never,
        () => 0,
      ),
    }),
  )
  store.dispatch(
    bindConversation({ id: "c0", serverId: "00000000-0000-4000-8000-000000000001" }),
  )
  return store
    .dispatch(controlConversation({ id: "c0", control: { kind: "close" } }))
    .then(() => store.getState().conversation.conversations[0]!)
}

it("keeps a failed command and a failed read as two facts that cannot contradict", async () => {
  const tab = await closedWithFailingRead(new Error("socket closed"))
  expect(tab.failure).toBeUndefined()
  expect(tab.error).toBe(
    "Conversation control did not return a trustworthy acknowledgement",
  )
  expect(tab.readError).toBe("unavailable")
  expect(conversationNotice(tab)).toEqual({
    title: "Conversation needs attention",
    description: "Conversation control did not return a trustworthy acknowledgement",
    retry: { kind: "refresh" },
  })
})

it("never offers a refresh for a conversation the gateway has stopped serving", async () => {
  const tab = await closedWithFailingRead(
    refusal(SessionErrorCode.SessionSetupChanged, "setup changed"),
  )
  expect(tab.error).toBe(
    "Conversation control did not return a trustworthy acknowledgement",
  )
  expect(tab.readError).toBe("configuration-changed")
  expect(conversationNotice(tab)).toEqual({
    title: "Conversation setup changed",
    description: "This chat uses an older setup. Start a new chat.",
    retry: null,
  })
})

it("reports what a read failure was translated from, including a code it could not name", async () => {
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
  try {
    const unnamed = refusal("conversation_quiesced", "the gateway said so")
    await refreshed(unnamed)
    expect(warn).toHaveBeenLastCalledWith(
      "[nessa] a conversation was not refreshed",
      "unavailable",
      expect.objectContaining({ cause: unnamed }),
    )
    const store = reading(async () => view("somebody-else"))
    await store.dispatch(followConversation("c0"))
    expect(store.getState().conversation.conversations[0]!.readError).toBe("unavailable")
    expect(warn).toHaveBeenLastCalledWith(
      "[nessa] a conversation was not refreshed",
      "unavailable",
      expect.objectContaining({
        message: "Gateway returned a different conversation identity.",
      }),
    )
  } finally {
    warn.mockRestore()
  }
})
