import { readFileSync } from "node:fs"
import {
  prepareSubmission,
  executionTargets,
  permissionTargets,
  questionTargets,
} from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import {
  IMAGE_ATTACHMENT_TYPES,
  linkedFileProblem,
  MAX_FILE_PATH_BYTES as MAX_FILE_PATH_BYTES_WIRE,
  MAX_IMAGE_ATTACHMENT_BYTES,
  MAX_MESSAGE_FILES,
  MAX_MESSAGE_IMAGE_BYTES,
  MAX_MESSAGE_IMAGES,
  MAX_UPLOAD_BYTES,
  ConversationErrorCode,
  CallFailed,
  Refusal,
  NessaRpcError,
  createSubscriptionGate,
  deadlinePendingLine,
  type ConversationView,
  type ConversationViewCursor,
  type ViewSubscriptionHandlers,
} from "@nessa/client/internal"
import { expect, it, vi } from "vitest"
import {
  AttachmentStagingError,
  ControlFailedError,
  ConversationReadFailedError,
  ConversationUnavailableError,
  SubmissionRefusedError,
  type ConversationFollower,
} from "../../application/ports"
import {
  linkablePath,
  MAX_ATTACHMENT_BYTES,
  MAX_FILE_PATH_BYTES,
  MAX_SEND_FILES,
  MAX_SEND_IMAGES,
  MAX_SEND_TOTAL_IMAGE_BYTES,
  STORED_IMAGE_TYPES,
} from "../../model"
import { deletedAnyway } from "../../application/usecases"
import type { ConversationView as ConversationViewOf } from "../../application/view"
import {
  BUSY_RETRY_DELAYS_MS,
  FOLLOW_RETRY_MS,
  conversationView,
  gatewayEffects,
  type ChatConnection,
} from "./effects"

function gatewayView(): ConversationView {
  return {
    questions: [],
    artifacts: [],
    artifactsTotal: 0,
    notes: [],
    unreadable: [],
    unreadableTruncated: false,
    handoffs: [],
    conversationId: "00000000-0000-4000-8000-000000000001",
    title: null,
    revision: "capabilities",
    serverNowMs: SERVER_NOW_MS,
    approvalMode: "ask",
    model: "claude-sonnet-5",
    approvalModes: [
      {
        id: "ask",
        name: "Provider asks",
        description: "The provider asks where required.",
      },
    ],
    messages: [],
    pending: [],
    permissions: [],
    tools: [],
    capabilities: {
      queue: true,
      steer: true,
      resume: true,
      permissions: true,
      imageInput: false,
      agentFeatures: {
        permissionDenial: "supported_for_offered_permission_reviews",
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
    earlier: false,
    queueComplete: true,
    transcriptState: "complete",
  }
}

/** A backoff nothing in the test should reach: waiting here is the failure. */
const unexpectedWait = () => Promise.reject(new Error("no wait expected"))
/** The gateway's time each view here is stamped with. */
const SERVER_NOW_MS = 1_700_000_000_000
/** The panel's clock, standing still at the gateway's time. */
const panelNow = () => SERVER_NOW_MS
const effectsOf = (client: () => ChatConnection | null) =>
  gatewayEffects(client, unexpectedWait, panelNow)
const clientAnswering = (answers: Answers) =>
  answeringClient(answers).client as unknown as ChatConnection
const effectsAnswering = (answers: Answers) => {
  const client = clientAnswering(answers)
  return effectsOf(() => client)
}
const applied = ({ requestId }: { requestId: string }) => ({ requestId, applied: true })
const ranges =
  (value: unknown) =>
  ({ offset, maxBytes }: { offset: number; maxBytes: number }) => {
    const whole = Buffer.from(JSON.stringify(value))
    return {
      offset,
      totalBytes: whole.byteLength,
      data: whole.subarray(offset, offset + maxBytes).toString("base64"),
    }
  }
const settling = async (command: Promise<unknown>) =>
  command.then(
    () => undefined,
    (error: unknown) => error,
  )
function deferred<T>() {
  let resolve!: (value: T) => void
  const promise = new Promise<T>((done) => {
    resolve = done
  })
  return { promise, resolve }
}
it("puts a usage-limit reset on the panel clock", () => {
  const reset = SERVER_NOW_MS + 30_000
  const receivedAt = SERVER_NOW_MS + 120_000
  const viewed = conversationView(
    {
      ...gatewayView(),
      messages: [
        {
          turn: 0,
          executionId: "e1",
          userText: "hello",
          attachments: [],
          files: [],
          status: "failed",
          parts: [],
          usageLimit: {
            provider: "claude",
            recovery: "timed_reset",
            resetsAtMs: reset,
          },
        },
      ],
    },
    receivedAt,
  )
  expect(viewed.messages[0]?.usageLimit).toEqual({
    provider: "claude",
    recovery: "timed_reset",
    resetsAtMs: reset,
    resetsAtClientMs: receivedAt + 30_000,
  })
})

it("joins concurrent creation and forwards exact stable submission IDs", async () => {
  const gate = deferred<{ conversationId: string }>()
  const create = vi.fn(() => gate.promise)
  const submit = vi.fn((_sent: object) => ({
    executionId: "execution",
    disposition: "queued" as const,
  }))
  const effects = effectsAnswering({
    "conversation.create": create,
    "conversation.send": submit,
  })
  const first = effects.create("00000000-0000-4000-8000-000000000001")
  const second = effects.create("00000000-0000-4000-8000-000000000001")
  // The agent setup chose is asked for before the creation goes out, so the
  // call lands a turn later; joining it does not wait for that.
  expect(first).toBe(second)
  await settle()
  expect(create).toHaveBeenCalledOnce()
  gate.resolve({ conversationId: "00000000-0000-4000-8000-000000000001" })
  await Promise.all([first, second])
  await effects.submit(
    prepareSubmission({
      mode: "queued",
      conversationId: "00000000-0000-4000-8000-000000000001",
      executionId: "execution",
      requestId: "action",
      text: "exact",
      attachments: [],
      files: [],
    }),
  )
  expect(submit).toHaveBeenCalledWith(
    expect.objectContaining({
      conversationId: "00000000-0000-4000-8000-000000000001",
      executionId: "execution",
      requestId: "action",
      text: "exact",
    }),
  )
})

it("creates a draft with its exact selected agent, model and approval mode", async () => {
  const create = vi.fn(async ({ conversationId }: { conversationId: string }) => ({
    conversationId,
  }))
  const chosenAgent = vi.fn(async () => "claude")
  const effects = gatewayEffects(
    () => clientAnswering({ "conversation.create": create }),
    unexpectedWait,
    panelNow,
    chosenAgent,
  )
  await effects.create("00000000-0000-4000-8000-000000000001", {
    agent: "codex",
    model: "astra",
    approvalMode: "auto",
  })
  expect(chosenAgent).not.toHaveBeenCalled()
  expect(create).toHaveBeenCalledExactlyOnceWith({
    requestId: expect.any(String),
    conversationId: "00000000-0000-4000-8000-000000000001",
    agent: "codex",
    model: "astra",
    approvalMode: "auto",
  })
})

it("creates a draft here, naming no other place to run", async () => {
  const create = vi.fn(async ({ conversationId }: { conversationId: string }) => ({
    conversationId,
  }))
  const effects = gatewayEffects(
    () => clientAnswering({ "conversation.create": create }),
    unexpectedWait,
    panelNow,
    vi.fn(async () => "claude"),
  )
  await effects.create("00000000-0000-4000-8000-000000000001", {
    agent: "claude",
    model: "sonnet",
    approvalMode: "ask",
  })
  expect(create).toHaveBeenCalledExactlyOnceWith({
    requestId: expect.any(String),
    conversationId: "00000000-0000-4000-8000-000000000001",
    agent: "claude",
    model: "sonnet",
    approvalMode: "ask",
  })
})
/** One open of a view subscription, as the fake gateway saw it. */
type Opened = {
  conversationId: string
  handlers: ViewSubscriptionHandlers
  after?: ConversationViewCursor
  close: ReturnType<typeof vi.fn>
}

/**
 * A gateway's view subscriptions behind the client's own gate: each open that
 * reaches the gateway (`view`) is recorded, and answered by the next of
 * `answers` (an error refuses it), or opened when there are none. `log` says
 * in order what reached the gateway: each subscribe, and each close once done.
 * `closing`, when given, is what each close waits for.
 */
function subscribing(
  answers: Array<Error | Promise<void>> = [],
  closing: () => Promise<void> = async () => {},
) {
  const opens: Opened[] = []
  const log: string[] = []
  const view = vi.fn(
    async (
      conversationId: string,
      handlers: ViewSubscriptionHandlers,
      options: { after?: ConversationViewCursor } = {},
    ) => {
      log.push(`subscribe ${conversationId}`)
      const answer = answers.shift()
      if (answer instanceof Error) throw answer
      await answer
      const id = `s${opens.length + 1}`
      const close = vi.fn(async () => {
        await closing()
        log.push(`closed ${id}`)
      })
      opens.push({ conversationId, handlers, after: options.after, close })
      return { id, close }
    },
  )
  const gate = createSubscriptionGate()
  const client = {
    subscriptions: {
      view: (
        conversationId: string,
        handlers: ViewSubscriptionHandlers,
        options: { after?: ConversationViewCursor; signal?: AbortSignal } = {},
      ) =>
        gate(`view:${conversationId}`, options.signal, () =>
          view(conversationId, handlers, options),
        ),
    },
  } as unknown as ChatConnection
  return { client, opens, view, log }
}

const cursor = (position: string): ConversationViewCursor => ({
  incarnation: "i",
  position,
})

const storingThePreference: Answers = {
  "conversation.setUsageLimitAutoContinue": ({ requestId, enabled }) => ({
    requestId,
    enabled,
  }),
}

/** Lets every promise already settled run its callbacks. */
const settle = () => new Promise<void>((done) => setTimeout(done, 0))

it.each([true, false])(
  "preference completion waits for a fresh applied view, including winner %s",
  async (winner) => {
    const gateway = subscribing()
    const rpc = deferred<{ enabled: boolean }>()
    Object.assign(
      gateway.client,
      answeringClient({
        "conversation.setUsageLimitAutoContinue": async ({ requestId }) => ({
          requestId,
          ...(await rpc.promise),
        }),
      }).client,
    )
    const effects = effectsOf(() => gateway.client)
    const applied: boolean[] = []
    const stop = effects.follow(gatewayView().conversationId, {
      view: (view) => applied.push(view.usageLimitAutoContinue ?? false),
      failed: vi.fn(),
    })
    await settle()
    gateway.opens[0]!.handlers.view({ cursor: cursor("1"), view: gatewayView() })
    let done = false
    const changed = effects.setUsageLimitAutoContinue(true).then(() => {
      done = true
    })
    rpc.resolve({ enabled: true })
    await settle()
    expect(done).toBe(false)
    expect(gateway.opens).toHaveLength(2)
    expect(gateway.opens[1]!.after).toBeUndefined()
    gateway.opens[0]!.handlers.view({
      cursor: cursor("2"),
      view: { ...gatewayView(), usageLimitAutoContinue: true },
    })
    expect(applied).toEqual([false])
    expect(done).toBe(false)
    gateway.opens[1]!.handlers.view({
      cursor: cursor("2"),
      view: { ...gatewayView(), usageLimitAutoContinue: winner },
    })
    await changed
    expect(applied).toEqual([false, winner])
    expect(done).toBe(true)
    stop()
  },
)

it("preference refresh waits for the previous live subscription to close", async () => {
  const closed = deferred<void>()
  const gateway = subscribing([], () => closed.promise)
  Object.assign(gateway.client, answeringClient(storingThePreference).client)
  const effects = effectsOf(() => gateway.client)
  const stop = effects.follow(gatewayView().conversationId, told().follower)
  await settle()
  const changed = effects.setUsageLimitAutoContinue(true)
  await settle()
  expect(gateway.opens[0]!.close).toHaveBeenCalledOnce()
  expect(gateway.opens).toHaveLength(1)
  closed.resolve()
  await settle()
  expect(gateway.opens).toHaveLength(2)
  gateway.opens[1]!.handlers.view({ cursor: cursor("1"), view: gatewayView() })
  await changed
  stop()
})

it("superseded preference opens stay fenced across a delayed live close", async () => {
  const closed = deferred<void>()
  const gateway = subscribing([], () => closed.promise)
  const attempts = vi.spyOn(gateway.client.subscriptions, "view")
  Object.assign(gateway.client, answeringClient(storingThePreference).client)
  const effects = effectsOf(() => gateway.client)
  const stop = effects.follow(gatewayView().conversationId, told().follower)
  await settle()
  let firstDone = false
  let secondDone = false
  const first = effects.setUsageLimitAutoContinue(true).then(() => {
    firstDone = true
  })
  await settle()
  const second = effects.setUsageLimitAutoContinue(false).then(() => {
    secondDone = true
  })
  await settle()
  expect(attempts).toHaveBeenCalledOnce()
  closed.resolve()
  await settle()
  expect(attempts).toHaveBeenCalledTimes(2)
  expect(firstDone).toBe(false)
  expect(secondDone).toBe(false)
  gateway.opens[0]!.handlers.ended({ reason: "refused", code: "conversation_deleted" })
  gateway.opens[1]!.handlers.view({ cursor: cursor("1"), view: gatewayView() })
  await Promise.all([first, second])
  expect(firstDone).toBe(true)
  expect(secondDone).toBe(true)
  stop()
})

it.each(["stopped", "refused", "close failed"])(
  "preference refresh rejects when its owner is %s",
  async (failure) => {
    const gateway = subscribing(
      [],
      failure === "close failed"
        ? async () => {
            throw new Error("close failed")
          }
        : undefined,
    )
    Object.assign(gateway.client, answeringClient(storingThePreference).client)
    const effects = gatewayEffects(
      () => gateway.client,
      () => new Promise<void>(() => {}),
      panelNow,
    )
    const stop = effects.follow(gatewayView().conversationId, told().follower)
    await settle()
    // Refuse the replacement rather than the initial subscription.
    if (failure === "refused")
      gateway.view.mockImplementationOnce(async () => {
        throw new NessaRpcError("conversation_deleted", "deleted")
      })
    const result = effects.setUsageLimitAutoContinue(true).then(
      () => undefined,
      (error: unknown) => error,
    )
    await settle()
    if (failure === "stopped") stop()
    expect(await result).toBeInstanceOf(
      failure === "stopped" ? ConversationUnavailableError : ConversationReadFailedError,
    )
    stop()
  },
)

it("overlapping preference completions keep their waiters across every current follow owner", async () => {
  const gateway = subscribing()
  Object.assign(gateway.client, answeringClient(storingThePreference).client)
  const effects = effectsOf(() => gateway.client)
  const firstId = gatewayView().conversationId
  const secondId = "00000000-0000-4000-8000-000000000002"
  const stopFirst = effects.follow(firstId, told().follower)
  const stopSecond = effects.follow(secondId, told().follower)
  await settle()
  let firstDone = false
  let secondDone = false
  const first = effects.setUsageLimitAutoContinue(true).then(() => {
    firstDone = true
  })
  await settle()
  expect(gateway.opens).toHaveLength(4)
  gateway.opens[2]!.handlers.view({
    cursor: cursor("1"),
    view: { ...gatewayView(), usageLimitAutoContinue: true },
  })
  await settle()
  expect(firstDone).toBe(false)
  const second = effects.setUsageLimitAutoContinue(false).then(() => {
    secondDone = true
  })
  await settle()
  expect(gateway.opens).toHaveLength(6)
  gateway.opens[3]!.handlers.view({
    cursor: cursor("1"),
    view: { ...gatewayView(), conversationId: secondId, usageLimitAutoContinue: true },
  })
  await settle()
  expect(firstDone).toBe(false)
  expect(secondDone).toBe(false)
  gateway.opens[4]!.handlers.view({
    cursor: cursor("2"),
    view: { ...gatewayView(), usageLimitAutoContinue: false },
  })
  gateway.opens[5]!.handlers.view({
    cursor: cursor("2"),
    view: { ...gatewayView(), conversationId: secondId, usageLimitAutoContinue: false },
  })
  await Promise.all([first, second])
  expect(firstDone).toBe(true)
  expect(secondDone).toBe(true)
  stopFirst()
  stopSecond()
})

it("keeps preference RPC failures and no-follow completions independent of refresh", async () => {
  const gateway = subscribing()
  let refuse = true
  Object.assign(
    gateway.client,
    answeringClient({
      "conversation.setUsageLimitAutoContinue": ({ requestId, enabled }) => {
        if (refuse) throw refusing("audit_unavailable", { applied: "no" })
        return { requestId, enabled }
      },
    }).client,
  )
  const effects = effectsOf(() => gateway.client)
  await expect(effects.setUsageLimitAutoContinue(true)).rejects.toMatchObject({
    name: "ControlFailedError",
    outcome: "refused",
  })
  refuse = false
  await expect(effects.setUsageLimitAutoContinue(true)).resolves.toBe(true)
  expect(gateway.opens).toEqual([])
})

/** What a follower is told, in order. */
function told() {
  const said: Array<{ view: unknown } | { failed: string; cause: unknown }> = []
  return {
    said,
    follower: {
      view: (view: unknown) => said.push({ view }),
      failed: (reason: string, cause?: unknown) => said.push({ failed: reason, cause }),
    } as ConversationFollower,
  }
}

it("P1: tells the follower each frame, and after lagging follows on at once from the last one", async () => {
  const gateway = subscribing()
  const effects = effectsOf(() => gateway.client)
  const { said, follower } = told()
  const stop = effects.follow("00000000-0000-4000-8000-000000000001", follower)
  await settle()
  expect(gateway.opens).toHaveLength(1)
  expect(gateway.opens[0]!.after).toBeUndefined()
  gateway.opens[0]!.handlers.view({ cursor: cursor("3"), view: gatewayView() })
  expect(said).toEqual([
    {
      view: expect.objectContaining({
        conversationId: "00000000-0000-4000-8000-000000000001",
      }),
    },
  ])
  gateway.opens[0]!.handlers.ended({ reason: "lagging" })
  await settle()
  // Too slow is not a failure: nothing is said, and no time is waited.
  expect(said).toHaveLength(1)
  expect(gateway.opens).toHaveLength(2)
  expect(gateway.opens[1]!.after).toEqual(cursor("3"))
  stop()
  expect(gateway.opens[1]!.close).toHaveBeenCalledOnce()
  // Nothing of a stopped follow is told.
  gateway.opens[1]!.handlers.view({ cursor: cursor("4"), view: gatewayView() })
  expect(said).toHaveLength(1)
})

it("lists a 100 KB Write review as loading, reads what it shows from its live owner, and only then shows it", async () => {
  const gateway = subscribing()
  const whole = JSON.stringify({
    file_path: "/tmp/big.txt",
    content: "x".repeat(100_000),
  })
  const key = "0123456789abcdef0123456789abcdef"
  const review = {
    review: key,
    executionId: "e1",
    permissionId: "p1",
    toolId: "t1",
    title: "Write big.txt",
    options: [{ id: "a", label: "Allow", effect: "allow" as const, remembers: false }],
    toolName: "Write",
    origin: { kind: "harness" as const },
    ask: "tool" as const,
    argumentsJson: whole,
  }
  let release = () => {}
  const loading = new Promise<void>((resolve) => (release = resolve))
  const permissionReview = vi.fn((range: { offset: number; maxBytes: number }) =>
    loading.then(() => ranges(review)(range)),
  )
  Object.assign(
    gateway.client,
    answeringClient({ "conversation.permissionReview": permissionReview }).client,
  )
  const effects = gatewayEffects(
    () => gateway.client,
    unexpectedWait,
    () => SERVER_NOW_MS,
  )
  const { said, follower } = told()
  const conversationId = "00000000-0000-4000-8000-000000000001"
  const stop = effects.follow(conversationId, follower)
  await settle()
  const entry = { review: key, origin: "harness" as const, toolName: "Write" }
  gateway.opens[0]!.handlers.view({
    cursor: cursor("1"),
    view: { ...gatewayView(), permissions: [entry] },
  })
  const shown = (index: number) => (said[index] as { view: ConversationViewOf }).view
  expect(said).toHaveLength(1)
  expect(shown(0).permissions).toEqual([])
  expect(shown(0).reviewsWaiting).toEqual([
    { review: key, toolName: "Write", failed: false },
  ])
  release()
  await vi.waitFor(() => expect(said).toHaveLength(2))
  expect(permissionReview.mock.calls[0]).toEqual([
    { conversationId, review: key, offset: 0, maxBytes: 32_768 },
  ])
  const pieces = permissionReview.mock.calls.length
  expect(pieces).toBeGreaterThan(1)
  expect(shown(1).reviewsWaiting).toEqual([])
  expect(shown(1).permissions).toEqual([review])
  // The next frame listing the review shows it without reading it again.
  gateway.opens[0]!.handlers.view({
    cursor: cursor("2"),
    view: { ...gatewayView(), revision: "2", permissions: [entry] },
  })
  expect(shown(2).permissions).toEqual([review])
  expect(permissionReview).toHaveBeenCalledTimes(pieces)
  stop()
})

it("lists a question as loading, reads all it asks from its live owner, and only then offers it", async () => {
  const gateway = subscribing()
  const key = "0123456789abcdef0123456789abcdef"
  const asked = {
    question: key,
    executionId: "e1",
    questionId: "q1",
    message: "Which environment?",
    questions: [
      {
        key: "environment",
        prompt: "Where?",
        header: null,
        multiSelect: false,
        freeText: false,
        required: true,
        options: [{ value: "staging", label: "Staging", description: null }],
      },
    ],
  }
  let release = () => {}
  const loading = new Promise<void>((resolve) => (release = resolve))
  const questionReview = vi.fn((range: { offset: number; maxBytes: number }) =>
    loading.then(() => ranges(asked)(range)),
  )
  Object.assign(
    gateway.client,
    answeringClient({ "conversation.questionReview": questionReview }).client,
  )
  const effects = gatewayEffects(
    () => gateway.client,
    unexpectedWait,
    () => SERVER_NOW_MS,
  )
  const { said, follower } = told()
  const conversationId = "00000000-0000-4000-8000-000000000001"
  const stop = effects.follow(conversationId, follower)
  await settle()
  const entry = { question: key, message: "Which environment?" }
  gateway.opens[0]!.handlers.view({
    cursor: cursor("1"),
    view: { ...gatewayView(), questions: [entry] },
  })
  const shown = (index: number) => (said[index] as { view: ConversationViewOf }).view
  expect(shown(0).questions).toEqual([])
  expect(shown(0).questionsWaiting).toEqual([
    { question: key, message: "Which environment?", failed: false },
  ])
  release()
  await settle()
  expect(questionReview.mock.calls).toEqual([
    [{ conversationId, question: key, offset: 0, maxBytes: 32_768 }],
  ])
  expect(shown(1).questionsWaiting).toEqual([])
  expect(shown(1).questions).toEqual([asked])
  // Answered, it is no longer listed, and nothing of it is offered.
  gateway.opens[0]!.handlers.view({
    cursor: cursor("2"),
    view: { ...gatewayView(), revision: "2", questions: [] },
  })
  expect(shown(2).questions).toEqual([])
  expect(shown(2).questionsWaiting).toEqual([])
  expect(questionReview).toHaveBeenCalledOnce()
  stop()
})

it("puts a review's deadline on the panel's clock as the view arrives, so skew between the machines does not move the countdown", async () => {
  for (const skewMs of [0, 60_000, -60_000]) {
    const gateway = subscribing()
    // The panel's clock, `skewMs` ahead of the gateway's.
    let panelMs = SERVER_NOW_MS + skewMs
    const effects = gatewayEffects(
      () => gateway.client,
      unexpectedWait,
      () => panelMs,
    )
    const { said, follower } = told()
    const stop = effects.follow("00000000-0000-4000-8000-000000000001", follower)
    await settle()
    const key = "0123456789abcdef0123456789abcdef"
    const permissionReview = ranges({
      review: key,
      executionId: "e1",
      permissionId: "p1",
      toolId: "t1",
      title: "Tool permission",
      options: [{ id: "d", label: "Deny", effect: "deny", remembers: false }],
      toolName: "bash",
      origin: { kind: "harness" },
      ask: "tool",
      argumentsJson: "{}",
      // Due 30 s after the gateway sent the view, on its clock.
      deadline: {
        waitMs: 30_000,
        dueAtMs: SERVER_NOW_MS + 30_000,
        effect: "deny",
        reason: "No human answered in time.",
        stopsTurn: false,
      },
    })
    Object.assign(
      gateway.client,
      answeringClient({ "conversation.permissionReview": permissionReview }).client,
    )
    gateway.opens[0]!.handlers.view({
      cursor: cursor("1"),
      view: {
        ...gatewayView(),
        permissions: [{ review: key, origin: "harness", toolName: "bash" }],
      },
    })
    await settle()
    // Read once, as the frame arrives: a later reading changes nothing told.
    const receivedAtMs = panelMs
    panelMs += 5_000
    const heard = said.at(-1) as { view: ConversationViewOf }
    const deadline = heard.view.permissions[0]!.deadline!
    expect(deadline.dueAtMs - receivedAtMs, `skew ${skewMs}`).toBe(30_000)
    expect(deadlinePendingLine(deadline, receivedAtMs)).toBe(
      "If nobody answers within 30 seconds, this is denied automatically.",
    )
    // What the panel's model holds is its own: the gateway's time is not carried on.
    expect(heard.view).not.toHaveProperty("serverNowMs")
    stop()
  }
})

it("P2: follows from the start when the gateway holds no history that far", async () => {
  const gateway = subscribing()
  const effects = effectsOf(() => gateway.client)
  const { follower } = told()
  const stop = effects.follow("00000000-0000-4000-8000-000000000001", follower)
  await settle()
  gateway.opens[0]!.handlers.view({ cursor: cursor("9"), view: gatewayView() })
  gateway.opens[0]!.handlers.ended({ reason: "lagging" })
  // The history was replaced behind the cursor: resuming from it is refused.
  gateway.view.mockImplementationOnce(() =>
    Promise.reject(new NessaRpcError("cursor_ahead", "after is ahead")),
  )
  await settle()
  expect(gateway.view).toHaveBeenCalledTimes(3)
  expect(gateway.view.mock.calls[1]![2]?.after).toEqual(cursor("9"))
  expect(gateway.view.mock.calls[2]![2]?.after).toBeUndefined()
  expect(gateway.opens).toHaveLength(2)
  stop()
})

it("P3: says why it could not follow, and tries again after a wait", async () => {
  const waited = deferred<void>()
  const wait = vi.fn(() => waited.promise)
  const gateway = subscribing([
    new NessaRpcError("conversation_configuration_changed", "setup changed"),
  ])
  const effects = gatewayEffects(() => gateway.client, wait, panelNow)
  const { said, follower } = told()
  const stop = effects.follow("00000000-0000-4000-8000-000000000001", follower)
  await settle()
  expect(said).toEqual([{ failed: "configuration-changed", cause: expect.anything() }])
  expect(wait).toHaveBeenCalledExactlyOnceWith(FOLLOW_RETRY_MS)
  expect(gateway.opens).toHaveLength(0)
  waited.resolve()
  await settle()
  expect(gateway.opens).toHaveLength(1)
  gateway.opens[0]!.handlers.view({ cursor: cursor("1"), view: gatewayView() })
  expect(said.at(-1)).toEqual({
    view: expect.objectContaining({
      conversationId: "00000000-0000-4000-8000-000000000001",
    }),
  })
  // A subscription the gateway ends is a failure too: said, and tried again.
  gateway.opens[0]!.handlers.ended({
    reason: "refused",
    code: "conversation_state_unreadable",
  })
  expect(said.at(-1)).toMatchObject({ failed: "state-unreadable" })
  expect(wait).toHaveBeenCalledTimes(2)
  stop()
})

it("P3: stops trying for a conversation somebody deleted", async () => {
  const wait = vi.fn(() => Promise.resolve())
  const gateway = subscribing([new NessaRpcError("conversation_deleted", "deleted")])
  const effects = gatewayEffects(() => gateway.client, wait, panelNow)
  const { said, follower } = told()
  effects.follow("00000000-0000-4000-8000-000000000001", follower)
  await settle()
  expect(said).toEqual([{ failed: "deleted", cause: expect.anything() }])
  expect(wait).not.toHaveBeenCalled()
})

it("P4: closes a subscription answered after its follow was stopped, and tells nothing of it", async () => {
  const answered = deferred<void>()
  const gateway = subscribing([answered.promise])
  const effects = effectsOf(() => gateway.client)
  const { said, follower } = told()
  const stop = effects.follow("00000000-0000-4000-8000-000000000001", follower)
  await settle()
  stop()
  answered.resolve()
  await settle()
  expect(gateway.opens).toHaveLength(1)
  expect(gateway.opens[0]!.close).toHaveBeenCalledOnce()
  gateway.opens[0]!.handlers.view({ cursor: cursor("1"), view: gatewayView() })
  expect(said).toEqual([])
})

it("P4: a follow stopped before its open is answered is closed before the next follow subscribes", async () => {
  // The first send of a new tab follows, then follows again after the send:
  // the second subscribe must not reach the gateway while the first is live,
  // or it is refused as a duplicate (subscription_duplicate).
  const answered = deferred<void>()
  const closed = deferred<void>()
  const gateway = subscribing([answered.promise], () => closed.promise)
  const effects = effectsOf(() => gateway.client)
  const first = told()
  const second = told()
  const stopFirst = effects.follow("00000000-0000-4000-8000-000000000001", first.follower)
  await settle()
  // Its caller stops it, then follows again (the store's one rule, P8).
  stopFirst()
  const stop = effects.follow("00000000-0000-4000-8000-000000000001", second.follower)
  await settle()
  expect(gateway.log).toEqual(["subscribe 00000000-0000-4000-8000-000000000001"])
  answered.resolve()
  await settle()
  // Answered, and being closed: still only the one subscribe.
  expect(gateway.opens[0]!.close).toHaveBeenCalledOnce()
  expect(gateway.log).toEqual(["subscribe 00000000-0000-4000-8000-000000000001"])
  closed.resolve()
  await settle()
  expect(gateway.log).toEqual([
    "subscribe 00000000-0000-4000-8000-000000000001",
    "closed s1",
    "subscribe 00000000-0000-4000-8000-000000000001",
  ])
  gateway.opens[1]!.handlers.view({ cursor: cursor("1"), view: gatewayView() })
  expect(second.said).toHaveLength(1)
  expect(first.said).toEqual([])
  stop()
})

it("P8: a follow is stopped only by its own function: following the conversation again leaves it to its caller", async () => {
  const gateway = subscribing()
  const effects = effectsOf(() => gateway.client)
  const first = told()
  const stopFirst = effects.follow("00000000-0000-4000-8000-000000000001", first.follower)
  await settle()
  expect(gateway.opens).toHaveLength(1)
  // Its caller replaces it by stopping it first; the effects do not.
  const stopSecond = effects.follow(
    "00000000-0000-4000-8000-000000000001",
    told().follower,
  )
  await settle()
  expect(gateway.opens[0]!.close).not.toHaveBeenCalled()
  gateway.opens[0]!.handlers.view({ cursor: cursor("1"), view: gatewayView() })
  expect(first.said).toHaveLength(1)
  stopFirst()
  stopSecond()
})

it("asks nobody which agent to use while there is no gateway to create on", async () => {
  const chosenAgent = vi.fn(async () => "codex")
  const effects = gatewayEffects(() => null, unexpectedWait, panelNow, chosenAgent)
  expect(() => effects.create("00000000-0000-4000-8000-000000000001")).toThrow(
    ConversationUnavailableError,
  )
  expect(chosenAgent).not.toHaveBeenCalled()
})

it("asks the host again after a failed answer instead of keeping the failure", async () => {
  // Every conversation is created through this, so a remembered rejection is
  // not one lost answer — it is a panel that can no longer start, send, close
  // or answer a permission until it is restarted.
  const create = vi.fn(async ({ conversationId }: { conversationId: string }) => ({
    conversationId,
  }))
  let asked = 0
  const chosenAgent = async () => {
    asked += 1
    if (asked === 1) throw new Error("the host module would not load")
    return "codex"
  }
  const effects = gatewayEffects(
    () => clientAnswering({ "conversation.create": create }),
    unexpectedWait,
    panelNow,
    chosenAgent,
  )
  await expect(effects.create("00000000-0000-4000-8000-000000000001")).rejects.toThrow(
    "the host module would not load",
  )
  expect(create).not.toHaveBeenCalled()
  await effects.create("00000000-0000-4000-8000-000000000001")
  expect(asked).toBe(2)
  expect(create).toHaveBeenCalledWith({
    requestId: expect.any(String),
    conversationId: "00000000-0000-4000-8000-000000000001",
    agent: "codex",
  })
})

it("sends the creation over the session of the moment, not the one checked first", async () => {
  // Asking the host is a round trip, and a session retired inside it must not
  // be the one this create goes out on.
  const retired = vi.fn()
  const live = vi.fn(async ({ conversationId }: { conversationId: string }) => ({
    conversationId,
  }))
  let current = retired
  const effects = gatewayEffects(
    () => clientAnswering({ "conversation.create": current }),
    unexpectedWait,
    panelNow,
    async () => {
      current = live
      return undefined
    },
  )
  await effects.create("00000000-0000-4000-8000-000000000001")
  expect(retired).not.toHaveBeenCalled()
  expect(live).toHaveBeenCalledOnce()
})

/**
 * What a follow refused with `error` says it was translated from: the
 * panel's word and its cause. Stopped once told, so it tries nothing again.
 */
const reading = async (error: unknown, client = subscribing([error as Error]).client) => {
  const effects = effectsOf(() => client)
  return new Promise<unknown>((done) => {
    const stop = effects.follow("00000000-0000-4000-8000-000000000001", {
      view: () => done(new Error("a view was told")),
      failed: (_reason, cause) => {
        stop()
        done(cause)
      },
    })
  })
}

it.each([
  // The gateway lost the configuration this conversation was created against:
  // the one read failure this panel has a separate word for.
  ["conversation_configuration_changed", "configuration-changed"],
  // And the gateway not being able to read what it saved, which it caches and
  // answers every later read from — so there is nothing left to keep trying.
  ["conversation_state_unreadable", "state-unreadable"],
  // Known codes with nothing extra to tell somebody watching a stale transcript.
  ["conversation_not_found", "unavailable"],
  ["agent_not_configured", "unavailable"],
  ["conversation_storage_unavailable", "unavailable"],
  ["conversation_capacity", "unavailable"],
  ["audit_unavailable", "unavailable"],
  ["invalid_request", "unavailable"],
] as const)(
  "turns the gateway's refused follow %s into the panel's own word",
  async (code, reason) => {
    // The gateway sends the code as the message too, which is exactly the
    // coincidence nothing may depend on: the message here names another code
    // entirely and only the typed one is read.
    const error = await reading(
      new NessaRpcError(code, "conversation_configuration_changed"),
    )
    expect(error).toBeInstanceOf(ConversationReadFailedError)
    expect(error).toMatchObject({ reason })
  },
)

it.each([
  ConversationErrorCode.TemporarilyUnavailable,
  ConversationErrorCode.AgentStartupDeadline,
] as const)(
  "promises no recovery for %s, which the gateway also sends for a blocked conversation",
  async (code) => {
    // Both read as "not yet" and usually are. But `ConversationService` retains
    // a conversation's slot when a failed launch could not be confirmed stopped
    // — `a_startup_deadline_with_unconfirmed_cleanup_retains_its_slot` asserts
    // the provider is never attempted again — and an adapter panic during
    // opening reaches `temporarily_unavailable` the same way. The gateway
    // cannot tell the two apart in the code it sends, so neither may this.
    const error = await reading(new NessaRpcError(code, code))
    expect(error).toMatchObject({ reason: "unavailable" })
  },
)

it("does not read a code this build has never heard of as one it has", async () => {
  for (const cause of [
    // A code from a newer gateway, whose message is a code the panel *does*
    // have a word for: nothing about a read is decided by a string.
    new NessaRpcError("quantum_flux", "conversation_configuration_changed"),
    new NessaRpcError("", "temporarily_unavailable"),
    // The reason the wire's code is narrowed before it is looked up, rather
    // than indexed with as it arrived: these are members of every object, and
    // the values behind them are truthy and are not reasons.
    new NessaRpcError("constructor", "constructor"),
    new NessaRpcError("toString", "toString"),
  ]) {
    const error = await reading(cause)
    expect(error).toBeInstanceOf(ConversationReadFailedError)
    expect(error).toMatchObject({ reason: "unavailable", cause })
  }
})

it("gives a read with no wire answer at all the same honest word", async () => {
  // A dropped connection, a request that timed out, a view the client would not
  // validate, and no session to ask: none of them is a view, and none of them
  // claims more than that.
  for (const cause of [
    new Error("connection closed"),
    new TypeError("Conversation view is malformed"),
  ]) {
    expect(await reading(cause)).toMatchObject({ reason: "unavailable", cause })
  }
  const offline = await reading(undefined, null as unknown as ChatConnection)
  expect(offline).toBeInstanceOf(ConversationReadFailedError)
  expect(offline).toMatchObject({ reason: "unavailable" })
})

/** The original bytes, described as they are uploaded. */
const file = { digest: `sha256:${"ab".repeat(32)}`, mimeType: "image/heic", size: 3 }
/** What the gateway stored them as. */
const stored = {
  digest: `sha256:${"ef".repeat(32)}`,
  mimeType: "image/jpeg" as const,
  size: 2,
}
const ticket = "cd".repeat(32)
const bytes = new Blob(["raw"], { type: "image/heic" })
/** A signal nobody aborts. */
const live = () => new AbortController().signal
const owed = async ({ requestId }: { requestId: string }) => ({
  requestId,
  state: "upload_required" as const,
  ticket,
  expiresAtMs: 1,
  digest: null,
  mimeType: null,
  size: null,
})
const keeping =
  (kept: { digest: string; mimeType: string; size: number }) =>
  async ({ requestId }: { requestId: string }) => ({
    requestId,
    state: "stored" as const,
    ticket: null,
    expiresAtMs: null,
    ...kept,
  })
const refusedUpload = (code: string) =>
  new Refusal("PUT /attachments", code, "unknown", { message: code, listed: true })
function staging(
  {
    begin,
    upload = vi.fn(),
  }: { begin: NonNullable<Answers["attachment.begin"]>; upload?: unknown },
  wait: (ms: number) => Promise<void> = unexpectedWait,
) {
  const { calls } = answeringClient({ "attachment.begin": begin })
  return gatewayEffects(
    () => ({ ...calls, files: { upload } }) as unknown as ChatConnection,
    wait,
    panelNow,
  )
}

it("holds every message bound the model keeps to the one the protocol generated", () => {
  // Two sets of constants on purpose — the conversation model does not import a
  // client SDK — and this adapter, which sees both, is where they are held to
  // each other. The client's side of each is generated from
  // `protocol/product/v1.json`, so a schema change that nobody carried into the
  // model fails here rather than at the gateway.
  expect([...STORED_IMAGE_TYPES]).toEqual([...IMAGE_ATTACHMENT_TYPES])
  expect(MAX_SEND_IMAGES).toBe(MAX_MESSAGE_IMAGES)
  expect(MAX_SEND_TOTAL_IMAGE_BYTES).toBe(MAX_MESSAGE_IMAGE_BYTES)
  // What one file may weigh to be attached at all is the upload path's bound.
  expect(MAX_ATTACHMENT_BYTES).toBe(MAX_UPLOAD_BYTES)
  expect(MAX_SEND_FILES).toBe(MAX_MESSAGE_FILES)
  expect(MAX_FILE_PATH_BYTES).toBe(MAX_FILE_PATH_BYTES_WIRE)
})

it("refuses locally exactly the paths the published rule refuses", () => {
  // The model states the path rule in its own terms, because it does not
  // import a client SDK, and the client compiles the one the schema publishes.
  // Two statements of one rule is how the client came to accept a C1 control
  // the gateway refused — and a message refused as `invalid_request` shows no
  // sentence of its own, so that gap said nothing at all. This is where they
  // are held to each other.
  for (const path of [
    "/a",
    "/Users/ada/report.pdf",
    "/Users/ada/report (final) 100%.pdf",
    "/Users/ada/2026-09-20 10:30.txt",
    "/Users/ada/отчёт.pdf",
    "/Users/ada/.zshrc",
    "/Users/ada/...",
    "",
    "report.pdf",
    "./report.pdf",
    "/Users/ada/a]b.pdf",
    "/Users/ada/[x/report.pdf",
    "/Users/ada/a\nb.pdf",
    "/Users/ada/a\u0000b.pdf",
    "/Users/ada/a\u0085b.pdf",
    "/Users/ada/a\u009fb.pdf",
    "/Users/ada/a\u007fb.pdf",
    "/",
    "/Users/ada/",
    "//Users/ada/report.pdf",
    "/Users//ada/report.pdf",
    "/Users/ada/..",
    "/Users/../etc/passwd",
    "/Users/./ada/report.pdf",
    `/${"a".repeat(4096)}`,
    `/${"a".repeat(4095)}`,
  ])
    expect([path, linkablePath(path)]).toEqual([
      path,
      linkedFileProblem({ path }) === undefined,
    ])
})

it("forwards a message's images and files with its text, for send and steer alike", async () => {
  const receipt = {
    executionId: "execution",
    disposition: "queued",
  } as const
  const send = vi.fn((_sent: object) => receipt)
  const steer = vi.fn((_sent: object) => receipt)
  const effects = effectsAnswering({
    "conversation.send": send,
    "conversation.steer": steer,
  })
  const linked = { path: "/Users/ada/report.pdf" }
  const submission = prepareSubmission({
    mode: "queued",
    conversationId: "00000000-0000-4000-8000-000000000001",
    executionId: "execution",
    requestId: "action",
    text: "",
    attachments: [stored],
    files: [linked],
  })
  await effects.submit(submission)
  const steering = prepareSubmission({ ...submission, mode: "steering" })
  await effects.submit(steering)
  const sent = {
    conversationId: "00000000-0000-4000-8000-000000000001",
    executionId: "execution",
    requestId: "action",
    text: "",
    attachments: [stored],
    files: [linked],
  }
  expect(send).toHaveBeenCalledExactlyOnceWith(sent)
  expect(steer).toHaveBeenCalledExactlyOnceWith(sent)
})

it.each([
  ["image_input_unsupported", "image-input-unsupported"],
  ["attachment_not_found", "attachment-not-found"],
  ["attachment_unavailable", "attachment-unavailable"],
  ["conversation_not_found", "conversation-not-found"],
  ["conversation_capacity", "conversation-capacity"],
  ["deferred_source_unavailable", "source-gone"],
  ["deferred_source_changed", "source-changed"],
  ["agent_not_configured", "agent-not-configured"],
  ["agent_startup_deadline", "agent-startup-deadline"],
  ["invalid_request", "invalid-request"],
] as const)(
  "turns the gateway's pre-admission refusal %s into a typed refusal, for send and steer",
  async (code, reason) => {
    const refuse = () => {
      throw refusing(code)
    }
    const effects = effectsAnswering({
      "conversation.send": refuse,
      "conversation.steer": refuse,
    })
    const submission = prepareSubmission({
      mode: "queued",
      conversationId: "00000000-0000-4000-8000-000000000001",
      executionId: "execution",
      requestId: "action",
      text: "look",
      attachments: [stored],
      files: [],
    })
    for (const mode of ["queued", "steering"] as const) {
      const error = await settling(
        effects.submit(prepareSubmission({ ...submission, mode })),
      )
      expect(error).toBeInstanceOf(SubmissionRefusedError)
      expect(error).toMatchObject({ reason })
    }
  },
)

const aMessage = () =>
  prepareSubmission({
    mode: "queued",
    conversationId: "00000000-0000-4000-8000-000000000001",
    executionId: "execution",
    requestId: "action",
    text: "look",
    attachments: [],
    files: [],
  })

it("reports a message that was never prepared as a certain refusal", async () => {
  const effects = effectsAnswering({})
  const unprepared = {
    mode: "queued",
    conversationId: "00000000-0000-4000-8000-000000000001",
    executionId: "execution",
    requestId: "action",
    text: "look",
    attachments: [],
    files: [],
  }
  const error = await settling(
    effects.submit(unprepared as unknown as ReturnType<typeof prepareSubmission>),
  )
  expect(error).toBeInstanceOf(SubmissionRefusedError)
  expect(error).toMatchObject({ reason: "invalid-request" })
  expect((error as Error).message).toMatch(/prepared/)
})

it.each([
  ["a lost answer", losing()],
  [
    "a refusal nobody can vouch for",
    refusing("attachment_not_found", { applied: "unknown" }),
  ],
])("reads %s to a send as no refusal", async (_name, failure) => {
  const effects = effectsAnswering({
    "conversation.send": () => {
      throw failure
    },
  })
  const error = await settling(
    effects.submit(
      prepareSubmission({
        mode: "queued",
        conversationId: "00000000-0000-4000-8000-000000000001",
        executionId: "execution",
        requestId: "action",
        text: "look",
        attachments: [],
        files: [],
      }),
    ),
  )
  expect(error).toBeInstanceOf(Error)
  expect(error).not.toBeInstanceOf(SubmissionRefusedError)
  expect(error).toMatchObject({
    message: "Conversation command failed",
    cause: { applied: "unknown" },
  })
})

it("sends a message whose answer was lost again under the IDs it had, and takes the answer that comes", async () => {
  let tries = 0
  const send = vi.fn((_sent: object) => {
    tries += 1
    if (tries === 1) throw losing()
    return { executionId: "execution", disposition: "queued" as const }
  })
  const effects = effectsAnswering({ "conversation.send": send })
  await effects.submit(aMessage())
  expect(send).toHaveBeenCalledTimes(2)
  expect(send.mock.calls[1]).toEqual(send.mock.calls[0])
})

it("does not call a message refused when an earlier try of it may have arrived", async () => {
  let tries = 0
  const effects = effectsAnswering({
    "conversation.send": () => {
      tries += 1
      throw tries === 1 ? losing() : refusing("agent_startup_deadline")
    },
  })
  const error = await settling(effects.submit(aMessage()))
  expect(tries).toBe(2)
  expect(error).toBeInstanceOf(Error)
  expect(error).not.toBeInstanceOf(SubmissionRefusedError)
  expect(error).toMatchObject({ cause: { applied: "unknown" } })
})

it.each([
  ["not_connected", "no", true],
  ["not_connected", "unknown", false],
  ["too_large", "no", false],
] as const)(
  "reads a send that ended as %s, applied %s",
  async (reason, applied, unavailable) => {
    const send = () =>
      Promise.reject(new CallFailed("conversation.send", reason, applied))
    const effects = effectsOf(() => ({ chat: { send } }) as unknown as ChatConnection)
    const error = await settling(effects.submit(aMessage()))
    expect(error instanceof ConversationUnavailableError).toBe(unavailable)
    expect(error).toBeInstanceOf(Error)
  },
)

it("sends each control as its own call, with exactly what it was given", async () => {
  const conversationId = "00000000-0000-4000-8000-000000000001"
  const { calls, chat, asked } = answeringClient({
    "conversation.stop": ({ requestId }) => ({ requestId, stage: "accepted" }),
    "conversation.remove": applied,
    "conversation.answer": applied,
    "conversation.cancel": applied,
    "conversation.close": applied,
    "conversation.reorder": ({ requestId }) => ({ requestId, outcome: "applied" }),
    "conversation.setApprovalMode": ({ requestId, mode }) => ({ requestId, mode }),
  })
  const effects = effectsOf(() => ({ ...calls, chat }) as unknown as ChatConnection)
  const [turn] = executionTargets({
    conversationId,
    messages: [],
    pending: [{ executionId: "execution" }],
  })
  await effects.stop(turn!)
  await effects.remove(turn!)
  await effects.answer(reviewTarget(), "option")
  await effects.cancel(reviewTarget())
  await effects.close(conversationId)
  await effects.reorder(conversationId, ["second", "first"])
  await expect(effects.setApprovalMode(conversationId, "auto")).resolves.toBe("auto")
  const sent = { conversationId, requestId: expect.any(String) }
  const review = {
    ...sent,
    executionId: "execution",
    permissionId: "permission",
    review: "0".repeat(32),
  }
  expect(asked).toEqual([
    { method: "conversation.stop", params: { ...sent, executionId: "execution" } },
    { method: "conversation.remove", params: { ...sent, executionId: "execution" } },
    { method: "conversation.answer", params: { ...review, optionId: "option" } },
    {
      method: "conversation.cancel",
      params: { ...review, reason: "Dismissed from the conversation panel" },
    },
    { method: "conversation.close", params: sent },
    {
      method: "conversation.reorder",
      params: { ...sent, executionIds: ["second", "first"] },
    },
    { method: "conversation.setApprovalMode", params: { ...sent, mode: "auto" } },
  ])
})

it("stops reading a review and a question once nobody follows the conversation", async () => {
  const gateway = subscribing()
  const signals: (AbortSignal | undefined)[] = []
  const read = (_what: object, options?: { signal?: AbortSignal }) => {
    signals.push(options?.signal)
    return new Promise(() => {})
  }
  Object.assign(gateway.client, { chat: { readReview: read, readQuestion: read } })
  const stop = effectsOf(() => gateway.client).follow(
    gatewayView().conversationId,
    told().follower,
  )
  await settle()
  const key = "0123456789abcdef0123456789abcdef"
  gateway.opens[0]!.handlers.view({
    cursor: cursor("1"),
    view: {
      ...gatewayView(),
      permissions: [{ review: key, origin: "harness", toolName: "Write" }],
      questions: [{ question: key, message: "Which environment?" }],
    },
  })
  await settle()
  expect(signals.map((signal) => signal?.aborted)).toEqual([false, false])
  stop()
  expect(signals.map((signal) => signal?.aborted)).toEqual([true, true])
})

const answerRefused = (code: string, selectionState: string) =>
  refusing(code, {
    applied: selectionState === "pending" ? "no" : "unknown",
    details: { selectionState },
  })

/** What the client says about a control it refused, by wire code.
 *
 * A control resolves its conversation before anything is dispatched, so it
 * meets exactly the refusals a creation meets and meets them just as early:
 * `conversation_not_found` is therefore `refused` — the gateway does not have
 * this conversation, so nothing was done — rather than an outcome nobody can
 * describe. `attachment_cleanup_unavailable` is the one that genuinely stays
 * unknown, because the close itself may already have applied.
 *
 * The message is the refusal's own sentence where the client has one, and the
 * general one where it does not: `invalid_request` has nothing to add beyond
 * what the sentence already says, and a cleanup failure is not a refusal at
 * all.
 */
const CONTROL_REFUSED =
  "Conversation control did not return a trustworthy acknowledgement"

it.each([
  [
    "attachment_cleanup_unavailable",
    "attachment-cleanup-unavailable",
    "unknown",
    CONTROL_REFUSED,
  ],
  [
    "agent_startup_deadline",
    "agent-startup-deadline",
    "refused",
    "The agent was still starting and ran out of time, so nothing was sent. Starting it is slowest the first time after an install or update, while the operating system scans the runtime. Retry normally succeeds once the runtime is warm.",
  ],
  ["conversation_not_found", "conversation-not-found", "refused", CONTROL_REFUSED],
  ["invalid_request", "invalid-request", "refused", CONTROL_REFUSED],
] as const)(
  "turns the gateway's control failure %s into the panel's own word for it, with its outcome",
  async (code, reason, outcome, message) => {
    const refuse = () => {
      throw refusing(code, { applied: outcome === "refused" ? "no" : "unknown" })
    }
    const effects = effectsAnswering({
      "conversation.close": refuse,
      "conversation.remove": refuse,
      "conversation.stop": refuse,
      "conversation.answer": refuse,
      "conversation.answerQuestion": refuse,
      "conversation.cancel": refuse,
      "conversation.reorder": refuse,
      "conversation.setApprovalMode": refuse,
      "conversation.archive": refuse,
      "conversation.unarchive": refuse,
    })
    const turn = executionTargets({
      conversationId: "00000000-0000-4000-8000-000000000001",
      messages: [],
      pending: [{ executionId: "execution" }],
    })[0]!
    const controls = [
      () => effects.close("00000000-0000-4000-8000-000000000001"),
      () => effects.remove(turn),
      () => effects.stop(turn),
      () => effects.answer(reviewTarget(), "option"),
      () => effects.answerQuestion(askTarget(), null),
      () => effects.cancel(reviewTarget()),
      () => effects.reorder("00000000-0000-4000-8000-000000000001", ["execution"]),
      () => effects.setApprovalMode("00000000-0000-4000-8000-000000000001", "ask"),
      () => effects.archive("00000000-0000-4000-8000-000000000001", true),
      () => effects.archive("00000000-0000-4000-8000-000000000001", false),
    ]
    for (const control of controls) {
      const error = await control().catch((error: unknown) => error)
      expect(error).toBeInstanceOf(ControlFailedError)
      // The reason and the outcome, as two facts: the same reason can arrive
      // either way, so neither may be read out of the other.
      expect(error).toMatchObject({ reason, outcome })
      // A control the gateway refused says why, in the client's own words,
      // where the client has a sentence for that refusal. Where it has none,
      // the general text stands; what the panel does with either is the
      // application's to decide.
      expect((error as Error).message).toBe(message)
    }
  },
)

it("keeps a cleanup failure's reason even though the close itself may have applied", async () => {
  const effects = effectsAnswering({
    "conversation.close": () => {
      throw refusing("attachment_cleanup_unavailable", { applied: "unknown" })
    },
  })
  const error = await effects
    .close("00000000-0000-4000-8000-000000000001")
    .catch((error: unknown) => error)
  expect(error).toMatchObject({
    reason: "attachment-cleanup-unavailable",
    outcome: "unknown",
  })
})

const answeredWith = (error: Error) =>
  settling(
    effectsAnswering({
      "conversation.answer": () => {
        throw error
      },
    }).answer(reviewTarget(), "option"),
  )

it.each([
  // The gateway sends an ordinary diagnostic code beside a pending review; the
  // server's own test pairs it with `audit_unavailable`. Two of these have no
  // word here at all, and the review's state is certain in every one of them.
  ["audit_unavailable", undefined],
  ["stale_permission", undefined],
  ["conversation_not_found", "conversation-not-found"],
] as const)(
  "reports a review the gateway left pending as refused, under %s",
  async (code, reason) => {
    const error = await answeredWith(answerRefused(code, "pending"))
    expect(error).toBeInstanceOf(ControlFailedError)
    // The reason may be unknown; what became of the review is not, and a code
    // with no word for it must not take the outcome down with it.
    expect(error).toMatchObject({ reason, outcome: "refused" })
  },
)

it("reports a review the gateway consumed as applied, not as an untrustworthy answer", async () => {
  const error = await answeredWith(answerRefused("audit_unavailable", "consumed"))
  expect(error).toMatchObject({ reason: undefined, outcome: "applied" })
})

it("does not read a review taken while access was raised as the access having changed", async () => {
  const effects = effectsAnswering({
    "conversation.setApprovalMode": () => {
      throw answerRefused("audit_unavailable", "consumed")
    },
  })
  const error = await settling(
    effects.setApprovalMode("00000000-0000-4000-8000-000000000001", "full"),
  )
  expect(error).toBeInstanceOf(Error)
  expect(error).not.toBeInstanceOf(ControlFailedError)
  expect(error).toMatchObject({ message: CONTROL_REFUSED })
})

it("leaves a review whose state the gateway could not prove genuinely unknown", async () => {
  const error = await answeredWith(answerRefused("audit_unavailable", "unknown"))
  expect(error).toBeInstanceOf(Error)
  expect(error).not.toBeInstanceOf(ControlFailedError)
  expect(error).toMatchObject({ message: CONTROL_REFUSED, cause: { applied: "unknown" } })
})

it("gives every code the gateway refuses before a message's work a word of its own", async () => {
  const timing = readFileSync(
    "crates/nessa-conversation/src/application/error_timing.rs",
    "utf8",
  )
  const before = timing.slice(timing.indexOf("match code {"), timing.indexOf("=> true"))
  const codes = [...before.matchAll(/Code::(\w+)/gu)].map(([, name]) => name!)
  expect(codes.length).toBeGreaterThan(40)
  for (const name of codes) {
    const code = ConversationErrorCode[name as keyof typeof ConversationErrorCode]
    expect(code, name).toBeDefined()
    if (code.startsWith("mcp_")) continue
    const effects = effectsAnswering({
      "conversation.send": () => {
        throw refusing(code)
      },
    })
    const error = await effects
      .submit(
        prepareSubmission({
          mode: "queued",
          conversationId: "00000000-0000-4000-8000-000000000001",
          executionId: "execution",
          requestId: "action",
          text: "look",
          attachments: [],
          files: [],
        }),
      )
      .catch((error: unknown) => error)
    expect(
      error,
      `${code} is refused before admission with no word for it`,
    ).toBeInstanceOf(SubmissionRefusedError)
  }
})

it("gives a control failure this build has no word for no reason of its own", async () => {
  const effects = effectsAnswering({
    "conversation.close": () => {
      throw refusing("quantum_flux", { applied: "unknown" })
    },
  })
  const error = await settling(effects.close("00000000-0000-4000-8000-000000000001"))
  expect(error).toBeInstanceOf(Error)
  expect(error).not.toBeInstanceOf(ControlFailedError)
  expect(error).toMatchObject({ message: CONTROL_REFUSED, cause: { applied: "unknown" } })
})

it("refuses an unopenable conversation in the panel's words, once, for every waiter", async () => {
  // `create` is the prerequisite of both a send and a control, and is joined
  // across callers; every one of them gets the same translated refusal.
  const create = vi.fn(() => {
    throw refusing("agent_startup_deadline")
  })
  const effects = effectsAnswering({ "conversation.create": create })
  const failures = await Promise.all(
    [
      effects.create("00000000-0000-4000-8000-000000000001"),
      effects.create("00000000-0000-4000-8000-000000000001"),
    ].map((pending) => pending.catch((error: unknown) => error)),
  )
  expect(create).toHaveBeenCalledOnce()
  for (const error of failures) {
    expect(error).toBeInstanceOf(SubmissionRefusedError)
    expect(error).toMatchObject({ reason: "agent-startup-deadline" })
    // The client's long sentence about a cold runtime, not a word from here.
    expect((error as Error).message).toMatch(/still starting and ran out of time/)
  }
})

it("uploads nothing when the conversation already holds the bytes, and answers with its reference", async () => {
  const begin = vi.fn(keeping(stored))
  const upload = vi.fn()
  expect(
    await staging({ begin, upload }).stageAttachment(
      "00000000-0000-4000-8000-000000000001",
      file,
      bytes,
      live(),
    ),
  ).toEqual(stored)
  expect(begin).toHaveBeenCalledExactlyOnceWith({
    conversationId: "00000000-0000-4000-8000-000000000001",
    requestId: expect.any(String),
    ...file,
  })
  expect(upload).not.toHaveBeenCalled()
})

it("uploads the original bytes under the ticket and answers with what was stored", async () => {
  const begin = vi.fn(owed)
  const upload = vi.fn(async () => stored)
  const reference = await staging({ begin, upload }).stageAttachment(
    "00000000-0000-4000-8000-000000000001",
    file,
    bytes,
    live(),
  )
  expect(upload).toHaveBeenCalledExactlyOnceWith(
    { ticket, mimeType: "image/heic", bytes },
    { signal: expect.any(AbortSignal) },
  )
  // The gateway's reference, not a restatement of what was uploaded.
  expect(reference).toEqual(stored)
  expect(reference.digest).not.toBe(file.digest)
})

it.each([
  ["a file that is not an image", { mimeType: "application/pdf" }, "unsupported-image"],
  [
    "an image the gateway left in an encoding no message names",
    { mimeType: "image/heic" },
    "unsupported-image",
  ],
  // Two different facts, and the tile offers a retry for neither — but it says
  // something different for each, so a readable 6 MiB PNG is not reported as a
  // format the gateway could not read.
  [
    "a readable image over the protocol's image bound",
    { size: MAX_IMAGE_ATTACHMENT_BYTES + 1 },
    "too-large",
  ],
  // Neither fact: the gateway answered something this window cannot use at all.
  ["a reference that is malformed", { digest: "sha256:NOPE" }, "rejected"],
] as const)(
  "does not hand a message %s, however validly it was stored",
  async (_name, change, reason) => {
    const kept = { ...stored, ...change }
    for (const attachments of [
      { begin: keeping(kept) },
      { begin: owed, upload: async () => kept },
    ])
      await expect(
        staging(attachments).stageAttachment(
          "00000000-0000-4000-8000-000000000001",
          file,
          bytes,
          live(),
        ),
      ).rejects.toMatchObject({ reason })
  },
)

it("keeps an image at exactly the protocol's bound", async () => {
  const kept = { ...stored, size: MAX_IMAGE_ATTACHMENT_BYTES }
  expect(
    await staging({ begin: owed, upload: async () => kept }).stageAttachment(
      "00000000-0000-4000-8000-000000000001",
      file,
      bytes,
      live(),
    ),
  ).toEqual(kept)
})

it.each([
  ["unsupported_image", "unsupported-image"],
  ["image_too_large", "too-large"],
  ["image_input_unsupported", "image-input-unsupported"],
  ["upload_interrupted", "interrupted"],
  ["attachment_not_kept", "interrupted"],
  ["upload_unresolved", "interrupted"],
  ["upload_timeout", "interrupted"],
  ["ticket_invalid", "unavailable"],
  ["storage_unavailable", "unavailable"],
  ["audit_unavailable", "unavailable"],
  ["size_mismatch", "rejected"],
  ["digest_mismatch", "rejected"],
  ["constructor", "rejected"],
  [new CallFailed("PUT /attachments", "cancelled", "unknown"), "interrupted"],
  [new CallFailed("PUT /attachments", "timed_out", "unknown"), "interrupted"],
  [new CallFailed("PUT /attachments", "lost", "unknown"), "unavailable"],
  [new CallFailed("PUT /attachments", "not_connected", "no"), "unavailable"],
  [new CallFailed("PUT /attachments", "unreadable", "unknown"), "rejected"],
  [new TypeError("Media type must be lowercase, without parameters"), "rejected"],
] as const)("maps an upload that failed as %s to %s", async (failure, reason) => {
  const cause = typeof failure === "string" ? refusedUpload(failure) : failure
  const upload = vi.fn(() => Promise.reject(cause))
  const error = await staging({ begin: owed, upload })
    .stageAttachment("00000000-0000-4000-8000-000000000001", file, bytes, live())
    .catch((error: unknown) => error)
  expect(error).toBeInstanceOf(AttachmentStagingError)
  expect(error).toMatchObject({ reason, cause })
  // Every one of these spends the ticket or leaves it unknown: no second PUT.
  expect(upload).toHaveBeenCalledOnce()
})

/** A backoff the test ends by hand: each wait is a promise it resolves. */
function manualWait() {
  const waits: { ms: number; done: () => void }[] = []
  const asked = { next: () => {} }
  const wait = (ms: number) =>
    new Promise<void>((done) => {
      waits.push({ ms, done })
      asked.next()
    })
  /** Resolves once the adapter is waiting for the `count`th time. */
  const reached = (count: number) =>
    new Promise<void>((resolve) => {
      const check = () => (waits.length >= count ? resolve() : undefined)
      asked.next = check
      check()
    })
  return { wait, waits, reached }
}
const busy = () => refusedUpload("temporarily_unavailable")

it("offers the same ticket again after a short wait when the gateway had no room", async () => {
  const clock = manualWait()
  const begin = vi.fn(owed)
  const upload = vi
    .fn()
    .mockRejectedValueOnce(busy())
    .mockRejectedValueOnce(busy())
    .mockResolvedValueOnce(stored)
  const staged = staging({ begin, upload }, clock.wait).stageAttachment(
    "00000000-0000-4000-8000-000000000001",
    file,
    bytes,
    live(),
  )
  await clock.reached(1)
  // Nothing is sent again until the wait is over.
  expect(upload).toHaveBeenCalledOnce()
  clock.waits[0]!.done()
  await clock.reached(2)
  expect(upload).toHaveBeenCalledTimes(2)
  clock.waits[1]!.done()
  expect(await staged).toEqual(stored)
  expect(clock.waits.map((wait) => wait.ms)).toEqual(BUSY_RETRY_DELAYS_MS.slice(0, 2))
  // One begin, one ticket: that refusal is the one that does not spend it.
  expect(begin).toHaveBeenCalledOnce()
  expect(upload.mock.calls.map(([sent]) => sent.ticket)).toEqual([ticket, ticket, ticket])
})

it("gives up as busy after a bounded number of tries, and says so on the tile's terms", async () => {
  const clock = manualWait()
  const upload = vi.fn(() => Promise.reject(busy()))
  const staged = staging({ begin: owed, upload }, clock.wait)
    .stageAttachment("00000000-0000-4000-8000-000000000001", file, bytes, live())
    .catch((error: unknown) => error)
  for (let index = 0; index < BUSY_RETRY_DELAYS_MS.length; index++) {
    await clock.reached(index + 1)
    clock.waits[index]!.done()
  }
  expect(await staged).toMatchObject({ reason: "busy" })
  expect(upload).toHaveBeenCalledTimes(BUSY_RETRY_DELAYS_MS.length + 1)
  expect(clock.waits.map((wait) => wait.ms)).toEqual([...BUSY_RETRY_DELAYS_MS])
})

it("stops offering the ticket when the session went away during the wait", async () => {
  const clock = manualWait()
  const upload = vi.fn(() => Promise.reject(busy()))
  let status = "connected"
  const { calls } = answeringClient({ "attachment.begin": owed })
  const effects = gatewayEffects(
    () =>
      ({
        connectionState: { status },
        ...calls,
        files: { upload },
      }) as unknown as ChatConnection,
    clock.wait,
    panelNow,
  )
  const staged = effects
    .stageAttachment("00000000-0000-4000-8000-000000000001", file, bytes, live())
    .catch((error: unknown) => error)
  await clock.reached(1)
  status = "reconnecting"
  clock.waits[0]!.done()
  expect(await staged).toMatchObject({ reason: "unavailable" })
  expect(upload).toHaveBeenCalledOnce()
})

it.each([
  ["attachment_capacity", "busy"],
  ["temporarily_unavailable", "busy"],
  ["attachment_storage_unavailable", "unavailable"],
  ["storage_unavailable", "unavailable"],
  ["audit_unavailable", "unavailable"],
  ["agent_not_configured", "unavailable"],
  ["conversation_not_found", "unavailable"],
  ["image_input_unsupported", "image-input-unsupported"],
  ["conversation_deleted", "conversation-deleted"],
  ["invalid_request", "rejected"],
  ["unexpected", "rejected"],
] as const)("maps a begin the gateway refused as %s to %s", async (refusal, reason) => {
  const upload = vi.fn()
  const begin = () => Promise.reject(refusing(refusal))
  await expect(
    staging({ begin, upload }).stageAttachment(
      "00000000-0000-4000-8000-000000000001",
      file,
      bytes,
      live(),
    ),
  ).rejects.toMatchObject({ reason })
  expect(upload).not.toHaveBeenCalled()
})

it("maps a begin whose answer was lost, without reaching the upload", async () => {
  const upload = vi.fn()
  await expect(
    staging({ begin: () => Promise.reject(losing()), upload }).stageAttachment(
      "00000000-0000-4000-8000-000000000001",
      file,
      bytes,
      live(),
    ),
  ).rejects.toMatchObject({ reason: "unavailable" })
  expect(upload).not.toHaveBeenCalled()
})

it("tells a begin nobody answered in time as a gateway not reached", async () => {
  const upload = vi.fn()
  const late = new CallFailed("attachment.begin", "timed_out", "unknown")
  const beginAttachmentUpload = () => Promise.reject(late)
  const effects = gatewayEffects(
    () =>
      ({
        sessions: { beginAttachmentUpload },
        files: { upload },
      }) as unknown as ChatConnection,
    unexpectedWait,
    panelNow,
  )
  await expect(
    effects.stageAttachment("00000000-0000-4000-8000-000000000001", file, bytes, live()),
  ).rejects.toMatchObject({ reason: "unavailable" })
  expect(upload).not.toHaveBeenCalled()
})

it("stops waiting for a ticket once the file is not wanted", async () => {
  const upload = vi.fn()
  const stopping = new AbortController()
  const begin = vi.fn(() => new Promise<never>(() => {}))
  const staged = staging({ begin, upload })
    .stageAttachment("00000000-0000-4000-8000-000000000001", file, bytes, stopping.signal)
    .catch((error: unknown) => error)
  await vi.waitFor(() => expect(begin).toHaveBeenCalled())
  stopping.abort()
  expect(await staged).toMatchObject({ reason: "interrupted" })
  expect(upload).not.toHaveBeenCalled()
})

it("reports staging with no live connection as unavailable, asking nothing", async () => {
  const begin = vi.fn()
  const offline = effectsOf(() => null)
  await expect(
    offline.stageAttachment("00000000-0000-4000-8000-000000000001", file, bytes, live()),
  ).rejects.toMatchObject({
    reason: "unavailable",
  })
  const reconnecting = effectsOf(
    () =>
      ({
        connectionState: { status: "reconnecting" },
        ...answeringClient({ "attachment.begin": begin }).calls,
      }) as unknown as ChatConnection,
  )
  await expect(
    reconnecting.stageAttachment(
      "00000000-0000-4000-8000-000000000001",
      file,
      bytes,
      live(),
    ),
  ).rejects.toBeInstanceOf(AttachmentStagingError)
  expect(begin).not.toHaveBeenCalled()
})

it("hands the caller's signal to the upload, and stops offering a busy ticket once it is aborted", async () => {
  const begin = vi.fn(owed)
  const stopping = new AbortController()
  const upload = vi.fn(async () => {
    // Removed while the gateway had no room: the wait is not worth taking.
    stopping.abort()
    throw busy()
  })
  const error = await staging({ begin, upload }, unexpectedWait)
    .stageAttachment("00000000-0000-4000-8000-000000000001", file, bytes, stopping.signal)
    .catch((cause: unknown) => cause)
  expect(upload).toHaveBeenCalledExactlyOnceWith(
    { ticket, mimeType: file.mimeType, bytes },
    { signal: stopping.signal },
  )
  expect(error).toBeInstanceOf(AttachmentStagingError)
})

it("lists the gateway's conversations as the panel's summaries", async () => {
  const list = vi.fn(async ({ archived }: { archived?: boolean }) => ({
    conversations: [
      {
        conversationId: "00000000-0000-4000-8000-000000000001",
        title: "Flights to Lisbon",
        preview: "Done.",
        createdAtMs: 1,
        updatedAtMs: 2,
        running: true,
        archived: archived === true,
      },
    ],
    complete: false,
    serverNowMs: SERVER_NOW_MS,
  }))
  const effects = effectsAnswering({ "conversation.list": list })
  await expect(effects.list(false)).resolves.toEqual({
    conversations: [
      {
        conversationId: "00000000-0000-4000-8000-000000000001",
        title: "Flights to Lisbon",
        preview: "Done.",
        updatedAtMs: 2,
        running: true,
        archived: false,
      },
    ],
    // The gateway's word that it left some out is carried, not dropped.
    complete: false,
  })
  expect(list).toHaveBeenLastCalledWith({ archived: false })
  await effects.list(true)
  expect(list).toHaveBeenLastCalledWith({ archived: true })
})

it("turns a refused or impossible list into the same word a stale view uses", async () => {
  const refused = effectsAnswering({
    "conversation.list": () => {
      throw refusing(ConversationErrorCode.ConversationStorageUnavailable)
    },
  })
  const failure = await refused.list(false).catch((error: unknown) => error)
  expect(failure).toBeInstanceOf(ConversationReadFailedError)
  expect((failure as ConversationReadFailedError).reason).toBe("unavailable")
  // No gateway at all rejects the same way rather than throwing synchronously.
  const disconnected = await effectsOf(() => null)
    .list(false)
    .catch((error: unknown) => error)
  expect((disconnected as ConversationReadFailedError).reason).toBe("unavailable")
})

it("archives, unarchives and deletes through the matching client calls", async () => {
  const archive = vi.fn(applied)
  const unarchive = vi.fn(applied)
  const remove = vi.fn(applied)
  const effects = effectsAnswering({
    "conversation.archive": archive,
    "conversation.unarchive": unarchive,
    "conversation.delete": remove,
  })
  await effects.archive("00000000-0000-4000-8000-000000000001", true)
  expect([archive.mock.calls.length, unarchive.mock.calls.length]).toEqual([1, 0])
  await effects.archive("00000000-0000-4000-8000-000000000001", false)
  await effects.delete("00000000-0000-4000-8000-000000000001")
  const sent = {
    requestId: expect.any(String),
    conversationId: "00000000-0000-4000-8000-000000000001",
  }
  expect(archive).toHaveBeenCalledExactlyOnceWith(sent)
  expect(unarchive).toHaveBeenCalledExactlyOnceWith(sent)
  expect(remove).toHaveBeenCalledExactlyOnceWith(sent)
})

it.each([
  [ConversationErrorCode.ConversationNotFound, "no", undefined, "unknown"],
  [
    ConversationErrorCode.ConversationErasureIncomplete,
    "unknown",
    "conversation-erasure-incomplete",
    "unknown",
  ],
  [ConversationErrorCode.AuditUnavailable, "unknown", "deletion-unrecorded", "unknown"],
] as const)(
  "reads a delete answered %s as the panel's own word",
  async (code, applied, reason, outcome) => {
    const effects = effectsAnswering({
      "conversation.delete": () => {
        throw refusing(code, { applied })
      },
    })
    const failure = await effects
      .delete("00000000-0000-4000-8000-000000000001")
      .catch((error: unknown) => error)
    expect(failure).toBeInstanceOf(ControlFailedError)
    expect(failure).toMatchObject({ reason, outcome })
  },
)

it("refuses an archive or delete for certain when there is no gateway connection", async () => {
  const effects = effectsOf(() => null)
  for (const failure of [
    await effects
      .archive("00000000-0000-4000-8000-000000000001", true)
      .catch((error: unknown) => error),
    await effects
      .delete("00000000-0000-4000-8000-000000000001")
      .catch((error: unknown) => error),
  ])
    expect(failure).toMatchObject({ reason: "not-connected", outcome: "refused" })
})

it.each([
  ConversationErrorCode.TemporarilyUnavailable,
  ConversationErrorCode.ConversationStorageUnavailable,
])(
  "leaves a delete answered %s as the client rates it: not vouched for",
  async (code) => {
    const effects = effectsAnswering({
      "conversation.delete": () => {
        throw refusing(code, { applied: "unknown" })
      },
    })
    const failure = await effects
      .delete("00000000-0000-4000-8000-000000000001")
      .catch((error: unknown) => error)
    expect(failure).not.toMatchObject({ outcome: "refused" })
    // Nor read as a delete that happened: no tab is let go on its word.
    const reason = failure instanceof ControlFailedError ? failure.reason : undefined
    expect(deletedAnyway(reason)).toBe(false)
  },
)

it("tells the follower the files its agent published, by what they are held as and not their lease", async () => {
  const gateway = subscribing()
  const effects = effectsOf(() => gateway.client)
  const { said, follower } = told()
  const stop = effects.follow("00000000-0000-4000-8000-000000000001", follower)
  await settle()
  const held = { digest: `sha256:${"a".repeat(64)}`, mimeType: "image/png", size: 3 }
  gateway.opens[0]!.handlers.view({
    cursor: cursor("1"),
    view: {
      ...gatewayView(),
      artifacts: [
        {
          executionId: "run",
          artifactId: "c".repeat(32),
          version: 1,
          source: { kind: "lease", lease: "lease-1" },
          actor: { kind: "agent", person: "owner", surface: "panel", executionId: "run" },
          recordedAt: 0,
          name: "chart.png",
          ...held,
        },
        {
          artifactId: "d".repeat(32),
          version: 1,
          source: { kind: "lease", lease: "lease-1" },
          actor: { kind: "agent", person: "owner", surface: "panel" },
          recordedAt: 0,
          name: "loose.png",
          ...held,
        },
      ],
    },
  })
  expect(said).toEqual([
    {
      view: expect.objectContaining({
        artifacts: [
          { executionId: "run", name: "chart.png", ...held },
          { name: "loose.png", ...held },
        ],
      }),
    },
  ])
  stop()
})

it("tells the follower each note as its row shows it, and nothing it does not", async () => {
  const gateway = subscribing()
  const effects = effectsOf(() => gateway.client)
  const { said, follower } = told()
  const stop = effects.follow("server", follower)
  await settle()
  const left = {
    text: "Mind the deploy window",
    acceptedAtMs: 1_000,
    author: { kind: "grant" as const, surface: "phone" },
  }
  gateway.opens[0]!.handlers.view({
    cursor: cursor("1"),
    view: {
      ...gatewayView(),
      notes: [
        { ...left, messageId: "n1", delivery: "record_only", deliveryState: "recorded" },
        {
          ...left,
          messageId: "n2",
          delivery: "next_turn",
          deliveryState: "assigned",
          executionId: "run-2",
          afterExecutionId: "run-1",
        },
        {
          ...left,
          messageId: "n3",
          delivery: "next_turn",
          deliveryState: "retired",
          retiredReason: "permission_lost",
          afterExecutionId: "run-2",
        },
      ],
    },
  })
  const author = { kind: "grant", surface: "phone" }
  // When it was accepted, what it was left for, and the turn that took it
  // are the gateway's record; the row shows who, where it stands, and what.
  expect(said).toEqual([
    {
      view: expect.objectContaining({
        notes: [
          { id: "n1", text: left.text, author, deliveryState: "recorded" },
          {
            id: "n2",
            text: left.text,
            author,
            deliveryState: "assigned",
            afterExecutionId: "run-1",
          },
          {
            id: "n3",
            text: left.text,
            author,
            deliveryState: "retired",
            retiredReason: "permission_lost",
            afterExecutionId: "run-2",
          },
        ],
      }),
    },
  ])
  stop()
})

it("reads a held file back through the client's verified fetch", async () => {
  const bytes = new Blob(["png"])
  const read = vi.fn(async () => bytes)
  const effects = effectsOf(() => ({ files: { read } }) as unknown as ChatConnection)
  const file = { digest: `sha256:${"a".repeat(64)}`, mimeType: "image/png", size: 3 }
  const signal = new AbortController().signal
  expect(
    await effects.readHeldFile("00000000-0000-4000-8000-000000000001", file, signal),
  ).toBe(bytes)
  expect(read).toHaveBeenCalledExactlyOnceWith(
    { conversationId: "00000000-0000-4000-8000-000000000001", ...file },
    { signal },
  )
  // No gateway to ask: not now, and said in the panel's words.
  await expect(
    effectsOf(() => null).readHeldFile(
      "00000000-0000-4000-8000-000000000001",
      file,
      signal,
    ),
  ).rejects.toMatchObject({ reason: "unavailable" })
})

function reviewTarget() {
  return permissionTargets({
    conversationId: "00000000-0000-4000-8000-000000000001",
    permissions: [
      {
        review: "0".repeat(32),
        executionId: "execution",
        permissionId: "permission",
        options: [{ id: "option" }],
      },
    ],
  })[0]!
}

function askTarget() {
  return questionTargets({
    conversationId: "00000000-0000-4000-8000-000000000001",
    questions: [
      {
        question: "0".repeat(32),
        executionId: "turn",
        questionId: "ask",
        message: "Choose",
        questions: [
          {
            key: "field",
            prompt: "Choose",
            required: false,
            multiSelect: false,
            freeText: true,
            options: [{ value: "value", label: "Value" }],
          },
        ],
      },
    ],
  })[0]!
}

it("passes the captured question target and answers through the gateway adapter", async () => {
  const answerQuestion = vi.fn(applied)
  const effects = effectsAnswering({ "conversation.answerQuestion": answerQuestion })
  const target = askTarget()
  await effects.answerQuestion(target, [{ key: "field", values: ["value"] }])
  await effects.answerQuestion(target, [{ key: "field", values: [], ownWords: "Answer" }])
  await effects.answerQuestion(target, null)
  const sent = {
    requestId: expect.any(String),
    conversationId: "00000000-0000-4000-8000-000000000001",
    executionId: "turn",
    question: "0".repeat(32),
    questionId: "ask",
  }
  expect(answerQuestion.mock.calls).toEqual([
    [
      {
        ...sent,
        choices: [{ key: "field", values: ["value"], ownWords: null }],
      },
    ],
    [
      {
        ...sent,
        choices: [{ key: "field", values: [], ownWords: "Answer" }],
      },
    ],
    [{ ...sent, choices: null }],
  ])
})
