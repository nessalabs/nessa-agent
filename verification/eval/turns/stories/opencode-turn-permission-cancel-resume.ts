import assert from "node:assert/strict"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"

export default story(
  {
    rule: "OPENCODE-001",
    scenario: "mock-opencode-turn-permission-cancel-resume",
    needs: ["world.local", "agent.mock", "agent.mock.opencode"],
    world: {
      gateway: gateway.local(),
      agents: { opencode: mock.opencode() },
    },
  },
  async ({ world, people, abort, seed }) => {
    const sdk = await nessaClient()
    const client = await people.owner.client()
    const agent = world.agent("opencode")

    const created = await client.conversation.create({ agent: "opencode" })
    const conversationId = created.conversationId

    await agent.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read README.md",
          kind: "read",
          rawInput: { filePath: "README.md" },
          output: "readme contents",
        },
        {
          do: "permission",
          title: "Read docs resource",
          kind: "read",
          rawInput: { server: "docs", uri: "docs://guide.md" },
          allow: [{ do: "text", chunks: ["opencode allowed"] }],
          deny: [{ do: "text", chunks: ["opencode denied"] }],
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
      "opencode permission request to appear",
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
        JSON.stringify(view.messages).includes("opencode allowed"),
      abort,
      "opencode turn 1 to complete after permission approval",
    )
    assert.match(JSON.stringify(afterAllow.messages), /opencode allowed/)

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
      "opencode turn 2 to be running",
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
      "opencode turn 2 to settle after cancel",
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
        "opencode crashed turn to settle",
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
        "opencode hung turn to be active",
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
        "opencode hung turn to settle after stop",
      )
    }

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["opencode resumed"] }, { do: "end" }],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "resume now"),
    )
    const resumed = await waitFor(
      () => client.conversation.read(conversationId),
      (view) =>
        view.messages.at(-1)?.status === "completed" &&
        JSON.stringify(view.messages).includes("opencode resumed"),
      abort,
      "opencode resumed turn to complete",
    )
    assert.match(JSON.stringify(resumed.messages), /opencode resumed/)
  },
)
