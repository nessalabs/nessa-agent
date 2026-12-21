import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat } from "../../turns/pages/chat.ts"
import { STEP_MS, waitForTurn } from "../../turns/turns.ts"

export default story(
  {
    rule: "DHLP-004",
    scenario: "settle-takeback-confirm-learns-once",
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
      requestId: `dhlp-004-${randomUUID()}`,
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
      steps: [
        {
          do: "tool",
          title: "Read context for learn story",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: conversationId },
          },
          save: "ctx",
        },
        {
          do: "tool",
          title: "Surface ask with private prediction",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "surface",
              stakes: "medium",
              whyYou: "Release timing preference.",
              prediction: { option: 0, confidence: 0.85 },
            },
          },
          save: "screened",
        },
        { do: "text", chunks: ["Surfaced ask."] },
        { do: "end" },
      ],
    })
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask release timing",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Release the billing migration on Monday or Friday?",
              choices: [
                {
                  label: "Ship Monday",
                  consequence: "Full team available.",
                  undo: "easy",
                },
                {
                  label: "Ship Friday",
                  consequence: "Ships before weekend.",
                  undo: "costly",
                },
              ],
              recommended: 0,
              reason: "Safer rollback window.",
            },
          },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting on release timing."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(conversationId, "ask release timing"),
    )
    const surfaced = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === conversationId,
        )?.ask,
      (ask) =>
        ask?.question === "Release the billing migration on Monday or Friday?" &&
        ask.shownAtMs !== undefined,
      abort,
      "release timing ask to surface",
    )
    assert.ok(surfaced)
    const askId = surfaced.askId

    const window = await people.owner.window("chromium", { host: "desktop" })
    try {
      await window.page.setViewportSize({ width: 1280, height: 800 })
      const entry = window.page.locator(".decisions-entry")
      await entry.waitFor({ state: "visible", timeout: STEP_MS })
      await entry.click({ timeout: STEP_MS })

      const view = window.page.locator(chat.decisionsView)
      const decidePage = view.locator(`[data-decisions-decide="${askId}"]`)
      await decidePage.waitFor({ state: "visible", timeout: STEP_MS })

      await decidePage
        .locator('[data-decisions-choice="Ship Friday"]')
        .click({ timeout: STEP_MS })
      await decidePage.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      const undo = view.locator("[data-decisions-undo]")
      await undo.waitFor({ state: "visible", timeout: STEP_MS })
      await undo.click({ timeout: STEP_MS })
      await decidePage.waitFor({ state: "visible", timeout: STEP_MS })

      await new Promise((resolve) => setTimeout(resolve, 600))
      const framesAfterTakeback = await claude.frames()
      const learnCountAfterTakeback = framesAfterTakeback.filter(
        (frame) =>
          frame.direction === "received" &&
          JSON.stringify(frame.frame).includes(`learn-${askId}`),
      ).length
      assert.equal(
        learnCountAfterTakeback,
        0,
        "bind + takeback must NEVER trigger learn-<askId>",
      )

      const learnedNoteText = "Prefers Monday releases for billing migrations."
      await claude.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Save learned note",
            call: {
              server: "nessa-agents",
              tool: "helper_notes_edit",
              arguments: {
                action: "upsert",
                text: learnedNoteText,
                source: "From your decisions",
                sourceAskId: askId,
              },
            },
            save: "noted",
          },
          { do: "text", chunks: ["Updated notes."] },
          { do: "end" },
        ],
      })
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Scheduled for Monday."] }, { do: "end" }],
      })

      const beforeConfirm = new Set(
        (await client.conversation.read(conversationId)).messages.map(
          (each) => each.executionId,
        ),
      )
      await decidePage
        .locator('[data-decisions-choice="Ship Monday"]')
        .click({ timeout: STEP_MS })
      await decidePage.locator("[data-decisions-send]").click({ timeout: STEP_MS })
      await waitForTurn(
        client,
        conversationId,
        beforeConfirm,
        "Ship Monday",
        abort,
        "confirmed Monday decision turn",
      )

      const overviewAfterLearn = await waitFor(
        async () => client.conversation.decisionOverview(channelId),
        (overview) =>
          overview.totals.predicted === 1 &&
          overview.totals.guessed === 1 &&
          overview.notes.some((note) => note.text === learnedNoteText),
        abort,
        "learn turn to record helper note and agreement count",
      )
      assert.equal(overviewAfterLearn.totals.guessed, 1)
      assert.equal(overviewAfterLearn.totals.predicted, 1)

      await new Promise((resolve) => setTimeout(resolve, 600))
      const finalLearnPrompts = (await claude.frames()).filter(
        (frame) =>
          frame.direction === "received" &&
          JSON.stringify(frame.frame).includes(`learn-${askId}`),
      )
      assert.equal(
        finalLearnPrompts.length,
        1,
        "settle -> take back -> settle -> confirm must run learn-<askId> exactly once",
      )

      await view.locator('[data-decisions-place="overview"]').click({ timeout: STEP_MS })
      const overviewEl = view.locator('[data-decisions-overview="all"]')
      await overviewEl.waitFor({ state: "visible", timeout: STEP_MS })
      const agreementText = await overviewEl
        .locator("[data-decisions-agreement]")
        .innerText()
      assert.equal(agreementText, "Guessed your choice in 1 of 1 decisions")

      const noteRow = overviewEl.locator("[data-decisions-notes]")
      await noteRow.waitFor({ state: "visible", timeout: STEP_MS })
      assert.ok((await noteRow.innerText()).includes(learnedNoteText))

      const noteId = overviewAfterLearn.notes.find(
        (note) => note.text === learnedNoteText,
      )?.id
      assert.ok(noteId)
      await overviewEl
        .locator(`[data-decisions-note-delete="${noteId}"]`)
        .click({ timeout: STEP_MS })
      await waitFor(
        async () => client.conversation.decisionOverview(channelId),
        (overview) => overview.notes.every((note) => note.id !== noteId),
        abort,
        "forgetNote to delete learned helper note",
      )
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
