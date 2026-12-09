import assert from "node:assert/strict"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "KIRO-001",
    scenario: "mock-kiro-turn-permission-cancel-resume",
    needs: ["world.local", "agent.mock", "agent.mock.kiro"],
    world: {
      gateway: gateway.local(),
      agents: { kiro: mock.kiro() },
    },
  },
  async ({ world, people, abort, seed }) => {
    const sdk = await nessaClient()
    const client = await people.owner.client()
    const agent = world.agent("kiro")

    const created = await client.conversation.create({ agent: "kiro" })
    const conversationId = created.conversationId

    await agent.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read README.md",
          kind: "read",
          rawInput: { path: "README.md" },
          output: "readme contents",
        },
        {
          do: "permission",
          title: "Run check",
          kind: "execute",
          rawInput: { command: "echo ok" },
          allow: [{ do: "text", chunks: ["kiro allowed"] }],
          deny: [{ do: "text", chunks: ["kiro denied"] }],
        },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "read and ask"),
    )
    const reviewView = await waitFor(
      () => client.conversation.read(conversationId),
      (view) => view.permissions.length > 0,
      abort,
      "kiro permission request to appear",
    )
    const fullReview = await client.conversation.permissionReview(
      conversationId,
      reviewView.permissions[0].review,
    )
    const [review] = sdk.permissionTargets({
      conversationId,
      permissions: [fullReview],
    })
    await client.conversation.answer(review, "allow_once")
    const afterAllow = await waitFor(
      () => client.conversation.read(conversationId),
      (view) =>
        view.messages.at(-1)?.status === "completed" &&
        JSON.stringify(view.messages).includes("kiro allowed"),
      abort,
      "kiro turn 1 to complete after permission approval",
    )
    assert.match(JSON.stringify(afterAllow.messages), /kiro allowed/)

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["working"] }, { do: "wait-cancel" }],
    })
    const beforeCancel = afterAllow.messages.length
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "cancel me"),
    )
    const runningView = await waitFor(
      () => client.conversation.read(conversationId),
      (view) => sdk.executionTargets(view).length > 0,
      abort,
      "kiro turn 2 to be running",
    )
    const [running] = sdk.executionTargets(runningView)
    await client.conversation.stop(running)
    const afterCancel = await waitFor(
      () => client.conversation.read(conversationId),
      (view) => {
        const status = view.messages.at(-1)?.status
        return (
          view.messages.length > beforeCancel &&
          sdk.executionTargets(view).length === 0 &&
          status !== "running" &&
          status !== "queued"
        )
      },
      abort,
      "kiro turn 2 to settle after cancel",
    )

    const crashOnce = (seed >>> 0) % 2 === 0
    const beforeFault = afterCancel.messages.length
    if (crashOnce) {
      await agent.queueTurn({
        steps: [
          { do: "text", chunks: ["before crash"] },
          { do: "crash", code: 1 },
        ],
      })
      await client.conversation.submit(
        client.conversation.prepare(conversationId, "trigger crash"),
      )
      await waitFor(
        () => client.conversation.read(conversationId),
        (view) => {
          const status = view.messages.at(-1)?.status
          return (
            view.messages.length > beforeFault &&
            sdk.executionTargets(view).length === 0 &&
            status !== "running" &&
            status !== "queued"
          )
        },
        abort,
        "kiro crashed turn to settle",
      )
    } else {
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["before hang"] }, { do: "hang" }],
      })
      await client.conversation.submit(
        client.conversation.prepare(conversationId, "trigger hang"),
      )
      const hungView = await waitFor(
        () => client.conversation.read(conversationId),
        (view) => sdk.executionTargets(view).length > 0,
        abort,
        "kiro hung turn to be active",
      )
      const [hung] = sdk.executionTargets(hungView)
      await client.conversation.stop(hung)
      await waitFor(
        () => client.conversation.read(conversationId),
        (view) => {
          const status = view.messages.at(-1)?.status
          return (
            view.messages.length > beforeFault &&
            sdk.executionTargets(view).length === 0 &&
            status !== "running" &&
            status !== "queued"
          )
        },
        abort,
        "kiro hung turn to settle after stop",
      )
    }

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["kiro resumed"] }, { do: "end" }],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "resume now"),
    )
    const resumed = await waitFor(
      () => client.conversation.read(conversationId),
      (view) =>
        view.messages.at(-1)?.status === "completed" &&
        JSON.stringify(view.messages).includes("kiro resumed"),
      abort,
      "kiro resumed turn to complete",
    )
    assert.match(JSON.stringify(resumed.messages), /kiro resumed/)
  },
)
