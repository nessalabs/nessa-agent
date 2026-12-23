import { describe, expect, it, vi } from "vitest"

import { permissionTargets } from "../domain/permission-target.js"
import { questionTargets } from "../domain/question-target.js"
import { answeringClient, losing, refusing, type Answers } from "../entrances/testing.js"
import type {
  ConversationPermission,
  ConversationQuestion,
} from "../generated/product.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { CallFailed, Refusal } from "./call-errors.js"
import { clientChat } from "./client-chat.js"
import { prepareSubmission, type SubmissionInput } from "./prepared-submission.js"
import { reviewSelection } from "./review-selection.js"

const conversationId = "00000000-0000-4000-8000-000000000001"
const other = "00000000-0000-4000-8000-000000000002"
const key = "0123456789abcdef0123456789abcdef"

const message = (over: Partial<SubmissionInput> = {}) =>
  prepareSubmission({
    conversationId,
    executionId: "turn",
    requestId: "one",
    mode: "queued",
    text: "Hello",
    ...over,
  })

const review: ConversationPermission = {
  review: key,
  executionId: "turn",
  permissionId: "permission",
  toolId: "tool",
  title: "Write",
  toolName: "Write",
  argumentsJson: JSON.stringify({ content: "é".repeat(50_000) }),
  origin: { kind: "harness" },
  ask: "tool",
  options: [{ id: "allow", label: "Allow once", effect: "allow", remembers: false }],
}
const question: ConversationQuestion = {
  question: key,
  executionId: "turn",
  questionId: "ask",
  message: '"'.repeat(1024),
  questions: Array.from({ length: 16 }, (_, index) => ({
    key: `field-${index}`,
    prompt: '"'.repeat(1024),
    multiSelect: false,
    freeText: true,
    required: true,
    options: [{ value: "staging", label: '"'.repeat(1024) }],
  })),
}

const ranges =
  (value: unknown) =>
  ({ offset, maxBytes }: { offset: number; maxBytes: number }) => {
    const encoded =
      value instanceof Uint8Array
        ? value
        : new TextEncoder().encode(JSON.stringify(value))
    return {
      offset,
      totalBytes: encoded.byteLength,
      data: Buffer.from(encoded.subarray(offset, offset + maxBytes)).toString("base64"),
    }
  }

const broken = (byte: number) => (byte === 0x40 ? 0xff : byte)

const failure = (work: Promise<unknown>) =>
  work.then(
    () => undefined,
    (error: unknown) => error,
  )
const applied = async (work: Promise<unknown>) =>
  ((await failure(work)) as { applied?: string } | undefined)?.applied

function inTurn(method: keyof Answers, ...outcomes: readonly unknown[]) {
  const left = [...outcomes]
  return answeringClient({
    [method]: () => {
      const next = left.shift()
      if (next instanceof Error) throw next
      return next
    },
  } as Answers)
}

describe("sending a prepared message", () => {
  const taken = { executionId: "turn", disposition: "queued" }

  it("[GROUPS-010|test|message-as-prepared] sends exactly what was prepared and answers with its identities", async () => {
    const { chat, asked } = inTurn("conversation.send", taken)
    const image = {
      digest: `sha256:${"a".repeat(64)}`,
      mimeType: "image/png" as const,
      size: 1,
    }
    const upload = {
      digest: `sha256:${"b".repeat(64)}`,
      mimeType: "text/plain",
      name: "a.txt",
      size: 2,
    }
    const artifact = { artifactId: "c".repeat(32), version: 2 }
    const prepared = message({
      attachments: [image],
      files: [{ path: "/tmp/a" }],
      uploads: [upload],
      spoken: true,
      expectedAskId: "a".repeat(32),
      returnsAsk: true,
      voiceGrantId: "grant",
      expectedSelection: { agent: "claude", model: "opus" },
      artifact,
    })
    await expect(chat.send(prepared)).resolves.toEqual({
      ...taken,
      conversationId,
      requestId: "one",
      target: prepared.target,
    })
    expect(asked).toEqual([
      {
        method: "conversation.send",
        params: {
          conversationId,
          executionId: "turn",
          requestId: "one",
          text: "Hello",
          attachments: [image],
          files: [{ path: "/tmp/a" }],
          uploads: [upload],
          spoken: true,
          expectedAskId: "a".repeat(32),
          returnsAsk: true,
          voiceGrantId: "grant",
          expectedSelection: { agent: "claude", model: "opus" },
          artifact,
        },
      },
    ])
  })

  it("[GROUPS-010|test|message-as-prepared] names the decision a message follows up on", async () => {
    const { chat, asked } = inTurn("conversation.send", taken)
    await chat.send(message({ followUpOf: "b".repeat(32) }))
    expect(asked[0].params).toMatchObject({ followUpOf: "b".repeat(32) })
  })

  it("[GROUPS-010|test|message-as-prepared] steers a message prepared to steer, and takes no copy of one", async () => {
    const { chat, asked } = inTurn("conversation.steer", taken)
    const prepared = message({ mode: "steering" })
    await chat.send(prepared)
    expect(asked).toEqual([
      {
        method: "conversation.steer",
        params: {
          conversationId,
          executionId: "turn",
          requestId: "one",
          text: "Hello",
          attachments: [],
          files: [],
        },
      },
    ])
    expect(await failure(chat.send({ ...prepared }))).toBeInstanceOf(TypeError)
    expect(asked).toHaveLength(1)
  })

  it("[GROUPS-010|test|message-as-prepared] waits the long time only for a workspace that has to start", async () => {
    const request = vi.fn(async () => taken)
    const chat = clientChat({ request } as never, 45_000)
    await chat.send(message())
    await chat.send(message(), { waitsOnWorkspace: true })
    const options = request.mock.calls.map((call: unknown[]) => call[2])
    expect(options).toEqual([
      { requestId: "one", timeoutMs: 45_000 },
      { requestId: "one" },
    ])
  })

  it("[GROUPS-010|test|lets-go-with-the-caller] gives every remembered call the caller's signal", async () => {
    const request = vi.fn(async (..._asked: unknown[]) => taken)
    const chat = clientChat({ request } as never, 45_000)
    const { signal } = new AbortController()
    const again = { requestId: "one", signal }
    await chat.send(message(), { signal })
    await chat.addNote({ conversationId, text: "Later", delivery: "record_only" }, again)
    expect(request.mock.calls.map((call) => call[2])).toEqual([
      { ...again, timeoutMs: 45_000 },
      again,
    ])
  })

  it("[CALL-011|test|earlier-try-in-doubt] stays unknown after a lost try, whatever is refused next, until it is answered", async () => {
    const { chat } = inTurn(
      "conversation.steer",
      losing(),
      new NessaRpcError("invalid_request", "refused", { why: "x" }, "run-2", "no"),
      taken,
      refusing("invalid_request"),
    )
    const send = () => chat.send(message({ mode: "steering" }))
    expect(await applied(send())).toBe("unknown")
    const refused = await failure(send())
    expect(refused).toBeInstanceOf(Refusal)
    expect(refused).toMatchObject({
      method: "conversation.steer",
      code: "invalid_request",
      message: "refused",
      applied: "unknown",
      details: { why: "x" },
      listed: true,
    })
    expect((refused as Refusal).runId).toBe("run-2")
    expect((refused as Error).cause).toMatchObject({ code: "invalid_request" })
    expect(await failure(send())).toBeUndefined()
    expect(await applied(send())).toBe("no")
  })

  it("[CALL-011|test|same-message-again] stays unknown for the same message under a new request, and for no other", async () => {
    const { chat } = inTurn(
      "conversation.steer",
      refusing("temporarily_unavailable", { applied: "unknown" }),
      refusing("invalid_request"),
      refusing("invalid_request"),
      refusing("invalid_request"),
    )
    const mode = "steering"
    expect(await applied(chat.send(message({ mode })))).toBe("unknown")
    expect(
      await applied(
        chat.send(message({ mode, requestId: "three", executionId: "another" })),
      ),
    ).toBe("no")
    expect(await applied(chat.send(message({ mode, conversationId: other })))).toBe("no")
    expect(await applied(chat.send(message({ mode, requestId: "two" })))).toBe("unknown")
  })

  it("[CALL-011|test|earlier-try-in-doubt] says a try that never left may have happened when an earlier one may have", async () => {
    const cause = new Error("no connection")
    const never = () =>
      new CallFailed("conversation.steer", "not_connected", "no", {
        runId: "run-3",
        cause,
      })
    const left = [
      never(),
      new CallFailed("conversation.steer", "lost", "unknown"),
      never(),
    ]
    const chat = clientChat({ request: () => Promise.reject(left.shift()) } as never, 1)
    const send = () => chat.send(message({ mode: "steering" }))
    expect(await applied(send())).toBe("no")
    expect(await applied(send())).toBe("unknown")
    const last = await failure(send())
    expect(last).toBeInstanceOf(CallFailed)
    expect(last).toMatchObject({
      reason: "not_connected",
      applied: "unknown",
      runId: "run-3",
      cause,
    })
  })
})

describe("choices and notes sent again under their own request", () => {
  const settled = refusing("model_change_uncertain", {
    details: { selectionOutcome: "notApplied" },
  })

  it.each([
    ["conversation.setModel", "setModel", { conversationId, model: "opus" }],
    [
      "conversation.switchAgent",
      "setAgent",
      { conversationId, agent: "codex", model: "gpt" },
    ],
  ] as const)(
    "[CALL-011|test|gateway-settles-the-choice] %s stays unknown until the gateway settles the choice",
    async (method, action, params) => {
      const { chat, asked } = inTurn(
        method,
        losing(),
        refusing("invalid_request"),
        settled,
        refusing("invalid_request"),
      )
      const choose = chat[action] as (
        params: unknown,
        options: { requestId: string },
      ) => Promise<unknown>
      const again = () => choose(params, { requestId: "pick" })
      expect(await applied(again())).toBe("unknown")
      expect(await applied(again())).toBe("unknown")
      expect(await applied(again())).toBe("no")
      expect(await applied(again())).toBe("no")
      expect(asked[0]).toEqual({ method, params: { ...params, requestId: "pick" } })
    },
  )

  it("[CALL-011|test|earlier-try-in-doubt] a note stays unknown after a try that may have been kept", async () => {
    const { chat, asked } = inTurn(
      "conversation.message",
      refusing("temporarily_unavailable", { applied: "unknown" }),
      settled,
      refusing("invalid_request"),
    )
    const note = { conversationId, text: "Later", delivery: "record_only" } as const
    const add = (requestId: string) => chat.addNote(note, { requestId })
    expect(await applied(add("note"))).toBe("unknown")
    expect(await applied(add("note"))).toBe("unknown")
    expect(await applied(add("another"))).toBe("no")
    expect(asked[0]).toEqual({
      method: "conversation.message",
      params: { ...note, requestId: "note" },
    })
  })
})

describe("reading what a review or a question shows", () => {
  it("[GROUPS-010|test|shown-whole] puts a review and a question together from their ranges", async () => {
    const { chat, asked } = answeringClient({
      "conversation.permissionReview": ranges(review),
      "conversation.questionReview": ranges(question),
    })
    await expect(chat.readReview({ conversationId, review: key })).resolves.toEqual(
      review,
    )
    const pieces = asked.length
    expect(pieces).toBeGreaterThan(1)
    expect(asked[0]).toEqual({
      method: "conversation.permissionReview",
      params: { conversationId, review: key, offset: 0, maxBytes: 32_768 },
    })
    await expect(chat.readQuestion({ conversationId, question: key })).resolves.toEqual(
      question,
    )
    expect(asked[pieces]).toEqual({
      method: "conversation.questionReview",
      params: { conversationId, question: key, offset: 0, maxBytes: 32_768 },
    })
  })

  it.each([
    [
      "another one's",
      { ...review, review: "f".repeat(32) },
      { ...question, question: "f".repeat(32) },
    ],
    ["nothing it can read", new Uint8Array([0xff]), new TextEncoder().encode("{")],
    [
      "a letter that is broken",
      new TextEncoder().encode(JSON.stringify({ ...review, title: "@" })).map(broken),
      new TextEncoder().encode(JSON.stringify({ ...question, message: "@" })).map(broken),
    ],
    ["a field nobody named", { ...review, more: 1 }, { ...question, more: 1 }],
    [
      "an offer made twice",
      { ...review, options: [review.options[0], review.options[0]] },
      { ...question, questions: [question.questions[0], question.questions[0]] },
    ],
    ["no choices", { ...review, options: [] }, { ...question, questions: [] }],
  ])(
    "[GROUPS-010|test|shown-whole] hands over nothing when the bytes are %s",
    async (_name, asReview, asQuestion) => {
      const { chat } = answeringClient({
        "conversation.permissionReview": ranges(asReview),
        "conversation.questionReview": ranges(asQuestion),
      })
      for (const read of [
        chat.readReview({ conversationId, review: key }),
        chat.readQuestion({ conversationId, question: key }),
      ])
        expect(await failure(read)).toMatchObject({
          name: "CallFailed",
          reason: "unreadable",
          applied: "no",
        })
    },
  )

  it("[GROUPS-010|test|shown-whole] hands over nothing when its length changes between ranges", async () => {
    const changed = { ...review, argumentsJson: `${review.argumentsJson} ` }
    const { chat, asked } = answeringClient({
      "conversation.permissionReview": (range) =>
        ranges(range.offset === 0 ? review : changed)(range),
    })
    expect(await failure(chat.readReview({ conversationId, review: key }))).toMatchObject(
      { reason: "unreadable" },
    )
    expect(asked).toHaveLength(2)
  })

  it("[GROUPS-010|test|shown-whole] stops between ranges when the caller leaves", async () => {
    for (const read of ["readReview", "readQuestion"] as const) {
      const leaving = new AbortController()
      const serve = (value: unknown) => (range: { offset: number; maxBytes: number }) => {
        leaving.abort()
        return ranges(value)(range)
      }
      const { chat, asked } = answeringClient({
        "conversation.permissionReview": serve(review),
        "conversation.questionReview": serve(question),
      })
      const what = { conversationId, review: key, question: key }
      expect(await failure(chat[read](what, { signal: leaving.signal }))).toMatchObject({
        reason: "cancelled",
      })
      expect(asked).toHaveLength(1)
    }
  })

  it("[GROUPS-010|test|shown-whole] keeps the gateway's refusal, stops when the caller leaves, and asks for no made-up key", async () => {
    const { chat, asked } = answeringClient({
      "conversation.permissionReview": () => {
        throw refusing("stale_permission")
      },
      "conversation.questionReview": ranges(question),
    })
    expect(await failure(chat.readReview({ conversationId, review: key }))).toMatchObject(
      { name: "Refusal", code: "stale_permission" },
    )
    const signal = AbortSignal.abort()
    const left = asked.length
    expect(
      await failure(chat.readQuestion({ conversationId, question: key }, { signal })),
    ).toMatchObject({ name: "CallFailed", reason: "cancelled" })
    expect(
      await failure(chat.readReview({ conversationId, review: "review" })),
    ).toBeInstanceOf(TypeError)
    expect(
      await failure(chat.readQuestion({ conversationId: "chat", question: key })),
    ).toBeInstanceOf(TypeError)
    expect(asked).toHaveLength(left)
  })
})

describe("answering what was captured from a view", () => {
  const [permission] = permissionTargets({ conversationId, permissions: [review] })
  const [ask] = questionTargets({ conversationId, questions: [question] })
  const done = ({ requestId }: { requestId: string }) => ({ requestId, applied: true })
  const answers: Answers = {
    "conversation.answer": done,
    "conversation.cancel": done,
    "conversation.answerQuestion": done,
  }

  it("[GROUPS-010|test|answer-as-captured] names the review or question it was captured from", async () => {
    const { chat, asked } = answeringClient(answers)
    const choices = [{ key: "field-0", values: ["staging"], ownWords: null }]
    await chat.answerReview(permission, "allow")
    await chat.cancelReview(permission, "Dismissed")
    const answering = chat.answerQuestion(ask, choices)
    choices[0].values.push("production")
    await answering
    await chat.answerQuestion(ask, null)
    const reviewed = {
      conversationId,
      review: key,
      executionId: "turn",
      permissionId: "permission",
    }
    const questioned = {
      conversationId,
      question: key,
      executionId: "turn",
      questionId: "ask",
    }
    expect(asked).toEqual([
      {
        method: "conversation.answer",
        params: { ...reviewed, optionId: "allow", requestId: "request-1" },
      },
      {
        method: "conversation.cancel",
        params: { ...reviewed, reason: "Dismissed", requestId: "request-2" },
      },
      {
        method: "conversation.answerQuestion",
        params: {
          ...questioned,
          choices: [{ key: "field-0", values: ["staging"], ownWords: null }],
          requestId: "request-3",
        },
      },
      {
        method: "conversation.answerQuestion",
        params: { ...questioned, choices: null, requestId: "request-4" },
      },
    ])
  })

  it("[GROUPS-010|test|answer-as-captured] sends nothing for a copy or a choice that was not offered", async () => {
    const { chat, asked } = answeringClient(answers)
    for (const wrong of [
      chat.answerReview(permission, "deny"),
      chat.answerReview({ ...permission }, "allow"),
      chat.cancelReview({ ...permission }, "Dismissed"),
      chat.answerQuestion({ ...ask }, null),
      chat.answerQuestion(ask, [{ key: "field-0", values: ["production"] }]),
    ])
      expect(await failure(wrong)).toBeInstanceOf(TypeError)
    expect(asked).toEqual([])
  })

  it("[GROUPS-010|test|review-still-waiting] reads whether the review was taken from the refusal alone", async () => {
    const said = async (details: unknown) => {
      const { chat } = inTurn(
        "conversation.answer",
        refusing("temporarily_unavailable", { applied: "unknown", details }),
      )
      return reviewSelection(await failure(chat.answerReview(permission, "allow")))
    }
    for (const selectionState of ["pending", "consumed", "unknown"])
      expect(await said({ selectionState })).toBe(selectionState)
    for (const details of [
      undefined,
      null,
      [],
      "pending",
      { selectionState: "toString" },
      { selectionState: "pending", more: 1 },
      { another: "pending" },
      Object.create({ selectionState: "pending" }) as unknown,
    ])
      expect(await said(details)).toBeUndefined()
    expect(reviewSelection(new Error("pending"))).toBeUndefined()
  })
})
