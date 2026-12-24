import { answeringClient, losing } from "@nessa/client/testing"
import { AttachmentResource } from "./slice"
import {
  ConversationErrorCode,
  Refusal,
  following,
  type ConversationViewFollowed,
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

/**
 * What a failed read becomes on the tab, and what the panel then says.
 *
 * The whole path, through the real adapter: the gateway's code, the client's
 * `Refusal`, the translation, the store, and the notice. The gateway sends
 * the code as the message as well, which is the coincidence the panel used to
 * rest on — so every message here is deliberately *not* the code, and a notice
 * that still appears is one that came from the typed answer.
 */
const refusal = (code: string, message: string) =>
  new Refusal("conversation.followView", code, "no", { message, listed: true })

const view = (conversationId: string): ConversationView => ({
  conversationId,
  artifacts: [],
  notes: [],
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

/**
 * A client whose view follow answers what `read` does: a refusal, or one view.
 * Nothing comes after it, as from a conversation nobody changes.
 */
const viewing = (read: () => Promise<ConversationView>) => ({
  follow(_conversationId: string, options?: FollowOptions) {
    const link = new FakeFollowGateway<ConversationViewFollowed, unknown>()
    link.whenOpened = () =>
      void read().then(
        (view) => {
          const cursor = { incarnation: "i", position: view.revision }
          link.tell({
            whole: true,
            change: { cursor, view: view as unknown as ConversationViewFollowed["view"] },
          })
        },
        (refusal: unknown) => link.end({ again: false, refusal }),
      )
    return following(link, new FakeFollowTiming(), options)
  },
})

/** A follow tries again after a failure; here, never within the test. */
const never = () => new Promise<void>(() => {})

function reading(read: () => Promise<ConversationView>) {
  const client = { conversationView: viewing(read) } as unknown as ChatConnection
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
        conversationId: "00000000-0000-4000-8000-000000000001",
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
  // The failure this panel used to recognise only because the gateway happened
  // to repeat the code as the message. A gateway writing prose there must not
  // take the notice away.
  const tab = await refreshed(
    refusal(
      ConversationErrorCode.ConversationConfigurationChanged,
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
  for (const code of [
    ConversationErrorCode.TemporarilyUnavailable,
    // A read waits for the conversation's agent to open, so a restored tab
    // polling a cold gateway meets this one routinely — and so does one whose
    // conversation the gateway has stopped serving until it restarts. The
    // gateway sends the same code for both, so this says only what holds of
    // both: the view is stale, and the panel is still asking.
    ConversationErrorCode.AgentStartupDeadline,
  ]) {
    const tab = await refreshed(refusal(code, code))
    expect(tab.readError).toBe("unavailable")
    const notice = conversationNotice(tab)
    expect(notice).toMatchObject({
      title: "Conversation not refreshed",
      retry: { kind: "refresh" },
    })
    expect(notice?.description).not.toMatch(/catch(es)? up|in a moment|shortly|soon/)
    // The gateway's word for it reaches nobody.
    expect(JSON.stringify(notice)).not.toContain(code)
  }
})

it("does not reinterpret a code this build has never heard of, or claim a cause for it", async () => {
  const tab = await refreshed(
    // A code from a newer gateway, whose message happens to be a code this
    // build *does* know. Neither may decide anything.
    refusal("conversation_quiesced", "conversation_configuration_changed"),
  )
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
  // A dropped connection has no code at all, and nothing is invented for it.
  const tab = await refreshed(new Error("socket closed"))
  expect(tab.readError).toBe("unavailable")
  expect(conversationNotice(tab)?.description).not.toContain("socket closed")
})

it("lets the next view clear the read failure, notice and all", async () => {
  const read = vi
    .fn()
    .mockRejectedValueOnce(
      refusal(ConversationErrorCode.TemporarilyUnavailable, "busy right now"),
    )
    .mockResolvedValueOnce(view("00000000-0000-4000-8000-000000000001"))
  const store = reading(read as () => Promise<ConversationView>)
  await store.dispatch(followConversation("c0"))
  expect(store.getState().conversation.conversations[0]!.readError).toBe("unavailable")
  await store.dispatch(followConversation("c0"))
  const tab = store.getState().conversation.conversations[0]!
  expect(tab.readError).toBeUndefined()
  expect(conversationNotice(tab)).toBeNull()
})

/** A close whose acknowledgement is lost, with the refresh behind it failing too. */
function closedWithFailingRead(readCause: unknown) {
  const client = {
    ...answeringClient({
      "conversation.create": ({ conversationId }) => ({ conversationId }),
      "conversation.close": () => {
        throw losing()
      },
    }),
    conversationView: viewing(() => Promise.reject(readCause)),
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
  // Both at once, in their own fields and their own vocabularies. An ordinary
  // stale view adds nothing to the control's own sentence, so the sentence
  // somebody is waiting for is the one shown, and the read never rewrites it.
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
  // The same lost acknowledgement, over a conversation whose configuration the
  // gateway no longer has. Its sentence invites a refresh, and the refresh is
  // exactly what can no longer succeed — so the permanent fact wins the notice,
  // and the retry goes with it. Both facts are still on the tab.
  const tab = await closedWithFailingRead(
    refusal(ConversationErrorCode.ConversationConfigurationChanged, "setup changed"),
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
  // The tab keeps the word; the console keeps the cause. Without this the one
  // case with no other way out — a gateway answering about a different
  // conversation — reads as an ordinary stale view and the evidence is gone.
  const warn = vi.spyOn(console, "warn").mockImplementation(() => {})
  try {
    const unnamed = refusal("conversation_quiesced", "the gateway said so")
    await refreshed(unnamed)
    expect(warn).toHaveBeenLastCalledWith(
      "[nessa] a conversation was not refreshed",
      "unavailable",
      expect.objectContaining({ cause: unnamed }),
    )
    // The gateway serving another conversation's data: not an adapter failure
    // at all, so the word is all the tab has and the sentence lives only here.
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
