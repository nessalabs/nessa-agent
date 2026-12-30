import { answeringClient, refusing, type Answers } from "@nessa/client/testing"
import { executionTargets } from "@nessa/client/internal"
import { permissionTargets } from "@nessa/client/internal"
import { SessionErrorCode } from "@nessa/client/internal"
import { expect, it } from "vitest"
import { makeStore } from "../../../store"
import { createDependencies } from "../../../composition/dependencies"
import {
  ControlFailedError,
  SubmissionRefusedError,
  type ControlOutcome,
} from "../../application/ports"
import { textContent, type CommandFailure } from "../../model"
import { conversationNotice } from "../../ui/notification"
import { gatewayEffects, type ChatConnection } from "../gateway/effects"
import { scenarioEffects } from "../scenario/effects"
import { bindConversation, controlConversation, sendDraft } from "./slice"

const conversationId = "00000000-0000-4000-8000-000000000001"
const CLIENT_CONSTANT =
  "Conversation control did not return a trustworthy acknowledgement"

async function stopAfterFailing(error: unknown) {
  const effects = scenarioEffects("echo")
  const store = makeStore(
    createDependencies({
      conversation: { ...effects, close: () => Promise.reject(error) },
    }),
  )
  await store.dispatch(sendDraft({ content: textContent("hello") }))
  await store.dispatch(controlConversation({ id: "c0", control: { kind: "close" } }))
  return store.getState().conversation.conversations[0]!
}

function controlFailure(reason: CommandFailure | undefined, outcome: ControlOutcome) {
  const failed = new ControlFailedError(reason, outcome)
  failed.message = CLIENT_CONSTANT
  return failed
}

it("says a close whose cleanup failed in the panel's words, by its reason", async () => {
  const tab = await stopAfterFailing(
    controlFailure("attachment-cleanup-unavailable", "unknown"),
  )
  expect(tab.failure).toBe("attachment-cleanup-unavailable")
  expect(tab.error).toMatch(/could not release the images/)
  expect(tab.error).not.toBe(CLIENT_CONSTANT)
  expect(conversationNotice(tab)).toMatchObject({
    title: "Conversation needs attention",
    retry: { kind: "refresh" },
  })
  expect(tab.controlPending).toBe(false)
  expect(tab.cancellationStatus).toBeUndefined()
})

it("tells somebody whose control the gateway refused that nothing was done", async () => {
  const startup = await stopAfterFailing(
    controlFailure("agent-startup-deadline", "refused"),
  )
  expect(startup.error).toMatch(/nothing was done/)
  expect(startup.error).not.toBe(CLIENT_CONSTANT)
  expect(conversationNotice(startup)).toEqual({
    title: "Agent was still starting",
    description: startup.error,
    retry: { kind: "refresh" },
  })
  for (const reason of [
    "invalid-request",
    "conversation-not-found",
    "conversation-capacity",
    "agent-not-configured",
    "image-input-unsupported",
    "attachment-not-found",
    "attachment-unavailable",
    "conversation-state-unreadable",
    "source-gone",
    "source-changed",
    undefined,
  ] as const) {
    const tab = await stopAfterFailing(controlFailure(reason, "refused"))
    expect(tab.failure).toBe(reason)
    expect(tab.error, `${reason ?? "no reason"} was refused`).toMatch(/nothing was done/)
    expect(tab.error).not.toBe(CLIENT_CONSTANT)
  }
})

it("tells somebody whose choice the gateway recorded that it need not be made again", async () => {
  const tab = await stopAfterFailing(controlFailure(undefined, "applied"))
  expect(tab.failure).toBeUndefined()
  expect(tab.error).toMatch(/nothing to answer again/)
  expect(tab.error).not.toBe(CLIENT_CONSTANT)
})

it("keeps the client's sentence where the outcome really is open", async () => {
  for (const reason of [
    "agent-startup-deadline",
    "invalid-request",
    "conversation-not-found",
  ] as const) {
    const tab = await stopAfterFailing(controlFailure(reason, "unknown"))
    expect(tab.failure).toBe(reason)
    expect(tab.error).toBe(CLIENT_CONSTANT)
  }
})

function withoutAView(answers: Answers) {
  const { client } = answeringClient(answers)
  const followView = () => {
    throw new Error("no conversation")
  }
  return {
    ...client,
    sessions: { ...client.sessions, followView },
  } as unknown as ChatConnection
}

it("carries a refused creation's reason through the control that asked for it", async () => {
  const client = withoutAView({
    "sessions.create": () => {
      throw refusing(SessionErrorCode.AgentStartupDeadline)
    },
  })
  const store = makeStore(
    createDependencies({
      conversation: gatewayEffects(
        () => client,
        () => Promise.reject(new Error("no wait expected")),
        () => 0,
      ),
    }),
  )
  store.dispatch(bindConversation({ id: "c0", serverId: conversationId }))
  await store.dispatch(controlConversation({ id: "c0", control: { kind: "close" } }))
  const tab = store.getState().conversation.conversations[0]!
  expect(tab.turns).toEqual([])
  expect(tab.failure).toBe("agent-startup-deadline")
  expect(tab.error).toMatch(/still starting and ran out of time/)
  expect(conversationNotice(tab)).toEqual({
    title: "Agent was still starting",
    description: tab.error,
    retry: { kind: "refresh" },
  })
})

it.each([
  ["audit_unavailable", undefined],
  ["session_not_found", "conversation-not-found"],
] as const)(
  "never tells somebody the gateway left a review pending that it could not be trusted, under %s",
  async (code, reason) => {
    const client = withoutAView({
      "sessions.create": ({ sessionId: conversationId }) => ({
        sessionId: conversationId,
      }),
      "reviews.answer": () => {
        throw refusing(code, { details: { selectionState: "pending" } })
      },
    })
    const store = makeStore(
      createDependencies({
        conversation: gatewayEffects(
          () => client,
          () => Promise.reject(new Error("no wait expected")),
          () => 0,
        ),
      }),
    )
    store.dispatch(bindConversation({ id: "c0", serverId: conversationId }))
    await store.dispatch(
      controlConversation({
        id: "c0",
        control: {
          kind: "answer",
          answers: [{ target: reviewTarget(conversationId), optionId: "deny" }],
        },
      }),
    )
    const tab = store.getState().conversation.conversations[0]!
    expect(tab.failure).toBe(reason)
    expect(tab.error).toMatch(/nothing was done/)
    expect(tab.error).not.toBe(CLIENT_CONSTANT)
    expect(conversationNotice(tab)).toMatchObject({
      title: "Conversation needs attention",
      description: tab.error,
    })
  },
)

it("leaves an unacknowledged control untyped: a lost answer names no reason", async () => {
  const tab = await stopAfterFailing(new Error("connection lost"))
  expect(tab.failure).toBeUndefined()
  expect(tab.error).toBe("connection lost")
  expect(conversationNotice(tab)).toMatchObject({
    title: "Conversation needs attention",
    description: "connection lost",
    retry: { kind: "refresh" },
  })
})

it("clears the previous failure when the next control starts, reason and sentence together", async () => {
  const effects = scenarioEffects("echo")
  let refuse = true
  const store = makeStore(
    createDependencies({
      conversation: {
        ...effects,
        close: async (id: string) => {
          if (refuse) throw controlFailure("attachment-cleanup-unavailable", "unknown")
          await effects.close(id)
        },
      },
    }),
  )
  await store.dispatch(sendDraft({ content: textContent("hello") }))
  await store.dispatch(controlConversation({ id: "c0", control: { kind: "close" } }))
  expect(store.getState().conversation.conversations[0]!.failure).toBe(
    "attachment-cleanup-unavailable",
  )
  refuse = false
  await store.dispatch(controlConversation({ id: "c0", control: { kind: "close" } }))
  const tab = store.getState().conversation.conversations[0]!
  expect(tab.failure).toBeUndefined()
  expect(tab.error).toBeUndefined()
  expect(conversationNotice(tab)).toBeNull()
})

it("does not tell a refused retry its message is back in the draft, because it is not", async () => {
  const effects = scenarioEffects("echo")
  let attempts = 0
  const store = makeStore(
    createDependencies({
      conversation: {
        ...effects,
        submit: () => {
          attempts += 1
          if (attempts === 1) return Promise.reject(new Error("acknowledgement lost"))
          const refused = new SubmissionRefusedError("conversation-capacity")
          refused.message = "Conversation command failed"
          return Promise.reject(refused)
        },
      },
    }),
  )
  await store.dispatch(sendDraft({ content: textContent("hello") }))
  const turn = store.getState().conversation.conversations[0]!.turns[0]!
  expect(turn).toMatchObject({ receipt: "unknown" })
  if (turn.from !== "user" || !turn.turnId) throw new Error("no submission identity")
  await store.dispatch(
    controlConversation({
      id: "c0",
      control: {
        kind: "retry",
        target: executionTargets({
          sessionId:
            store.getState().conversation.conversations[0]!.serverConversationId!,
          messages: [{ turnId: turn.turnId }],
          pending: [],
        })[0]!,
      },
    }),
  )
  expect(attempts).toBe(2)
  const tab = store.getState().conversation.conversations[0]!
  expect(tab.failure).toBe("conversation-capacity")
  expect(tab.error).not.toMatch(/back in the draft/)
  expect(tab.draft).toEqual([])
  expect(tab.turns[0]).toMatchObject({ receipt: "unknown" })
  expect(conversationNotice(tab)).toMatchObject({ title: "Delivery unknown" })
})

function reviewTarget(conversationId: string) {
  return permissionTargets({
    sessionId: conversationId,
    permissions: [
      {
        reviewId: "0".repeat(32),
        turnId: "execution",
        permissionId: "permission",
        options: [{ id: "deny" }],
      },
    ],
  })[0]!
}
