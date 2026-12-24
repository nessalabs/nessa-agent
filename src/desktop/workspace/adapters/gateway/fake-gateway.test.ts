import { expect, it } from "vitest"
import {
  permissionTargets,
  productMethodGrants,
  viewEntryBounds,
  type ClientChat,
} from "@nessa/client/internal"
import {
  deferred,
  fakeCallMethods,
  fakeGateway,
  questionEntry,
  reviewEntry,
} from "./fake-gateway"

const conversationId = "00000000-0000-4000-8000-000000000001"
const target = permissionTargets({
  sessionId: conversationId,
  permissions: [
    {
      reviewId: "a".repeat(32),
      turnId: "turn",
      permissionId: "review",
      options: [{ id: "allow" }],
    },
  ],
})[0]!

it("AR5: answer callbacks retain their SDK arguments when later calls arrive", async () => {
  const gateway = fakeGateway()
  const other = permissionTargets({
    sessionId: conversationId,
    permissions: [
      {
        reviewId: "b".repeat(32),
        turnId: "other-turn",
        permissionId: "other-review",
        options: [{ id: "deny" }],
      },
    ],
  })[0]!
  const wait = deferred()
  let captured: Parameters<ClientChat["answerReview"]> | undefined
  gateway.onceAnswer(async (normal, args) => {
    await wait.promise
    captured = args
    return normal()
  })
  const first = gateway.client.chat.answerReview(target, "allow")
  await gateway.client.chat.answerReview(other, "deny")
  await gateway.client.sessions.create({ sessionId: conversationId })
  wait.resolve()
  expect(await first).toEqual({ requestId: "answer", applied: true })
  expect(captured).toEqual([target, "allow"])
  expect(
    gateway.calls.filter((call) => call.method === "answer").map((call) => call.args),
  ).toEqual([
    [target, "allow"],
    [other, "deny"],
  ])
})

// Checked by the application's tsc invocation; never executed by the test runner.
function obsoleteContract() {
  const gateway = fakeGateway()
  // @ts-expect-error Four raw arguments are not the SDK permission answer API.
  void gateway.client.chat.answerReview(conversationId, "turn", "review", "allow")
  // @ts-expect-error Answer callbacks must return the SDK mutation result.
  gateway.onceAnswer(async () => ({ turnId: "obsolete" }))
  for (const call of gateway.calls) {
    if (call.method !== "answer") continue
    // @ts-expect-error The discriminant preserves the SDK target in diagnostics.
    const oldRecordedConversation: string = call.args[0]
    void oldRecordedConversation
  }
  gateway.onceAnswer(async (normal, [answerTarget]) => {
    // @ts-expect-error The first argument is the complete target, not a string ID.
    const oldConversationId: string = answerTarget
    void oldConversationId
    return normal()
  })
}
void obsoleteContract

it("lists a long tool name or message clipped as the gateway clips it", () => {
  const review = reviewEntry({
    turnId: "execution",
    permissionId: "permission",
    toolId: "tool",
    title: "Run it",
    toolName: `${"x".repeat(viewEntryBounds.toolNameBytes - 1)}é`,
    argumentsJson: "{}",
    origin: { kind: "harness" },
    ask: "tool",
    options: [{ id: "allow", label: "Allow", effect: "allow", remembers: false }],
  })
  // The two-byte character would pass the bound, so the entry stops before it.
  expect(review.toolName).toBe("x".repeat(viewEntryBounds.toolNameBytes - 1))
  const question = questionEntry({
    turnId: "execution",
    questionId: "question",
    message: `"${"y".repeat(viewEntryBounds.messageBytes)}`,
    questions: [],
  })
  // A quote takes two bytes encoded, as the gateway counts it.
  expect(question.message).toBe(`"${"y".repeat(viewEntryBounds.messageBytes - 2)}`)
})

it("every call the fake answers stands for a manifest method", () => {
  for (const [call, method] of Object.entries(fakeCallMethods)) {
    if (method === null) continue
    expect(Object.hasOwn(productMethodGrants, method), `${call}: ${method}`).toBe(true)
  }
})
