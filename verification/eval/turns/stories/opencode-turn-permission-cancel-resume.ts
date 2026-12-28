import assert from "node:assert/strict"
import { gateway, mock, nessaClient, story, waitFor } from "../../src/index.ts"
import { newChat, sendText, stopTurnOf } from "../../src/client-steps.ts"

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

    const created = await newChat(client, { agent: "opencode" })
    const conversationId = created.sessionId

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
    await sendText(client, conversationId, "read and ask")
    const reviewView = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) => view.permissions.length > 0,
      abort,
      "opencode permission request to appear",
    )
    const fullReview = await client.chat.readReview({
      sessionId: conversationId,
      reviewId: reviewView.permissions[0].reviewId,
    })
    const [review] = sdk.permissionTargets({
      sessionId: conversationId,
      permissions: [fullReview],
    })
    await client.chat.answerReview(review, "allow_once")
    const afterAllow = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) =>
        view.messages.at(-1)?.status === "completed" &&
        JSON.stringify(view.messages).includes("opencode allowed"),
      abort,
      "opencode turn 1 to complete after permission approval",
    )
    assert.match(JSON.stringify(afterAllow.messages), /opencode allowed/)

    const waitSettled = async (beforeCount: number, what: string) =>
      waitFor(
        () => client.sessions.get({ sessionId: conversationId }),
        (view) => {
          const status = view.messages.at(-1)?.status
          return (
            view.messages.length > beforeCount &&
            view.pending.length === 0 &&
            status !== "running" &&
            status !== "queued"
          )
        },
        abort,
        what,
      )

    const waitRunningTarget = async (
      beforeCount: number,
      marker: string,
      what: string,
    ) => {
      const runningView = await waitFor(
        () => client.sessions.get({ sessionId: conversationId }),
        (view) => {
          const latestTurn = view.messages.at(-1)
          return (
            view.messages.length > beforeCount &&
            latestTurn?.status === "running" &&
            JSON.stringify(latestTurn).includes(marker)
          )
        },
        abort,
        what,
      )
      const active = runningView.messages.at(-1)
      assert.ok(active, what)
      const target = sdk
        .executionTargets(runningView)
        .find((each) => each.turnId === active.turnId)
      assert.ok(target, `missing execution target for ${active.turnId}`)
      return target
    }

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["working"] }, { do: "wait-cancel" }],
    })
    const beforeCancel = afterAllow.messages.length
    await sendText(client, conversationId, "cancel me")
    const running = await waitRunningTarget(
      beforeCancel,
      "working",
      "opencode turn 2 to be running",
    )
    await stopTurnOf(client, running)
    let latest = await waitSettled(beforeCancel, "opencode turn 2 to settle after cancel")

    const runCrash = async () => {
      const before = latest.messages.length
      await agent.queueTurn({
        steps: [
          { do: "text", chunks: ["before crash"] },
          { do: "crash", code: 1 },
        ],
      })
      await sendText(client, conversationId, "trigger crash")
      latest = await waitSettled(before, "opencode crashed turn to settle")
    }

    const runHang = async () => {
      const before = latest.messages.length
      await agent.queueTurn({
        steps: [{ do: "text", chunks: ["before hang"] }, { do: "hang" }],
      })
      await sendText(client, conversationId, "trigger hang")
      const hung = await waitRunningTarget(
        before,
        "before hang",
        "opencode hung turn to be active",
      )
      await stopTurnOf(client, hung)
      latest = await waitSettled(before, "opencode hung turn to settle after stop")
    }

    const order = (seed >>> 0) % 2 === 0 ? [runCrash, runHang] : [runHang, runCrash]
    for (const fault of order) await fault()

    await agent.queueTurn({
      steps: [{ do: "text", chunks: ["opencode resumed"] }, { do: "end" }],
    })
    await sendText(client, conversationId, "resume now")
    const resumed = await waitFor(
      () => client.sessions.get({ sessionId: conversationId }),
      (view) =>
        view.messages.at(-1)?.status === "completed" &&
        JSON.stringify(view.messages).includes("opencode resumed"),
      abort,
      "opencode resumed turn to complete",
    )
    assert.match(JSON.stringify(resumed.messages), /opencode resumed/)
    const frames = await agent.frames()
    assert.ok(
      frames.some(
        (entry) =>
          entry.direction === "received" &&
          typeof entry.frame === "object" &&
          entry.frame !== null &&
          (entry.frame as { method?: unknown }).method === "session/resume",
      ),
      "expected session/resume frame after mock-opencode crash recovery",
    )
  },
)
