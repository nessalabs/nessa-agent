import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { chat } from "../../turns/pages/chat.ts"
import { STEP_MS, waitForTurn } from "../../turns/turns.ts"

export default story(
  {
    rule: "DHLP-002",
    scenario: "queue-groups-and-unscreened-kinds",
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
      requestId: `dhlp-002-${randomUUID()}`,
      name: "payments",
      agent: "codex",
      model: codexModel,
      coordinator: true,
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
      change: { kind: "set", key: "sendBack", value: true },
      baseRev: rev,
    })
    rev += 1
    await client.conversation.setDecisionHelper({
      projectId: channelId,
      change: { kind: "setModel", agent: "claude", model: claudeModel },
      baseRev: rev,
    })

    const makeConv = async () =>
      (
        await client.conversation.create({
          conversationId: randomUUID(),
          requestId: randomUUID(),
          agent: "codex",
          channelId,
        })
      ).conversationId

    const seedConv = await makeConv()
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read context for guess ask",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: seedConv },
          },
          save: "ctx",
        },
        {
          do: "tool",
          title: "Surface guess ask",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "surface",
              stakes: "medium",
              whyYou: "Needs confirmation of refund assumption.",
              prediction: { option: 0, confidence: 0.7 },
            },
          },
          save: "s",
        },
        { do: "end" },
      ],
    })
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask with guess assumption",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Delay refund webhook retries by 5 minutes?",
              choices: [
                { label: "Delay 5m", consequence: "Smooths bursts.", undo: "easy" },
                { label: "Retry now", consequence: "Immediate.", undo: "easy" },
              ],
              recommended: 0,
              reason: "Smooths load.",
              assumptions: [{ text: "A refund can wait 5 minutes.", basis: "guess" }],
            },
          },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(seedConv, "ask about refund delay"),
    )
    const guessAsk = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === seedConv,
        )?.ask,
      (ask) => ask?.shownAtMs !== undefined,
      abort,
      "guess ask to surface",
    )
    assert.ok(guessAsk)

    await claude.queueTurn({
      steps: [{ do: "text", chunks: ["Learned."] }, { do: "end" }],
    })
    await codex.queueTurn({
      steps: [{ do: "text", chunks: ["Got it."] }, { do: "end" }],
    })
    const beforeSettleGuess = new Set(
      (await client.conversation.read(seedConv)).messages.map((each) => each.executionId),
    )
    await client.conversation.submit(client.conversation.prepare(seedConv, "Delay 5m"))
    await waitForTurn(
      client,
      seedConv,
      beforeSettleGuess,
      "Delay 5m",
      abort,
      "guess ask settlement",
    )
    await waitFor(
      async () =>
        (await claude.frames()).some((frame) =>
          JSON.stringify(frame.frame).includes(`learn-${guessAsk.askId}`),
        ),
      (done) => done,
      abort,
      "learn turn for guess ask",
    )

    const framesBeforeDirect = (await claude.frames()).length
    const ruleQuestionRes = await client.conversation.changeRule({
      projectId: channelId,
      action: "ask_question",
      text: "Refunds can wait five minutes during peak load",
      source: {
        kind: "confirmed_assumption",
        label: "From settled guess",
        askId: guessAsk.askId,
        assumption: 0,
      },
    })
    assert.ok(ruleQuestionRes.askId, "rule question opened")

    const accessConv = await makeConv()
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Request auto access",
          call: {
            server: "nessa-agents",
            tool: "request_access",
            arguments: {
              access: "auto",
              reason: "Run integration test suite without prompts.",
            },
          },
          save: "acc",
        },
        { do: "text", chunks: ["Waiting on access."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(accessConv, "request access"),
    )
    const accessAsk = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === accessConv,
        )?.ask,
      (ask) => ask?.access !== undefined,
      abort,
      "access ask to appear",
    )
    assert.ok(accessAsk)
    assert.notEqual(
      accessAsk.shownAtMs,
      undefined,
      "access ask must be shown immediately without screening",
    )
    assert.equal(accessAsk.screeningDeadlineMs, undefined)

    const ruleAsk = (await client.conversation.list({})).conversations.find(
      (each) => each.ask?.askId === ruleQuestionRes.askId,
    )?.ask
    assert.ok(ruleAsk, "rule question ask is listed")
    assert.equal(ruleAsk.kind, "rule")
    assert.notEqual(ruleAsk.shownAtMs, undefined, "rule question must never be screened")
    assert.equal(ruleAsk.screeningDeadlineMs, undefined)
    const framesAfterDirect = (await claude.frames()).slice(framesBeforeDirect)
    assert.equal(
      framesAfterDirect.some((frame) =>
        JSON.stringify(frame.frame).includes("Screen this ask"),
      ),
      false,
      "neither access ask nor rule question triggered helper screening",
    )

    const blockingConv = await makeConv()
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read context for blocking ask",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: blockingConv },
          },
          save: "ctx",
        },
        {
          do: "tool",
          title: "Surface blocking ask",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "surface",
              stakes: "high",
              whyYou: "Affects live billing failover.",
              prediction: { option: 0, confidence: 0.8 },
            },
          },
          save: "s",
        },
        { do: "end" },
      ],
    })
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask blocking question",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Fail over Stripe webhooks to secondary region?",
              choices: [
                {
                  label: "Fail over now",
                  consequence: "Cuts over traffic.",
                  undo: "costly",
                },
                {
                  label: "Stay primary",
                  consequence: "Waits for recovery.",
                  undo: "easy",
                },
              ],
              recommended: 0,
              reason: "Primary region has 40% errors.",
            },
          },
          save: "asked",
        },
        { do: "text", chunks: ["Blocked on failover decision."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(blockingConv, "ask blocking failover"),
    )
    const blockingAsk = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === blockingConv,
        )?.ask,
      (ask) => ask?.shownAtMs !== undefined,
      abort,
      "blocking ask to surface",
    )
    assert.ok(blockingAsk)

    const returnedConv = await makeConv()
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read context for returned ask",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: returnedConv },
          },
          save: "ctx",
        },
        {
          do: "tool",
          title: "Return trivial lint ask",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "return",
              returnReason: "Already covered: fix touched clippy warnings directly.",
              prediction: { option: 0, confidence: 0.95 },
            },
          },
          save: "ret",
        },
        { do: "end" },
      ],
    })
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask trivial lint question",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Fix the clippy warning in billing.rs?",
              choices: [
                { label: "Fix it", consequence: "Clean build.", undo: "easy" },
                { label: "Leave it", consequence: "Keeps warning.", undo: "easy" },
              ],
              recommended: 0,
              reason: "Trivial fix.",
            },
          },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(returnedConv, "ask trivial lint"),
    )
    const returnedDec = await waitFor(
      async () =>
        (await client.conversation.decisions(returnedConv)).decisions.find(
          (each) => each.outcome?.state === "returned",
        ),
      (found) => found !== undefined,
      abort,
      "helper to return lint ask",
    )
    assert.ok(returnedDec)
    await waitFor(
      async () =>
        (await client.conversation.read(returnedConv)).messages.some((each) =>
          each.userText.includes("[Decision helper]"),
        ),
      (done) => done,
      abort,
      "returned ask follow-up message",
    )
    await waitFor(
      async () =>
        (await claude.frames()).some(
          (entry) =>
            entry.direction === "received" &&
            JSON.stringify(entry.frame).includes(`learn-${returnedDec.ask.askId}`),
        ),
      (done) => done,
      abort,
      "learn turn for returned lint ask",
    )
    await new Promise((resolve) => setTimeout(resolve, 300))

    const chatRaceConv = await makeConv()
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read context before slow verdict",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: chatRaceConv },
          },
          save: "ctx",
        },
        { do: "pause", ms: 2500 },
        {
          do: "tool",
          title: "Late return verdict",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "return",
              returnReason: "Late verdict that must be dropped.",
            },
          },
          save: "late",
        },
        { do: "end" },
      ],
    })
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask while screening",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Keep webhook batch size at 50?",
              choices: [
                { label: "Keep 50", consequence: "Matches limit.", undo: "easy" },
                { label: "Raise to 100", consequence: "Faster drain.", undo: "easy" },
              ],
              recommended: 0,
              reason: "Safe default.",
            },
          },
          save: "asked",
        },
        { do: "text", chunks: ["Waiting."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(chatRaceConv, "ask batch size"),
    )
    const screeningAsk = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === chatRaceConv,
        )?.ask,
      (ask) =>
        ask?.question === "Keep webhook batch size at 50?" &&
        ask.shownAtMs === undefined &&
        ask.screeningDeadlineMs !== undefined,
      abort,
      "batch size ask to enter screening",
    )
    assert.ok(screeningAsk)

    const beforeChatReply = new Set(
      (await client.conversation.read(chatRaceConv)).messages.map(
        (each) => each.executionId,
      ),
    )
    await codex.queueTurn({
      steps: [{ do: "text", chunks: ["Keeping 50."] }, { do: "end" }],
    })
    await client.conversation.submit(client.conversation.prepare(chatRaceConv, "Keep 50"))
    await waitForTurn(
      client,
      chatRaceConv,
      beforeChatReply,
      "Keep 50",
      abort,
      "chat reply while screening",
    )
    const chatOutcome = await waitFor(
      async () =>
        (await client.conversation.decisions(chatRaceConv)).decisions.find(
          (each) => each.ask.askId === screeningAsk.askId,
        )?.outcome,
      (outcome) => outcome?.state === "decided",
      abort,
      "chat reply to settle screening ask",
    )
    assert.equal(chatOutcome?.state, "decided")
    assert.equal(chatOutcome?.settledBy, "chat")

    await new Promise((resolve) => setTimeout(resolve, 3000))
    const afterLateVerdict = (
      await client.conversation.decisions(chatRaceConv)
    ).decisions.find((each) => each.ask.askId === screeningAsk.askId)?.outcome
    assert.equal(
      afterLateVerdict?.state,
      "decided",
      "late helper verdict must be dropped after chat settlement",
    )
    assert.equal(afterLateVerdict?.settledBy, "chat")

    const calmConv = await makeConv()
    await claude.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Read context for calm ask",
          call: {
            server: "nessa-agents",
            tool: "helper_read_project_context",
            arguments: { askingConversationId: calmConv },
          },
          save: "ctx",
        },
        {
          do: "tool",
          title: "Surface non-blocking ask",
          call: {
            server: "nessa-agents",
            tool: "decision_screen",
            arguments: {
              askId: "${ctx.openAskId}",
              verdict: "surface",
              stakes: "low",
              whyYou: "Non-urgent formatting preference.",
              prediction: { option: 0, confidence: 0.6 },
            },
          },
          save: "s",
        },
        { do: "end" },
      ],
    })
    await codex.queueTurn({
      steps: [
        {
          do: "tool",
          title: "Ask non-blocking question while still running",
          call: {
            server: "nessa-agents",
            tool: "ask_owner",
            arguments: {
              question: "Keep CSV export headers lowercase?",
              choices: [
                { label: "Lowercase", consequence: "Matches API keys.", undo: "easy" },
                {
                  label: "Title case",
                  consequence: "Friendlier in Excel.",
                  undo: "easy",
                },
              ],
              recommended: 0,
              reason: "Matches API schema.",
            },
          },
          save: "asked",
        },
        { do: "pause", ms: 25_000 },
        { do: "text", chunks: ["Still running."] },
        { do: "end" },
      ],
    })
    await client.conversation.submit(
      client.conversation.prepare(calmConv, "ask non-blocking csv header question"),
    )
    const calmAsk = await waitFor(
      async () =>
        (await client.conversation.list({})).conversations.find(
          (each) => each.conversationId === calmConv,
        )?.ask,
      (ask) =>
        ask?.question === "Keep CSV export headers lowercase?" &&
        ask.shownAtMs !== undefined,
      abort,
      "non-blocking calm ask to surface",
    )
    assert.ok(calmAsk)

    const window = await people.owner.window("chromium", { host: "desktop" })
    try {
      await window.page.setViewportSize({ width: 1280, height: 800 })
      const entry = window.page.locator(".decisions-entry")
      await entry.waitFor({ state: "visible", timeout: STEP_MS })
      await entry.click({ timeout: STEP_MS })

      const view = window.page.locator(chat.decisionsView)
      await view.waitFor({ state: "visible", timeout: STEP_MS })

      const blockingBrief = view.locator(`[data-decisions-brief="${blockingAsk.askId}"]`)
      await blockingBrief.waitFor({ state: "visible", timeout: STEP_MS })
      const whyYouText = await blockingBrief
        .locator("[data-decisions-why-you]")
        .innerText()
      assert.match(whyYouText, /High stakes/i)
      assert.ok(whyYouText.includes("Affects live billing failover."))

      const ruleGroup = view.locator("[data-decisions-rule-questions]")
      await ruleGroup.waitFor({ state: "visible", timeout: STEP_MS })

      const returnedRow = view.locator(
        `[data-decisions-helper-returned="${returnedDec.ask.askId}"]`,
      )
      await returnedRow.waitFor({ state: "visible", timeout: STEP_MS })

      const groupLabels = await view.locator(".decisions-view-list-label").allInnerTexts()
      assert.deepEqual(groupLabels.slice(0, 4), [
        "Waiting on you",
        "Rule questions",
        "Not urgent",
        "Sent back by the helper",
      ])
      assert.equal(
        await view.locator(`[data-decisions-row="${accessAsk.askId}"]`).count(),
        0,
        "access ask must not appear in Decisions queue",
      )

      const viewText = await view.innerText()
      assert.equal(
        /\btenets?\b/i.test(viewText),
        false,
        "UI must never contain the word tenet",
      )

      await view
        .locator(`[data-decisions-helper-show="${returnedDec.ask.askId}"]`)
        .click({ timeout: STEP_MS })
      await waitFor(
        async () =>
          (await client.conversation.list({})).conversations.find(
            (each) => each.conversationId === returnedConv,
          )?.ask,
        (ask) =>
          ask?.question === "Fix the clippy warning in billing.rs?" &&
          ask.shownAtMs !== undefined,
        abort,
        "Show me anyway to re-surface returned ask",
      )

      await view.locator('[data-decisions-place="overview"]').click({ timeout: STEP_MS })
      const overviewEl = view.locator('[data-decisions-overview="all"]')
      await overviewEl.waitFor({ state: "visible", timeout: STEP_MS })
      const answerSwitch = overviewEl.locator('[data-decisions-helper-setting="answer"]')
      await answerSwitch.waitFor({ state: "visible", timeout: STEP_MS })
      assert.equal(
        await answerSwitch.isDisabled(),
        true,
        "answer toggle disabled in Phase 5",
      )
      assert.equal(
        await answerSwitch.getAttribute("aria-checked"),
        "false",
        "answer toggle off in Phase 5",
      )

      assert.deepEqual(window.errors(), [])
    } finally {
      await window.close()
    }
  },
)
