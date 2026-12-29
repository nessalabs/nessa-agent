import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat } from "../../turns/pages/chat.ts"
import { STEP_MS, waitForTurn } from "../../turns/turns.ts"
import { newChat, sendText } from "../../src/client-steps.ts"

const INITIAL_ASK = {
  question: "Ship the payments ledger change on Friday?",
  summary: "Changes are ready, with a refund ordering assumption.",
  background: "Tests are green on main.",
  choices: [
    {
      label: "Ship Friday",
      consequence: "Customers get the update before the weekend.",
      effort: "small",
      undo: "easy",
    },
    {
      label: "Monday instead",
      consequence: "Wait until Monday so money events stay ordered.",
      effort: "small",
      undo: "easy",
    },
  ],
  recommended: 0,
  reason: "Customers get the fix sooner.",
  assumptions: [
    {
      text: "A refund can wait a few minutes.",
      basis: "guess",
    },
  ],
}

export default story(
  {
    rule: "PRUL-010",
    scenario: "correction-to-rule-and-stale-ask-refused",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.host"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const listed = await client.agents.list()
    const codexAgent = listed.items.find((each) => each.agent === "codex")
    const model =
      codexAgent?.defaultModel ?? codexAgent?.models[0]?.modelId ?? "gpt-6-astra"

    const createdChannel = (
      await client.projects.create(
        { name: "payments", agent: "codex", model, coordinator: false },
        { requestId: `payments-prul-${randomUUID()}` },
      )
    ).project
    const channelId = createdChannel.projectId
    const created = await newChat(client, {
      sessionId: randomUUID(),
      requestId: randomUUID(),
      agent: "codex",
      projectId: channelId,
    })
    const conversationId = created.sessionId

    await codex.queueTurn({
      steps: [{ do: "text", chunks: ["Seed reply."] }, { do: "end" }],
    })
    await sendText(client, conversationId, "seed payments chat")
    await waitForTurn(
      client,
      conversationId,
      new Set(),
      "seed payments chat",
      abort,
      "seed turn to complete",
    )

    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask owner for a decision",
          call: { server: "nessa-agents", tool: "ask_owner", arguments: INITIAL_ASK },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting on your decision."] },
        { do: "end" },
      ],
    })
    const beforeAsk = new Set(
      (await client.sessions.get({ sessionId: conversationId })).messages.map(
        (each) => each.turnId,
      ),
    )
    await sendText(client, conversationId, "ask about Friday payments release")
    const { view: asked } = await waitForTurn(
      client,
      conversationId,
      beforeAsk,
      "ask about Friday payments release",
      abort,
      "initial ask_owner turn to complete",
    )

    const initialAsk = (await client.sessions.list()).items.find(
      (each) => each.sessionId === conversationId,
    )?.ask
    assert.ok(initialAsk, "conversation row carries the initial ask")

    const ruleText = "Keep the order of money events, even when it costs a day"
    const editedRuleV2 = "Always preserve money event order across retries"
    const editedRuleV3 = "Never deliver a refund before its charge commits"

    const window = await people.owner.window("chromium", { host: "desktop" })
    try {
      await window.page.setViewportSize({ width: 1280, height: 800 })
      const entry = window.page.locator(".decisions-entry")
      await entry.waitFor({ state: "visible", timeout: STEP_MS })
      await entry.click({ timeout: STEP_MS })

      const view = window.page.locator(chat.decisionsView)
      const decidePage = view.locator(`[data-decisions-decide="${initialAsk.askId}"]`)
      await decidePage.waitFor({ state: "visible", timeout: STEP_MS })

      const guessText = await decidePage
        .locator('[data-decisions-assumption="guess"]')
        .innerText()
      assert.match(guessText, /A guess: no rule covers this/)

      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Holding until Monday."] }, { do: "end" }],
      })
      await decidePage
        .locator('[data-decisions-choice="Monday instead"]')
        .click({ timeout: STEP_MS })
      await decidePage.locator("[data-decisions-send]").click({ timeout: STEP_MS })

      const seenAfterInitial = new Set(asked.messages.map((each) => each.turnId))
      await waitForTurn(
        client,
        conversationId,
        seenAfterInitial,
        "Monday instead",
        abort,
        "correction answer turn to complete",
      )

      const whyInput = view.locator("[data-decisions-why]")
      await whyInput.waitFor({ state: "visible", timeout: STEP_MS })
      await whyInput.fill(ruleText)
      await view.locator("[data-decisions-why-save]").click({ timeout: STEP_MS })

      const offer = view.locator('[data-decisions-reason-step="offer"]')
      await offer.waitFor({ state: "visible", timeout: STEP_MS })
      const offerText = await offer.innerText()
      assert.match(offerText, /Make it a rule for payments\?/)
      assert.ok(offerText.includes(ruleText))
      await view.locator("[data-decisions-make-rule]").click({ timeout: STEP_MS })
      await view
        .locator("[data-decisions-reason-saved]")
        .waitFor({ state: "visible", timeout: STEP_MS })

      const stored = await client.projects.listRules({ projectId: channelId })
      assert.equal(stored.items.length, 1)
      const confirmedRule = stored.items[0]
      assert.ok(confirmedRule)
      assert.equal(confirmedRule.revision, 1)
      assert.equal(confirmedRule.text, ruleText)
      const ruleId = confirmedRule.ruleId

      await view.locator('[data-decisions-place="overview"]').click({ timeout: STEP_MS })
      const overview = view.locator('[data-decisions-overview="all"]')
      await overview.waitFor({ state: "visible", timeout: STEP_MS })
      await overview
        .locator(`[data-decisions-project-row="${channelId}"] button`)
        .click({ timeout: STEP_MS })
      const scoped = view.locator(`[data-decisions-overview="${channelId}"]`)
      await scoped.waitFor({ state: "visible", timeout: STEP_MS })
      const rulesListText = await scoped.locator("[data-decisions-rules]").innerText()
      assert.ok(rulesListText.includes(ruleText))
      await waitFor(
        () => scoped.locator("[data-decisions-tiles]").innerText(),
        (tiles) => /Rules\s*1/.test(tiles),
        abort,
        "the project's tiles to count its one rule",
      )

      await scoped.locator("[data-decisions-helper-open]").click({ timeout: STEP_MS })
      await scoped
        .locator('[data-decisions-helper-line="rules"]')
        .click({ timeout: STEP_MS })
      const handWritten = "Never ship on Fridays"
      await scoped.locator("[data-decisions-rule-text]").fill(handWritten)
      await scoped.locator("[data-decisions-rule-add]").click({ timeout: STEP_MS })
      const added = await waitFor(
        async () =>
          (await client.projects.listRules({ projectId: channelId })).items.find(
            (each) => each.text === handWritten,
          ),
        (rule) => rule !== undefined,
        abort,
        "the gateway to keep the rule written by hand",
      )
      assert.ok(added)
      await scoped
        .locator(`[data-decisions-rule-menu$="${added.ruleId}"]`)
        .click({ timeout: STEP_MS })
      await window.page
        .getByRole("menuitem", { name: "Retire", exact: true })
        .click({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.projects.listRules({ projectId: channelId })).items.map(
            (each) => each.text,
          ),
        (texts) => texts.length === 1 && texts[0] === ruleText,
        abort,
        "the gateway to retire the rule written by hand",
      )

      await scoped.locator("[data-decisions-project-button]").click({ timeout: STEP_MS })
      await window.page
        .getByRole("option", { name: "All projects" })
        .click({ timeout: STEP_MS })
      const everywhere = view.locator('[data-decisions-overview="all"]')
      await everywhere.waitFor({ state: "visible", timeout: STEP_MS })
      const rulesLine = everywhere.locator('[data-decisions-helper-line="rules"]')
      if ((await rulesLine.getAttribute("aria-expanded")) !== "true")
        await rulesLine.click({ timeout: STEP_MS })
      const forAll = "Keep every release small"
      await everywhere.locator("[data-decisions-rule-text]").fill(forAll)
      await everywhere.locator("[data-decisions-rule-add]").click({ timeout: STEP_MS })
      const ownRule = await waitFor(
        async () =>
          (await client.projects.listRules({ projectId: channelId })).items.find(
            (each) => each.text === forAll,
          ),
        (rule) => rule !== undefined,
        abort,
        "the project to follow the rule for all projects",
      )
      assert.equal(ownRule?.projectId, "all")

      const beforeFrames = (await codex.frames()).length
      await codex.queueTurn({
        steps: [{ do: "text", chunks: ["Noted project rules."] }, { do: "end" }],
      })
      const beforeInject = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await sendText(client, conversationId, "check next payout change")
      await waitForTurn(
        client,
        conversationId,
        beforeInject,
        "check next payout change",
        abort,
        "turn carrying confirmed project rule to complete",
      )
      const turnFrames = (await codex.frames())
        .slice(beforeFrames)
        .filter((frame) => frame.direction === "received")
      const serialized = JSON.stringify(turnFrames)
      assert.ok(serialized.includes(ruleId), "agent turn context includes rule id")
      assert.ok(serialized.includes(ruleText), "agent turn context includes rule text")
      assert.ok(
        serialized.includes(forAll),
        "agent turn context includes the rule for all projects",
      )
      assert.match(serialized, /"rev"\s*:\s*1|\\?"rev\\?"\s*:\s*1/)

      const edited = await client.projects.changeRule({
        projectId: channelId,
        action: "edit",
        ruleId,
        ifRevision: 1,
        text: editedRuleV2,
      })
      assert.equal(edited.rule?.revision, 2)

      const staleAskArgs = {
        question: "Drop webhook retries when database locks?",
        choices: [
          { label: "Drop them", consequence: "Fast failure.", undo: "costly" },
          { label: "Queue them", consequence: "Keep ordering.", undo: "easy" },
        ],
        recommended: 1,
        reason: "Keep ordering.",
        assumptions: [
          {
            text: "Money events stay ordered.",
            basis: "rule",
            rule: { id: ruleId, rev: 1 },
          },
        ],
      }
      const beforeStaleFrames = (await codex.frames()).length
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask citing stale rule rev",
            call: { server: "nessa-agents", tool: "ask_owner", arguments: staleAskArgs },
            save: "stale",
          },
          { do: "text", chunks: ["Rule changed, re-reading rules."] },
          { do: "end" },
        ],
      })
      const beforeStale = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await sendText(client, conversationId, "try asking with outdated rule rev")
      const { view: afterStale } = await waitForTurn(
        client,
        conversationId,
        beforeStale,
        "try asking with outdated rule rev",
        abort,
        "stale ask_owner refusal turn to complete",
      )
      const openAfterStale = (await client.sessions.list()).items.find(
        (each) => each.sessionId === conversationId,
      )?.ask
      assert.equal(
        openAfterStale,
        undefined,
        "stale ask_owner must not persist an open ask",
      )
      const staleOutput = JSON.stringify({
        tools: afterStale.tools,
        frames: (await codex.frames()).slice(beforeStaleFrames),
      })
      assert.ok(staleOutput.includes("stale_rule_basis"))
      assert.ok(staleOutput.includes(editedRuleV2))
      assert.match(staleOutput, /rev 2|currentRev.{0,8}2/)

      const currentAskArgs = {
        question: "Queue failed Stripe webhooks in Postgres?",
        choices: [
          { label: "Use queue", consequence: "Ordered replay.", undo: "easy" },
          { label: "Retry inline", consequence: "Faster but unordered.", undo: "easy" },
        ],
        recommended: 0,
        reason: "Ordered replay follows the rule.",
        assumptions: [
          {
            text: "Money events must apply in order.",
            basis: "rule",
            rule: { id: ruleId, rev: 2 },
          },
        ],
      }
      await codex.queueTurn({
        steps: [
          {
            do: "tool",
            title: "Ask citing current rule rev 2",
            call: {
              server: "nessa-agents",
              tool: "ask_owner",
              arguments: currentAskArgs,
            },
            save: "current",
          },
          { do: "text", chunks: ["Waiting on webhook queue decision."] },
          { do: "end" },
        ],
      })
      const beforeCurrent = new Set(
        (await client.sessions.get({ sessionId: conversationId })).messages.map(
          (each) => each.turnId,
        ),
      )
      await sendText(client, conversationId, "ask with current rule rev 2")
      await waitForTurn(
        client,
        conversationId,
        beforeCurrent,
        "ask with current rule rev 2",
        abort,
        "current ask_owner turn to complete",
      )
      const liveAsk = (await client.sessions.list()).items.find(
        (each) => each.sessionId === conversationId,
      )?.ask
      assert.ok(liveAsk, "current rule basis ask opened cleanly")

      await view.locator('[data-decisions-place="queue"]').click({ timeout: STEP_MS })
      const livePage = view.locator(`[data-decisions-decide="${liveAsk.askId}"]`)
      await livePage.waitFor({ state: "visible", timeout: STEP_MS })
      const currentBasis = livePage.locator('[data-decisions-assumption="rule"]')
      await currentBasis.waitFor({ state: "visible", timeout: STEP_MS })
      await window.page.waitForFunction(
        ({ askId, expected }) => {
          const el = document.querySelector(
            `[data-decisions-decide="${askId}"] [data-decisions-assumption="rule"]`,
          )
          return el?.textContent?.includes(expected) === true
        },
        { askId: liveAsk.askId, expected: `From the payments rule “${editedRuleV2}”` },
        { timeout: STEP_MS },
      )

      const editedAgain = await client.projects.changeRule({
        projectId: channelId,
        action: "edit",
        ruleId,
        ifRevision: 2,
        text: editedRuleV3,
      })
      assert.equal(editedAgain.rule?.revision, 3)

      await livePage
        .locator("[data-decisions-stale-rule]")
        .waitFor({ state: "visible", timeout: STEP_MS })
      await livePage
        .locator("[data-decisions-rethink-primary]")
        .waitFor({ state: "visible", timeout: STEP_MS })
      const staleBasisText = await currentBasis.innerText()
      assert.match(staleBasisText, /Rule changed since this was asked/)

      const renderedText = await window.page.locator("body").innerText()
      assert.doesNotMatch(renderedText, /tenet/i)
      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
