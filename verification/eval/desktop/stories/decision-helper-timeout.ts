import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat, openChat } from "../../turns/pages/chat.ts"
import { STEP_MS, waitForTurn } from "../../turns/turns.ts"

export default story(
  {
    rule: "DHLP-003",
    scenario: "screening-timeout-surfaces-ask",
    needs: [
      "world.local",
      "agent.mock",
      "agent.mock.claude",
      "world.window.chromium",
      "world.window.host",
    ],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex(), claude: mock.claude() },
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const claude = world.agent("claude")
    const listed = await client.agents.list()
    const codexAgent = listed.agents.find((each) => each.agent === "codex")
    const claudeAgent = listed.agents.find((each) => each.agent === "claude")
    const codexModel =
      codexAgent?.defaultModel ?? codexAgent?.models[0]?.modelId ?? "gpt-6-astra"
    const claudeModel =
      claudeAgent?.defaultModel ?? claudeAgent?.models[0]?.modelId ?? "claude-sonnet-5"

    const createdChannel = await client.channels.create({
      requestId: `dhlp-003-${randomUUID()}`,
      name: "payments",
      agent: "codex",
      model: codexModel,
      coordinator: false,
    })
    const channelId = createdChannel.channelId

    const overview0 = await client.conversation.decisionOverview(channelId)
    let rev = overview0.helper.rev
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "own" },
      baseRev: rev,
    })
    rev += 1
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "set", key: "screen", value: true },
      baseRev: rev,
    })
    rev += 1
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "setModel", agent: "claude", model: claudeModel },
      baseRev: rev,
    })

    const created = await client.conversation.create({
      conversationId: randomUUID(),
      requestId: randomUUID(),
      agent: "codex",
      channelId,
    })
    const conversationId = created.conversationId

    await claude.queueTurn({
      steps: [{ do: "hang" }],
    })
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask question while helper hangs",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Switch billing webhooks to batch mode?",
              choices: [
                { label: "Batch mode", consequence: "Lower write load.", undo: "easy" },
                { label: "Keep single", consequence: "Lower latency.", undo: "easy" },
              ],
              recommended: 0,
              reason: "Reduces database contention.",
            },
          },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting on batch mode decision."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "ask batch mode question"),
    )
    await waitForTurn(
      client,
      conversationId,
      new Set(),
      "ask batch mode question",
      abort,
      "coding agent ask turn",
    )

    const screeningAsk = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === conversationId,
        )?.ask,
      (ask) =>
        ask?.question === "Switch billing webhooks to batch mode?" &&
        ask.shownAtMs === undefined &&
        ask.screeningDeadlineMs !== undefined,
      abort,
      "ask to enter screening state",
    )
    assert.ok(screeningAsk)

    const queueDuringScreen = await client.conversation.decisionHelperQueue(channelId)
    assert.equal(queueDuringScreen.screening, 1)

    const before = await people.owner.window("chromium", { host: "desktop" })
    try {
      await before.page.setViewportSize({ width: 1280, height: 800 })
      await before.page
        .locator(".workspace-sidebar nav")
        .getByText("payments", { exact: true })
        .first()
        .click({ timeout: STEP_MS })
      await openChat(before.page, conversationId)
      const screeningPill = before.page.locator(
        `[data-owner-ask="${screeningAsk.askId}"][data-owner-ask-screening]`,
      )
      await screeningPill.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        await screeningPill.locator("[data-owner-ask-decide]").count(),
        0,
        "Decide button hidden while screening",
      )
      assert.deepEqual(before.errors(), [])
    } finally {
      await before.close()
    }

    await world.server.restart()
    const restarted = await people.owner.app()

    const surfacedAsk = await waitFor(
      async () =>
        (await restarted.conversation.list({})).conversations.find(
          (each) => each.conversationId === conversationId,
        )?.ask,
      (ask) => ask?.askId === screeningAsk.askId && ask.shownAtMs !== undefined,
      abort,
      "20s screening deadline to surface ask after restart",
    )
    assert.ok(surfacedAsk)
    assert.ok(
      (surfacedAsk.shownAtMs ?? 0) > (screeningAsk.screeningDeadlineMs ?? 0) - 1,
      "surfaced shownAtMs is at or after the 20s deadline",
    )

    const after = await people.owner.window("chromium", { host: "desktop" })
    try {
      await after.page.setViewportSize({ width: 1280, height: 800 })
      const entry = after.page.locator(".decisions-entry")
      await entry.waitFor({ state: "visible", timeout: STEP_MS })
      await entry.click({ timeout: STEP_MS })

      const view = after.page.locator(chat.decisionsView)
      const decidePage = view.locator(`[data-decisions-decide="${screeningAsk.askId}"]`)
      await decidePage.waitFor({ state: "visible", timeout: STEP_MS })
      assert.deepEqual(after.errors(), [])
    } finally {
      await after.close()
    }
  },
)
