import { expect, it, vi } from "vitest"
import { Refusal } from "../application/call-errors.js"
import { answeringClient } from "../entrances/testing.js"
import { clientChat, type ClientChat } from "../application/client-chat.js"
import {
  prepareSubmission,
  type PreparedSubmission,
} from "../application/prepared-submission.js"
import { executionTargets, type ExecutionTarget } from "../domain/execution-target.js"

const first = "00000000-0000-4000-8000-000000000001"
const second = "00000000-0000-4000-8000-000000000002"
const intent = {
  conversationId: first,
  executionId: "same-turn",
  requestId: "action",
  mode: "steering" as const,
  text: "original",
}

it("captures message identities and copied references before any request (PS1)", async () => {
  const request = vi.fn(async () => ({ executionId: "same-turn", disposition: "queued" }))
  const api = clientChat({ request } as never, 1_000)
  const image = {
    digest: `sha256:${"a".repeat(64)}`,
    mimeType: "image/png" as const,
    size: 1,
  }
  const file = { path: "/tmp/original" }
  const images = [image],
    files = [file]
  const input = { ...intent, attachments: images, files }
  const prepared = prepareSubmission(input)
  expect(request).not.toHaveBeenCalled()
  input.conversationId = second
  input.text = "edited"
  image.size = 2
  file.path = "/tmp/edited"
  images.length = 0
  files.length = 0
  expect(Object.isFrozen(prepared)).toBe(true)
  expect(Object.isFrozen(prepared.target)).toBe(true)
  expect(Object.isFrozen(prepared.attachments[0])).toBe(true)
  expect(Object.isFrozen(prepared.files[0])).toBe(true)
  const receipt = await api.send(prepared)
  expect(receipt.conversationId).toBe(first)
  expect(receipt.target).toBe(prepared.target)
  expect(request).toHaveBeenCalledExactlyOnceWith(
    "conversation.steer",
    {
      conversationId: first,
      executionId: "same-turn",
      text: "original",
      attachments: [
        { digest: `sha256:${"a".repeat(64)}`, mimeType: "image/png", size: 1 },
      ],
      files: [{ path: "/tmp/original" }],
    },
    { requestId: "action", signal: undefined, timeoutMs: 1_000 },
  )
})

it.each([
  ["queued", "conversation.send"],
  ["steering", "conversation.steer"],
] as const)(
  "keeps the original owner ask when submitting and retrying %s",
  async (mode, method) => {
    const request = vi.fn(async () => ({
      executionId: "same-turn",
      disposition: "queued",
    }))
    const api = clientChat({ request } as never, 1_000)
    const options = { ...intent, mode, expectedAskId: "a".repeat(32) }
    const prepared = prepareSubmission({ ...options, text: "answer" })
    options.expectedAskId = "b".repeat(32)
    await api.send(prepared)
    await api.send(prepared)
    expect(request).toHaveBeenCalledTimes(2)
    expect(request).toHaveBeenNthCalledWith(
      1,
      method,
      expect.objectContaining({ expectedAskId: "a".repeat(32) }),
      expect.objectContaining({ requestId: "action" }),
    )
    expect(request.mock.calls[1]).toEqual(request.mock.calls[0])
  },
)

it.each(["queued", "steering"] as const)(
  "takes the gateway's word on whether a %s with a stale owner ask was refused",
  async (mode) => {
    const request = vi.fn(async (_method: string, fields: Record<string, unknown>) => {
      throw new Refusal(
        "conversation.send",
        "stale_permission",
        fields.expectedAskId === undefined ? "unknown" : "no",
        { message: "question replaced", listed: true },
      )
    })
    const api = clientChat({ request } as never, 1_000)
    const prepared = prepareSubmission({ ...intent, mode, expectedAskId: "a".repeat(32) })
    await expect(api.send(prepared)).rejects.toMatchObject({
      code: "stale_permission",
      applied: "no",
    })
    await expect(
      api.send(prepareSubmission({ ...intent, requestId: "other", mode })),
    ).rejects.toMatchObject({
      code: "stale_permission",
      applied: "unknown",
    })
  },
)

it.each(["", "A".repeat(32), "a".repeat(31), "x".repeat(32), Object("a".repeat(32))])(
  "rejects an invalid ask target %s before submission",
  (expectedAskId) => {
    expect(() => prepareSubmission({ ...intent, expectedAskId })).toThrow(TypeError)
  },
)

it.each(["queued", "steering"] as const)(
  "%s carries the decided question it follows up on, on every attempt",
  async (mode) => {
    const request = vi.fn(async (_method: string, fields: Record<string, unknown>) => ({
      executionId: fields.executionId,
      disposition: "queued",
    }))
    const api = clientChat({ request } as never, 1_000)
    const followUpOf = "c".repeat(32)
    const prepared = prepareSubmission({ ...intent, mode, followUpOf })
    await api.send(prepared)
    await api.send(prepared)
    expect(request.mock.calls[0]?.[1]).toMatchObject({ followUpOf })
    expect(request.mock.calls[1]).toEqual(request.mock.calls[0])
  },
)

it.each([
  { followUpOf: "" },
  { followUpOf: "x".repeat(32) },
  { followUpOf: "c".repeat(32), expectedAskId: "a".repeat(32) },
])("rejects a follow-up of %o before submission", (named) => {
  expect(() => prepareSubmission({ ...intent, ...named })).toThrow(TypeError)
})

it("rejects forged or copied prepared values before effects (PS3)", async () => {
  const request = vi.fn()
  const api = clientChat({ request } as never, 1_000)
  const prepared = prepareSubmission(intent)
  for (const copy of [
    { ...prepared },
    { ...prepared, conversationId: second },
    JSON.parse(JSON.stringify(prepared)),
  ])
    await expect(api.send(copy)).rejects.toThrow(TypeError)
  expect(request).not.toHaveBeenCalled()
})

it("captures same execution names from each whole view without mixing conversations (PS4)", () => {
  const view = {
    conversationId: first,
    messages: [{ executionId: "same-turn" }],
    pending: [{ executionId: "queued" }],
  }
  const targets = executionTargets(view)
  const other = executionTargets({ ...view, conversationId: second })
  view.conversationId = second
  view.messages[0]!.executionId = "replacement"
  expect(targets).toEqual([
    { conversationId: first, executionId: "same-turn" },
    { conversationId: first, executionId: "queued" },
  ])
  expect(other[0]).toEqual({ conversationId: second, executionId: "same-turn" })
})

it("rejects mismatched receipt, and sends the original intent again (PS5)", async () => {
  const answers = ["other", "same-turn"]
  const sent: unknown[] = []
  const client = answeringClient({
    "conversation.steer": (params) => {
      sent.push(params)
      return { executionId: answers.shift()!, disposition: "injected" }
    },
  })
  const api = client.chat
  const prepared = prepareSubmission(intent)
  await expect(api.send(prepared)).rejects.toMatchObject({ reason: "unreadable" })
  const receipt = await api.send(prepared)
  expect(receipt.target).toBe(prepared.target)
  expect(receipt.conversationId).toBe(first)
  expect(sent[1]).toEqual(sent[0])
})

// Compiled by normal client:typecheck; these declarations never execute effects.
function staticContract(api: ClientChat, prepared: PreparedSubmission) {
  // @ts-expect-error independent fields cannot manufacture a prepared value
  const raw: PreparedSubmission = {
    ...intent,
    attachments: [],
    files: [],
    target: prepared.target,
  }
  // @ts-expect-error independent IDs cannot manufacture a control target
  const target: ExecutionTarget = { conversationId: first, executionId: "same-turn" }
  // @ts-expect-error only a prepared message can be sent
  api.send(first)
  // @ts-expect-error captured image metadata is immutable as well as its list
  prepared.attachments[0]!.size = 2
  // @ts-expect-error captured file paths cannot be edited independently
  prepared.files[0]!.path = "/changed"
  // @ts-expect-error message identity cannot be edited independently
  prepared.conversationId = second
  return [raw, target]
}
void staticContract

it("validates copied image references when source getters change (PS14)", () => {
  let reads = 0
  const image = {
    digest: `sha256:${"a".repeat(64)}`,
    mimeType: "image/png" as const,
    get size() {
      return ++reads <= 2 ? 1 : 99_999_999
    },
  }
  expect(
    prepareSubmission({ ...intent, attachments: [image] }).attachments[0]!.size,
  ).toBe(1)
  expect(reads).toBe(1)
})
it("validates copied file paths when source getters change (PS14)", () => {
  let paths = 0
  const file = {
    get path() {
      return ++paths <= 3 ? "/tmp/valid" : "relative"
    },
  }
  expect(prepareSubmission({ ...intent, files: [file] }).files[0]!.path).toBe(
    "/tmp/valid",
  )
  expect(paths).toBe(1)
})

it("captures enclosing conversation before reading its child execution identities (PS18)", () => {
  const view = {
    conversationId: first,
    messages: [
      {
        get executionId() {
          view.conversationId = second
          return "captured"
        },
      },
    ],
    pending: [],
  }
  const captured = executionTargets(view)
  expect(captured).toEqual([{ conversationId: first, executionId: "captured" }])
})

it("captures owned arrays without calling caller slice, map, species or iterator (PS19)", async () => {
  const image = {
    digest: `sha256:${"a".repeat(64)}`,
    mimeType: "image/png" as const,
    size: 1,
  }
  const file = { path: "/original" }
  const images = [image],
    files = [file]
  for (const list of [images, files]) {
    Object.defineProperty(list, "slice", {
      value: () => {
        throw new Error("caller slice")
      },
    })
    Object.defineProperty(list, "map", {
      value: () => {
        throw new Error("caller map")
      },
    })
    Object.defineProperty(list, Symbol.iterator, {
      value: () => {
        throw new Error("caller iterator")
      },
    })
    Object.defineProperty(list, "constructor", {
      value: {
        get [Symbol.species]() {
          throw new Error("caller species")
        },
      },
    })
  }
  const prepared = prepareSubmission({ ...intent, attachments: images, files })
  expect(prepared.attachments).not.toBe(images)
  expect(prepared.files).not.toBe(files)
  image.size = 2
  file.path = "/edited"
  const request = vi.fn(async (_method: string, _fields: unknown) => ({
    executionId: intent.executionId,
    disposition: "queued",
  }))
  const api = clientChat({ request } as never, 1_000)
  await api.send(prepared)
  expect(request.mock.calls[0]![1]).toMatchObject({
    attachments: [{ size: 1 }],
    files: [{ path: "/original" }],
  })
})

it("rejects oversized source lists before reading their entries and accepts the published bound (PS19)", () => {
  const images = new Array(11)
  Object.defineProperty(images, 0, {
    get() {
      throw new Error("entry read before capacity")
    },
  })
  expect(() => prepareSubmission({ ...intent, attachments: images })).toThrow(TypeError)
  const image = {
    digest: `sha256:${"a".repeat(64)}`,
    mimeType: "image/png" as const,
    size: 1,
  }
  expect(
    prepareSubmission({ ...intent, attachments: Array.from({ length: 10 }, () => image) })
      .attachments,
  ).toHaveLength(10)
})

it("publishes one validated receipt snapshot without rereading adapter getters (PS20)", async () => {
  let identities = 0,
    dispositions = 0
  const request = vi.fn(async () => ({
    get executionId() {
      return ++identities === 1 ? intent.executionId : "other"
    },
    get disposition() {
      return ++dispositions === 1 ? "queued" : "invalid"
    },
  }))
  const api = clientChat({ request } as never, 1_000)
  const prepared = prepareSubmission(intent)
  const receipt = await api.send(prepared)
  expect(receipt).toMatchObject({
    conversationId: first,
    executionId: intent.executionId,
    disposition: "queued",
  })
  expect(receipt.target).toBe(prepared.target)
  expect(identities).toBe(1)
  expect(dispositions).toBe(1)
})

it.each(["conversationId", "executionId", "requestId", "text"] as const)(
  "rejects caller-owned %s scalars while preparing (PS24)",
  (field) => {
    const coercion = vi.fn(() => (field === "conversationId" ? first : "original"))
    const caller = { trim: coercion, toString: coercion, toJSON: coercion }
    const value = caller as unknown as string
    expect(() => prepareSubmission({ ...intent, [field]: value })).toThrow(TypeError)
    expect(coercion).not.toHaveBeenCalled()
    expect(Object.isFrozen(caller)).toBe(false)
  },
)

it.each(["conversationId", "executionId"] as const)(
  "rejects a nonprimitive %s in a trusted target projection (PS24)",
  (field) => {
    const value = { toString: () => first, toJSON: () => second } as unknown as string
    expect(() =>
      executionTargets({
        conversationId: field === "conversationId" ? value : first,
        messages: [{ executionId: field === "executionId" ? value : "execution" }],
        pending: [],
      }),
    ).toThrow(TypeError)
  },
)
