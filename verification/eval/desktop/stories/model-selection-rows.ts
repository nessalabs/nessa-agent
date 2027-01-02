import { randomUUID } from "node:crypto"
import assert from "node:assert/strict"
import type { SessionExpectedSelection, SessionView } from "@nessa/client/internal"
import type { Locator } from "playwright"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { answerReviewCard, chat, openChat, pickModel } from "../../turns/pages/chat.ts"
import { seedConversation, STEP_MS } from "../../turns/turns.ts"
import { sendText } from "../../src/client-steps.ts"
import { messageText } from "../pages/composer.ts"

async function visibleRow(row: Locator) {
  await row.waitFor({ state: "visible", timeout: STEP_MS })
  const size = await row.evaluate((element) => {
    const { width, height } = element.getBoundingClientRect()
    return { width, height, overflow: element.scrollWidth - element.clientWidth }
  })
  assert.ok(size.width > 0 && size.height > 0 && size.overflow <= 1, JSON.stringify(size))
  return size
}

async function captionContrast(row: Locator) {
  const root = row.page().locator("html")
  const original = await root.evaluate((el) => el.classList.contains("dark"))
  const readings = []
  try {
    for (const theme of ["light", "dark"]) {
      await root.evaluate(
        (el, dark) => el.classList.toggle("dark", dark),
        theme === "dark",
      )
      const png = await row.screenshot({
        animations: "disabled",
        scale: "css",
        timeout: STEP_MS,
      })
      const ratio = await row
        .locator(".workspace-unsent-why")
        .evaluate(async (caption, data) => {
          const image = new Image()
          image.src = "data:image/png;base64," + data
          await image.decode()
          const ctx = document.createElement("canvas").getContext("2d")
          if (!ctx) throw new Error("Missing canvas for caption contrast")
          ctx.drawImage(image, 0, 0)
          const luminance = () => {
            const [r, g, b] = Array.from(ctx.getImageData(0, 0, 1, 1).data, (byte) => {
              const value = byte / 255
              return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4
            })
            return 0.2126 * r + 0.7152 * g + 0.0722 * b
          }
          const background = luminance()
          ctx.fillStyle = getComputedStyle(caption).color
          ctx.fillRect(0, 0, 1, 1)
          const text = luminance()
          return (Math.max(background, text) + 0.05) / (Math.min(background, text) + 0.05)
        }, png.toString("base64"))
      assert.ok(ratio >= 4.5, `${theme} caption contrast ${ratio}:1`)
      readings.push({ theme, ratio })
    }
  } finally {
    await root.evaluate((el, dark) => el.classList.toggle("dark", dark), original)
  }
  return readings
}

export default story(
  {
    rule: "MODEL-080",
    scenario: "selection-rows-and-dividers",
    needs: ["world.local", "agent.mock", "world.window.chromium", "world.window.webkit"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.app()
    const codex = world.agent("codex")
    const catalog = (await client.agents.list()).items.find(
      (agent) => agent.agent === "codex",
    )
    assert.ok(catalog?.defaultModel)
    const { project } = await client.projects.create(
      { name: "Rows", agent: "codex", model: catalog.defaultModel, coordinator: false },
      { requestId: randomUUID() },
    )
    for (const engine of ["chromium", "webkit"] as const) {
      const { conversationId, firstTurn } = await seedConversation(
        client,
        (turn) => codex.queueTurn(turn),
        "codex",
        `Choose a model in ${engine}`,
        abort,
        "ask",
        project.projectId,
      )
      const view: SessionView = await client.sessions.get({ sessionId: conversationId })
      type ListedModel = { modelId: string; displayName: string }
      const current: ListedModel | undefined = catalog.models.find(
        (model) => model.modelId === view.model,
      )
      const target: ListedModel | undefined = catalog.models.find(
        (model) => model.modelId !== view.model,
      )
      assert.ok(current && target)
      const to: SessionExpectedSelection = { agent: "codex", model: current.modelId }
      const afterExecutionId = firstTurn.turnId
      const atMs = view.serverNowMs
      const handoffs: SessionView["handoffs"] = [
        { handoffId: "fork", kind: "fork", atMs, omittedTurns: 1 },
        {
          handoffId: "switch",
          kind: "switch",
          atMs,
          afterTurnId: afterExecutionId,
          from: { agent: "codex", model: target.modelId },
          to,
        },
        {
          handoffId: "restart",
          kind: "restart",
          atMs,
          afterTurnId: afterExecutionId,
          to,
        },
      ]
      const window = await people.owner.window(engine)
      const page = window.page
      try {
        const sent: unknown[] = []
        const messages: { turnId: string; text: string }[] = []
        const answers: { turnId: string; ifAskId: string; text: string }[] = []
        let loseAnswer: (() => void) | undefined
        let teamModel: string | undefined
        const teamId = "group-rows"
        let frames = 0
        const sentAfter: number[] = []
        await page.routeWebSocket(
          /\/(?:browser\/session|connection)(?:\?|$)/,
          (socket) => {
            const server = socket.connectToServer()
            socket.onMessage((raw) => {
              const frame = JSON.parse(String(raw))
              if (
                teamModel &&
                frame.method === "agentProfiles.list" &&
                frame.params.sessionId === conversationId
              ) {
                const profileId = "pf_aaaaaaaaaa"
                socket.send(
                  JSON.stringify({
                    type: "res",
                    id: frame.id,
                    ok: true,
                    payload: {
                      revision: teamModel === current.modelId ? 1 : 2,
                      sessionProfileId: profileId,
                      items: [
                        {
                          profileId,
                          ownerId: teamId,
                          name: "Review",
                          agent: "codex",
                          model: teamModel,
                          approvalMode: "ask",
                          connectorIds: [],
                          boundSessions: 1,
                        },
                      ],
                    },
                  }),
                )
                return
              }
              if (frame.method === "sessions.send" || frame.method === "sessions.steer") {
                const { turnId, text, ifAskId } = frame.params
                if (ifAskId) {
                  answers.push({ turnId, ifAskId, text })
                  const refuse = (code: string, applied: "no" | "unknown") =>
                    socket.send(
                      JSON.stringify({
                        type: "res",
                        id: frame.id,
                        ok: false,
                        error: { code, message: code, applied },
                      }),
                    )
                  if (answers.length === 1) refuse("invalid_request", "no")
                  else loseAnswer = () => refuse("submission_unresolved", "unknown")
                  return
                }
                sent.push(frame.params.ifSelection)
                messages.push({ turnId, text })
                sentAfter.push(frames)
                socket.send(
                  JSON.stringify({
                    type: "res",
                    id: frame.id,
                    ok: false,
                    error: {
                      code: "selection_changed",
                      message: "Selection changed",
                      applied: "no",
                    },
                  }),
                )
              } else server.send(raw)
            })
            server.onMessage((raw) => {
              const frame = JSON.parse(String(raw))
              if (
                teamModel &&
                frame.payload?.items?.[0]?.projectId &&
                !frame.payload.items[0].sessionId
              ) {
                frame.payload.items[0].owner = { kind: "group", id: teamId }
                socket.send(JSON.stringify(frame))
                return
              }
              if (
                frame.event === "follows.changed" &&
                frame.payload.change?.view?.sessionId === conversationId
              ) {
                frames++
                frame.payload.change.view.handoffs = handoffs
                socket.send(JSON.stringify(frame))
              } else socket.send(raw)
            })
          },
        )
        await page.reload({ waitUntil: "domcontentloaded" })
        const openProject = () =>
          page
            .locator(".workspace-sidebar nav")
            .getByText(project.name, { exact: true })
            .first()
            .click({ timeout: STEP_MS })
        await openProject()
        const dock = await openChat(page, conversationId)
        const pane = page.locator(chat.focusedPane)
        const dividers = pane.locator(chat.handoffLine)
        await dividers.nth(2).waitFor({ timeout: STEP_MS })
        assert.equal(await dividers.count(), 3)
        const sizes = []
        for (const [index, text] of [
          "Forked from another chat",
          `Switched to ${current.displayName}`,
          "Started fresh",
        ].entries()) {
          const divider = dividers.nth(index)
          assert.ok((await divider.innerText()).includes(text))
          sizes.push(await visibleRow(divider))
        }
        const field = dock.getByRole("textbox", { name: "Message" }).first()
        await field.fill("Send on the original model")
        await field.press("Enter")
        const changed = pane.locator("[data-unsent].workspace-unsent")
        const changedSize = await visibleRow(changed)
        const changedContrast = await captionContrast(changed)
        assert.ok(
          (await changed.innerText()).includes("The model changed in another window"),
        )
        assert.equal(
          await changed.locator("[data-unsent-retry]").innerText(),
          `Send on ${current.displayName}`,
        )
        assert.deepEqual(sent, [to])
        const beforeRetry = frames
        await changed.locator("[data-unsent-retry]").click()
        await waitFor(
          () => sent.length,
          (count) => count === 2,
          abort,
          "Retry after fresh view",
        )
        assert.ok(sentAfter[1] > beforeRetry)
        assert.deepEqual(sent, [to, to])
        assert.equal(messages[0].text, "Send on the original model")
        assert.ok(messages[0].turnId)
        assert.deepEqual(messages[1], messages[0])
        await changed.locator("[data-unsent-dismiss]").click()
        await codex.queueTurn({
          steps: [
            {
              do: "tool",
              title: "Ask for a decision",
              call: {
                server: "nessa-agents",
                tool: "ask_owner",
                arguments: {
                  question: "Keep the current format?",
                  choices: [
                    { label: "Keep it", consequence: "The format stays the same." },
                    { label: "Change it", consequence: "The format changes." },
                  ],
                  recommended: 0,
                  reason: "Keep the scripts working.",
                },
              },
            },
            { do: "text", chunks: ["Working until stopped."] },
            {
              do: "permission",
              title: "Review the format",
              kind: "execute",
              rawInput: { command: "echo format" },
              allow: [{ do: "text", chunks: ["Reviewing the format."] }],
              deny: [{ do: "text", chunks: ["Review declined."] }],
            },
            {
              do: "tool",
              title: "Ask a new question",
              call: {
                server: "nessa-agents",
                tool: "ask_owner",
                arguments: {
                  question: "Keep the new title?",
                  choices: [
                    { label: "Keep it", consequence: "The title stays the same." },
                    { label: "Change it", consequence: "The title changes." },
                  ],
                  recommended: 0,
                  reason: "Make the title clear.",
                },
              },
            },
            { do: "wait-cancel" },
          ],
        })
        await sendText(client, conversationId, "Keep working")
        await pane
          .getByText("Working until stopped.")
          .first()
          .waitFor({ timeout: STEP_MS })
        await pickModel(page, dock, target.displayName)
        await field.fill("Use the new model after this turn")
        await field.press("Enter")
        const waiting = pane.locator("[data-waiting-model]")
        const waitingSize = await visibleRow(waiting)
        const waitingContrast = await captionContrast(waiting)
        assert.ok((await waiting.innerText()).includes("Waiting for this turn to finish"))
        await waiting.getByRole("button", { name: "Remove" }).click()
        await waiting.waitFor({ state: "detached", timeout: STEP_MS })
        await pane.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
        const decisions = page.locator(chat.decisionsView)
        await decisions
          .getByRole("button", { name: /^Back to the options/ })
          .click({ timeout: STEP_MS })
        await decisions
          .locator('[data-decisions-choice="Keep it"]')
          .click({ timeout: STEP_MS })
        const decide = decisions.locator("[data-decisions-send]")
        await decide.click({ timeout: STEP_MS })
        const status = decisions.locator("[data-decisions-waiting]")
        await status.waitFor({ state: "visible", timeout: STEP_MS })
        assert.equal(await decisions.locator("[data-decisions-failure]").count(), 0)
        assert.ok(await decide.isDisabled())
        const queued = await status.innerText()
        await page.keyboard.press("Escape")
        await decisions.waitFor({ state: "detached", timeout: STEP_MS })
        assert.equal(await waiting.locator(".workspace-unsent-why").innerText(), queued)
        await waiting.getByRole("button", { name: "Remove" }).click()
        await waiting.waitFor({ state: "detached", timeout: STEP_MS })
        const original = await pane
          .locator("[data-owner-ask]")
          .getAttribute("data-owner-ask")
        assert.ok(original)
        await pane.locator("[data-chat-context-button]").click({ timeout: STEP_MS })
        await pane
          .locator('[data-chat-context-open="decisions"]')
          .click({ timeout: STEP_MS })
        const dialog = page.locator("[data-decisions-dialog]")
        await dialog
          .locator("[data-decisions-choice]")
          .first()
          .click({ timeout: STEP_MS })
        const answer = dialog.locator("[data-decisions-send]")
        await answer.click({ timeout: STEP_MS })
        const dialogStatus = dialog.locator("[data-decisions-waiting]")
        const dialogSize = await visibleRow(dialogStatus)
        assert.equal(await dialogStatus.innerText(), queued)
        assert.equal(await dialog.locator("[data-decisions-failure]").count(), 0)
        assert.ok(await answer.isDisabled())
        await page.keyboard.press("Escape")
        await dialog.waitFor({ state: "detached", timeout: STEP_MS })
        await pane.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
        await status.waitFor({ state: "visible", timeout: STEP_MS })
        assert.ok(await decide.isDisabled())
        await page.keyboard.press("Escape")
        await decisions.waitFor({ state: "detached", timeout: STEP_MS })
        assert.equal(await waiting.count(), 1)
        await answerReviewCard(
          client,
          page,
          conversationId,
          "allow",
          abort,
          "Review the format",
        )
        const replaced = await waitFor(
          () => client.sessions.listDecisions({ sessionId: conversationId }),
          ({ items: decisions }) =>
            decisions.some(
              ({ ask, outcome }) =>
                ask.askId === original && outcome?.state === "replaced",
            ),
          abort,
          "the new question to replace the queued answer’s original ask",
        )
        const replacement = replaced.items.find(({ ask }) => ask.askId === original)
          ?.outcome?.by
        assert.ok(replacement)
        await pane
          .locator(`[data-owner-ask="${replacement}"]`)
          .waitFor({ state: "visible", timeout: STEP_MS })
        await changed.waitFor({ state: "visible", timeout: STEP_MS })
        assert.ok(
          (await changed.innerText()).includes("This question is no longer waiting"),
        )
        assert.equal(await changed.locator("[data-unsent-retry]").count(), 0)
        await changed.locator("[data-unsent-dismiss]").click()
        await dock.getByRole("button", { name: "Stop", exact: true }).click()
        const afterStop = await client.sessions.listDecisions({
          sessionId: conversationId,
        })
        assert.ok(
          afterStop.items.some(
            ({ ask, outcome }) => ask.askId === replacement && !outcome,
          ),
        )
        assert.deepEqual(sent, [to, to])
        teamModel = current.modelId
        await page.reload({ waitUntil: "domcontentloaded" })
        await openProject()
        const teamDock = await openChat(page, conversationId)
        await teamDock
          .locator('[data-profile-picker][aria-label="Profile: Review"]')
          .waitFor({ timeout: STEP_MS })
        await pane.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
        await decisions
          .locator('[data-decisions-choice="Keep it"]')
          .click({ timeout: STEP_MS })
        await decide.click({ timeout: STEP_MS })
        await decisions.locator("[data-decisions-failure]").waitFor({ timeout: STEP_MS })
        await page.keyboard.press("Escape")
        await decisions.waitFor({ state: "detached", timeout: STEP_MS })
        await changed.locator("[data-unsent-retry]").click({ timeout: STEP_MS })
        await waitFor(
          () => answers.length,
          (count) => count === 2,
          abort,
          "answer retry",
        )
        await pane.locator("[data-owner-ask-decide]").click({ timeout: STEP_MS })
        await decide.waitFor({ timeout: STEP_MS })
        assert.ok(await decide.isDisabled(), "Decisions enabled during transcript Retry")
        assert.equal(
          await decide.locator(".decision-pill-go-words").innerText(),
          "Sending",
        )
        await page.keyboard.press("Escape")
        await decisions.waitFor({ state: "detached", timeout: STEP_MS })
        await pane.locator("[data-chat-context-button]").click({ timeout: STEP_MS })
        await pane
          .locator('[data-chat-context-open="decisions"]')
          .click({ timeout: STEP_MS })
        await answer.waitFor({ timeout: STEP_MS })
        assert.ok(
          await answer.isDisabled(),
          "Chat answer enabled during transcript Retry",
        )
        assert.ok(loseAnswer)
        loseAnswer()
        await dialog.locator("[data-decisions-failure]").waitFor({ timeout: STEP_MS })
        assert.ok((await dialog.innerText()).includes("Not known if it was sent"))
        await page.keyboard.press("Escape")
        await dialog.waitFor({ state: "detached", timeout: STEP_MS })
        await sendText(client, conversationId, "Change it")
        await pane.locator(`[data-owner-ask="${replacement}"]`).waitFor({
          state: "detached",
          timeout: STEP_MS,
        })
        const unknownSize = await visibleRow(changed)
        assert.ok((await changed.innerText()).includes("Answer unconfirmed"))
        assert.equal(await changed.locator("[data-unsent-retry]").count(), 0)
        assert.equal(answers.length, 2)
        assert.ok(answers[0].turnId)
        assert.equal(answers[0].ifAskId, replacement)
        assert.equal(answers[0].text, "Keep it")
        assert.deepEqual(answers[1], answers[0])
        await changed.locator("[data-unsent-dismiss]").click()
        const teamField = teamDock.getByRole("textbox", { name: "Message" }).first()
        await teamField.fill("Review the original words")
        await teamField.press("Enter")
        const teamSize = await visibleRow(changed)
        const teamContrast = await captionContrast(changed)
        const retry = changed.locator("[data-unsent-retry]")
        assert.equal(await retry.innerText(), "Retry")
        teamModel = target.modelId
        await teamField.fill("Keep this draft")
        await retry.click()
        await waitFor(
          () => sent.length,
          (count) => count === 4,
          abort,
          "Retry on the refreshed team profile",
        )
        assert.deepEqual(sent.slice(2), [to, { agent: "codex", model: target.modelId }])
        assert.equal(messages[2].text, "Review the original words")
        assert.ok(messages[2].turnId)
        assert.deepEqual(messages[3], messages[2])
        assert.equal(await messageText(teamField), "Keep this draft")
        assert.deepEqual(window.errors(), [])
        console.error(
          JSON.stringify({
            engine,
            sizes,
            changedSize,
            waitingSize,
            teamSize,
            unknownSize,
            guardedAttempts: answers.length,
            changedContrast,
            waitingContrast,
            teamContrast,
            queued,
            dialogSize,
            replacementWaiting: true,
            beforeRetry,
            sentAfter,
          }),
        )
      } finally {
        await window.close()
      }
    }
  },
)
